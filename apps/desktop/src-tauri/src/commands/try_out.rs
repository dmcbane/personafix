//! What an entry would do to a character. Nothing of it is kept.

use std::path::Path;

use personafix_core::engine::compare::{Difference, differences};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    house_rules::HouseRules,
    said::{Said, k},
};
use personafix_core::say;
use personafix_data::{
    catalog::CatalogItem,
    custom,
    editor::{
        edit::Work,
        trial::{self, Trial},
    },
    homes::{self, Rent},
    layer::Layer,
};
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::State;

use super::character::{get_character_base_db, list_characters_db, with_pools};
use super::custom_data::{LIST, chosen, folders};
use super::editor::original;
use super::entries::{all_of, tried};
use super::house_rules::own_file;
use super::ledger::{add_with_grants, get_ledger_db};
use super::{get_pool, parse_edition, rules_for_edition};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct TryOut {
    pub person: String,
    #[serde(flatten)]
    pub trial: Trial,
    pub differences: Vec<Difference>,
}

async fn shown(
    base: &CharacterBase,
    mut events: Vec<LedgerEvent>,
    game: &SqlitePool,
    new: &[LedgerEvent],
) -> Result<(ComputedCharacter, Vec<Said>), AppError> {
    let mut notes = add_with_grants(game, base, &mut events, new).await?;
    let rules = rules_for_edition(&base.edition)?;
    let now = with_pools(project(base, &events, rules.as_ref()), Some(game)).await?;
    notes.extend(now.unapplied.iter().cloned());
    let errors = now.validation_errors.iter();
    notes.extend(errors.map(|e| e.message.clone()));
    Ok((now, notes))
}

/// `who`: a character of the game and what happened to it. None: somebody ordinary.
pub async fn try_out(
    list: &Path,
    pool: &SqlitePool,
    work: &Work,
    who: Option<(CharacterBase, Vec<LedgerEvent>)>,
    choice: &str,
) -> Result<TryOut, AppError> {
    let checked = tried(list, pool, work).await?;
    let Some(with) = checked.with.filter(|_| checked.checked.stops.is_empty()) else {
        return Err(AppError::validation(all_of(checked.checked.stops)));
    };
    let edition = custom_edition(list, work)?;
    let (base, events) = match who {
        Some(who) => who,
        None => (trial::ordinary(edition, &work.kind), vec![]),
    };
    let rules = rules_for_edition(&base.edition)?;
    let own = project(&base, &events, rules.as_ref()).base;
    let house = own.build.as_ref().map(|b| b.house.clone());
    let house = house.unwrap_or_default();

    // The character's own game data, without and with the entry.
    let usable = chosen(list, edition, &house.data)?.usable;
    let (mut theirs, _) = folders(&usable);
    let before = layer(pool, edition, &theirs, &house).await?;
    let draft = with.draft.folder.clone();
    with.layer.pool.close().await;
    match theirs.iter_mut().find(|f| f.id == draft.id) {
        Some(folder) => *folder = draft,
        None => theirs.push(draft),
    }
    let after = layer(pool, edition, &theirs, &house).await?;

    if trial::is_living(&work.kind) {
        return Box::pin(living(&before, &after, &with.item, edition, work)).await;
    }
    let old = match &work.changes {
        None => None,
        Some(id) => personafix_data::editor::one(&before.pool, edition, &work.kind, id).await?,
    };
    let mut new_id = || uuid::Uuid::new_v4().to_string();
    let item = &with.item;
    let trial = trial::events(&after.pool, &own, item, old.as_ref(), choice, &mut new_id);
    let mut trial = Box::pin(trial).await?;
    let (was, known) = shown(&base, events.clone(), &before.pool, &trial.first).await?;
    let (mut base, mut events) = (base, events);
    let person = base.name.clone();
    if let Some(old) = &old
        && trial::learned_anew(&mut base, &mut events, old, item)?
    {
        trial.then.clear();
        trial.how = trial::has_it(&own);
    }
    let all: Vec<LedgerEvent> = trial.first.iter().chain(&trial.then).cloned().collect();
    let (now, notes) = shown(&base, events, &after.pool, &all).await?;
    let new = notes.into_iter().filter(|n| !known.contains(n));
    trial.notes.extend(new);
    for layer in [before, after] {
        layer.pool.close().await;
    }
    let mut differences = differences(&was, &now)?;
    differences.extend(rent(&was.base, &now.base)?);
    Ok(TryOut {
        person,
        differences,
        trial,
    })
}

/// A critter or spirit against what it was, or against somebody ordinary.
async fn living(
    before: &Layer,
    after: &Layer,
    item: &CatalogItem,
    edition: Edition,
    work: &Work,
) -> Result<TryOut, AppError> {
    let old = match &work.changes {
        None => None,
        Some(id) => personafix_data::editor::one(&before.pool, edition, &work.kind, id).await?,
    };
    let was = match &old {
        None => trial::ordinary(edition, &work.kind),
        Some(old) => trial::living(&before.pool, edition, old).await?.0,
    };
    let (base, left_out) = trial::living(&after.pool, edition, item).await?;
    let (was, known) = shown(&was, vec![], &before.pool, &[]).await?;
    let (now, mut notes) = shown(&base, vec![], &after.pool, &[]).await?;
    notes.retain(|n| !known.contains(n));
    for layer in [before, after] {
        layer.pool.close().await;
    }
    Ok(TryOut {
        person: item.name.clone(),
        differences: differences(&was, &now)?,
        trial: Trial {
            how: match old {
                None => say!("as a character, compared with somebody ordinary"),
                Some(_) => say!("as a character, compared with how it was"),
            },
            notes: left_out.into_iter().chain(notes).collect(),
            ..Default::default()
        },
    })
}

/// What homes cost isn't on the sheet, but it is most of what they do.
fn rent(was: &CharacterBase, now: &CharacterBase) -> Result<Vec<Difference>, AppError> {
    let of = |base: &CharacterBase| homes::rents(&base.as_draft());
    let (was, now) = (of(was)?, of(now)?);
    let price = |all: &[Rent], id: &str| {
        let found = all.iter().find(|r| r.id == id);
        found.map_or(String::new(), |r| r.price.to_string())
    };
    let new = now
        .iter()
        .filter(|n| price(&was, &n.id) != n.price.to_string());
    let line = |n: &Rent| Difference {
        part: k("Lifestyle").to_string(),
        what: vec![vec![k("Nuyen").to_string(), n.name.clone()]],
        before: price(&was, &n.id),
        after: n.price.to_string(),
    };
    Ok(new.map(line).collect())
}

fn custom_edition(list: &Path, work: &Work) -> Result<Edition, AppError> {
    Ok(super::custom_data::own_folders(list).edition(&work.folder)?)
}

async fn layer(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[custom::Folder],
    house: &HouseRules,
) -> Result<Layer, AppError> {
    let changes = custom::changes(pool, edition, folders).await?.0;
    Ok(Layer::new(pool, edition, &changes, house).await?)
}

#[derive(Debug, Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
}

/// Who things can be tried on: the characters of the campaign that is open. None: things of this
/// kind can't be tried.
#[tauri::command]
pub async fn who_can_try(
    edition: String,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Option<Vec<Person>>, AppError> {
    let edition = parse_edition(&edition)?;
    if !trial::possible(edition, &kind) {
        return Ok(None);
    }
    if trial::is_living(&kind) {
        return Ok(Some(vec![]));
    }
    let Some(pool) = state.campaign.read().await.clone().map(|c| c.pool) else {
        return Ok(Some(vec![]));
    };
    let campaigns: Vec<(String,)> = sqlx::query_as("SELECT id FROM campaigns")
        .fetch_all(&pool)
        .await?;
    let mut out = vec![];
    for (campaign,) in campaigns {
        let all = list_characters_db(&pool, &campaign).await?.into_iter();
        let all = all.filter(|c| c.edition == edition);
        out.extend(all.map(|c| Person {
            id: c.id,
            name: c.name,
        }));
    }
    Ok(Some(out))
}

/// `who`: the id of a character. "": somebody ordinary.
#[tauri::command]
pub async fn try_entry(
    work: Work,
    who: String,
    choice: String,
    state: State<'_, AppState>,
) -> Result<TryOut, AppError> {
    let game = original(&state).await?;
    let who = match who.as_str() {
        "" => None,
        id => {
            let pool = get_pool(&state).await?;
            let base = get_character_base_db(&pool, id).await?;
            Some((base, get_ledger_db(&pool, id).await?))
        }
    };
    try_out(&own_file(LIST)?, &game, &work, who, &choice).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{custom_data::own_folders, own_data::all, test_support::game_file};
    use personafix_core::model::{items::OwnedItem, magic::Spell};
    use personafix_data::{
        catalog::everything,
        custom::About,
        editor::{Query, edit::copied, search, trial::ordinary},
    };
    use serde_json::json;

    const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";

    async fn folder(list: &Path, pool: &SqlitePool, edition: Edition) {
        let about = About {
            name: "Ours".to_string(),
            ..Default::default()
        };
        own_folders(list).make(ID, edition, &about).unwrap();
        all(list, pool, edition).await.unwrap();
    }

    fn work(kind: &str, changes: Option<&str>, data: serde_json::Value) -> Work {
        Work {
            folder: ID.to_string(),
            was: None,
            kind: kind.to_string(),
            changes: changes.map(str::to_string),
            data,
        }
    }

    fn told(t: &TryOut) -> Vec<String> {
        let all = t.differences.iter();
        all.map(|d| {
            let what: Vec<String> = d.what.iter().map(|w| w.join(": ")).collect();
            let what = what.join(", ");
            format!("{} {what}: {} > {}", d.part, d.before, d.after)
        })
        .collect()
    }

    #[tokio::test]
    async fn an_entry_is_tried_on_somebody() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let list = dir.path().join("list.json");
        folder(&list, &pool, Edition::SR5).await;
        let data = json!({"id": "n", "name": "Rope", "cost": "1", "rating": "0",
            "bonus": {"initiative": "2"}});
        let new = work("gear/gears", None, data);
        let done = try_out(&list, &pool, &new, None, "").await.unwrap();
        assert_eq!(done.person, "An ordinary person");
        assert_eq!(told(&done), ["Initiative : 6 > 8"]);

        // Whoever has the one that is changed gets the change; the rest of the thing stays.
        let mut base = ordinary(Edition::SR5, "gear/gears");
        base.name = "Somebody".to_string();
        let tent = everything(&pool, Edition::SR5, "gear/gears").await.unwrap();
        let tent = tent.into_iter().find(|i| i.name == "Tent").unwrap();
        let mut own = tent.data.clone();
        own["months"] = json!("3");
        base.items = vec![OwnedItem {
            id: "own".to_string(),
            kind: tent.kind.clone(),
            catalog_id: tent.id.clone(),
            name: tent.name.clone(),
            data: own,
            ..Default::default()
        }];
        let mut data = tent.data.clone();
        data["bonus"] = json!({"composure": "1"});
        let change = work("gear/gears", Some(&tent.id), data);
        let done = try_out(&list, &pool, &change, Some((base, vec![])), "")
            .await
            .unwrap();
        assert_eq!(told(&done), ["Dice Tests: Composure: 6 > 7"]);
        assert_eq!(done.trial.how, "Somebody has it already");
        let LedgerEvent::ItemAcquired { item, .. } = &done.trial.then[0] else {
            panic!("{:?}", done.trial.then);
        };
        assert_eq!(
            (item.id.as_str(), &item.data["months"]),
            ("own", &json!("3"))
        );
        // Nothing of it was kept.
        assert!(own_folders(&list).entries(ID).unwrap().0.is_empty());
    }

    async fn full(edition: Edition) -> (tempfile::TempDir, std::path::PathBuf, SqlitePool) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let url = format!("sqlite:{path}?mode=ro");
        let pool = SqlitePool::connect(&url).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("list.json");
        folder(&list, &pool, edition).await;
        (dir, list, pool)
    }

    async fn one(pool: &SqlitePool, edition: Edition, kind: &str, name: &str) -> CatalogItem {
        let all = everything(pool, edition, kind).await.unwrap();
        all.into_iter().find(|i| i.name == name).unwrap()
    }

    /// Its data for an entry of our own.
    fn new(of: &CatalogItem) -> serde_json::Value {
        let mut data = copied(of.data.clone(), "ours");
        data["name"] = "Ours alone".into();
        data
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn spells_can_be_tried() {
        let sr5 = Edition::SR5;
        let (_dir, list, pool) = full(sr5).await;
        // A spell: a new one, and one that somebody knows from the start and once more.
        let kind = "spells/spells";
        let bolt = one(&pool, sr5, kind, "Manabolt").await;
        let tried = work(kind, None, new(&bolt));
        let done = Box::pin(try_out(&list, &pool, &tried, None, ""))
            .await
            .unwrap();
        assert_eq!(done.person, "An ordinary magician");
        let told_of = told(&done).join("\n");
        assert!(told_of.contains("Ours alone"), "{told_of}");
        let mut knows = ordinary(sr5, kind);
        knows.name = "Somebody".to_string();
        let spell = |id: &str| Spell {
            limited: true,
            ..Spell::new(id.to_string(), bolt.data.clone()).unwrap()
        };
        knows.spells = vec![spell("a")];
        let later = LedgerEvent::SpellLearned {
            spell: Box::new(spell("b")),
            karma_cost: 5,
        };
        let mut data = bolt.data.clone();
        data["dv"] = "F".into();
        let change = work(kind, Some(&bolt.id), data);
        let who = Some((knows, vec![later]));
        let done = Box::pin(try_out(&list, &pool, &change, who, ""))
            .await
            .unwrap();
        assert_eq!(done.trial.how, "Somebody has it already");
        let told_of = told(&done).join("\n");
        assert!(
            told_of.contains("Manabolt (2): drain: F-5 > F-2"),
            "{told_of}"
        );
        assert!(!told_of.contains("Ours"), "{told_of}");
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn homes_can_be_tried() {
        let sr5 = Edition::SR5;
        let (_dir, list, pool) = full(sr5).await;
        // A lifestyle, and what a home can have.
        let kind = "lifestyles/lifestyles";
        let low = one(&pool, sr5, kind, "Low").await;
        let tried = work(kind, None, new(&low));
        let done = Box::pin(try_out(&list, &pool, &tried, None, ""))
            .await
            .unwrap();
        assert_eq!(told(&done), ["Lifestyle Nuyen: Ours alone:  > 2000"]);
        let kind = "lifestyles/qualities";
        let garage = one(&pool, sr5, kind, "Garage (Boat)").await;
        let mut data = new(&garage);
        data["cost"] = "77".into();
        data["lp"] = "0".into();
        let tried = work(kind, None, data);
        let done = Box::pin(try_out(&list, &pool, &tried, None, ""))
            .await
            .unwrap();
        let told_of = told(&done);
        assert!(told_of.len() == 1 && told_of[0].starts_with("Lifestyle Nuyen: "));
        let prices = told_of[0].rsplit_once(": ").unwrap().1.split(" > ");
        let prices: Vec<f64> = prices.map(|p| p.parse().unwrap()).collect();
        assert_eq!(prices[1] - prices[0], 77.0, "{told_of:?}");
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn critters_can_be_tried() {
        let sr5 = Edition::SR5;
        let (_dir, list, pool) = full(sr5).await;
        // A critter: a new one, and one that changes.
        let kind = "critters/metatypes";
        let dog = one(&pool, sr5, kind, "Barghest").await;
        let tried = work(kind, None, new(&dog));
        let done = Box::pin(try_out(&list, &pool, &tried, None, ""))
            .await
            .unwrap();
        assert_eq!(done.person, "Ours alone");
        let told_of = told(&done).join("\n");
        assert!(told_of.contains("Attributes Body: 3 > "), "{told_of}");
        let mut data = dog.data.clone();
        data["walk"] = "9/1/0".into();
        data["bodmin"] = "9".into();
        data["bodmax"] = "9".into();
        let change = work(kind, Some(&dog.id), data);
        let done = Box::pin(try_out(&list, &pool, &change, None, ""))
            .await
            .unwrap();
        let told_of = told(&done);
        assert!(
            told_of
                .iter()
                .any(|t| t.starts_with("Attributes Body: ") && t.ends_with(" > 9")),
            "{told_of:?}"
        );
        assert!(
            told_of.iter().all(|t| !t.starts_with("Attributes Agility")),
            "{told_of:?}"
        );
    }

    /// SHOW=1 prints what is said.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn things_of_every_kind_can_be_tried() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        let mut wrong = vec![];
        for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
            let dir = tempfile::tempdir().unwrap();
            let list = dir.path().join("list.json");
            folder(&list, &pool, edition).await;
            let found = search(&pool, edition, &Query::default(), &[])
                .await
                .unwrap();
            for kind in found
                .kinds
                .iter()
                .filter(|k| trial::possible(edition, &k.kind))
            {
                let all = everything(&pool, edition, &kind.kind).await.unwrap();
                let does = |i: &&personafix_data::catalog::CatalogItem| {
                    ["bonus", "effects", "bonuses"]
                        .iter()
                        .any(|b| i.data.get(b).is_some())
                };
                let mut some: Vec<_> = all.iter().filter(does).collect();
                some.extend(all.iter().filter(|i| !does(i)).take(2));
                let step = (some.len() / 4).max(1);
                for item in some.into_iter().step_by(step) {
                    let mut data = copied(item.data.clone(), "ours");
                    data["name"] = "Ours alone".into();
                    let work = work(&kind.kind, None, data);
                    let name = format!("{edition} {} {}", kind.kind, item.name);
                    match try_out(&list, &pool, &work, None, "").await {
                        Ok(t) => {
                            if std::env::var_os("SHOW").is_some() {
                                println!(
                                    "{name}: {} {}\n  {}\n  {:?}",
                                    t.trial.how,
                                    t.trial.choice,
                                    told(&t).join("\n  "),
                                    t.trial.notes
                                );
                            }
                        }
                        Err(e) => wrong.push(format!("{name}: {}", e.message)),
                    }
                }
            }
        }
        // A few come in other ways, such as an infection.
        assert!(wrong.len() < 4, "{wrong:#?}");
    }
}
