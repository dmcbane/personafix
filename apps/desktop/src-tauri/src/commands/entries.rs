//! Writing entries of the player's own folders.

use std::collections::BTreeMap;
use std::path::Path;

use personafix_core::engine::{
    bonus_guide::{
        self, Bonus, Meaning,
        needs::{NEEDS, Need, checked},
        sr6::{self as guide, Part},
    },
    sr6,
};
use personafix_core::model::{
    edition::Edition,
    said::{Joint, Said, list},
};
use personafix_core::say;
use personafix_data::{
    custom::Entry,
    editor::{
        self,
        edit::{self, Checked, Shape, Work},
    },
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use tauri::State;

use super::custom_data::{CHANGING, CustomData, LIST, add, own_folders};
use super::editor::{brought, explained, original};
use super::house_rules::{own_file, read_list};
use super::parse_edition;
use crate::error::AppError;
use crate::state::AppState;

/// What the form for a kind offers.
#[derive(Debug, Serialize)]
pub struct Form {
    pub shape: Shape,
    /// SR4 and SR5: bonuses to put together.
    pub bonuses: Vec<Bonus>,
    /// SR6: what an effect can change, and the names of tests.
    pub parts: Vec<Part>,
    pub tests: Vec<String>,
    /// What can be required. Empty: the app doesn't check that for this kind.
    pub needs: Vec<Need>,
    pub attributes: Vec<(String, String)>,
}

pub async fn form(pool: &SqlitePool, edition: Edition, kind: &str) -> Result<Form, AppError> {
    let sixth = edition == Edition::SR6;
    let mut tests: Vec<String> = vec![];
    for (_, code, _) in sr6::ATTRIBUTES.iter().filter(|_| sixth) {
        tests.extend(sr6::tests_with(code).map(str::to_string));
    }
    tests.sort();
    tests.dedup();
    let codes = [
        "BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA", "EDG", "MAG", "RES",
    ];
    let attributes = match sixth {
        true => {
            let all = sr6::ATTRIBUTES.iter();
            all.map(|a| (a.0.to_string(), a.2.to_string())).collect()
        }
        false => {
            let name = |c: &str| bonus_guide::words::attribute(c).to_string();
            codes.map(|c| (c.to_string(), name(c))).to_vec()
        }
    };
    let on = bonus_guide::place(kind, "");
    let mut bonuses = bonus_guide::list(edition);
    bonuses.retain(|b| on.takes(b.on));
    Ok(Form {
        shape: edit::shape(pool, edition, kind).await?,
        bonuses,
        parts: if sixth {
            guide::parts().to_vec()
        } else {
            vec![]
        },
        tests,
        needs: match checked(kind, edition) && kind != "weapons/accessories" {
            true => NEEDS.to_vec(),
            false => vec![],
        },
        attributes,
    })
}

#[tauri::command]
pub async fn entry_form(
    edition: String,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Form, AppError> {
    form(&original(&state).await?, parse_edition(&edition)?, &kind).await
}

/// Names to choose from: those of the game data and of the player's folders.
#[tauri::command]
pub async fn entry_names(
    edition: String,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = original(&state).await?;
    let folders = brought(&own_file(LIST)?, &pool, edition).await?;
    Ok(editor::names(&pool, edition, &kind, &folders).await?)
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    New,
    /// A new one made from another.
    Copy,
    Change,
}

/// An entry to put in the form.
#[derive(Debug, Serialize)]
pub struct Opened {
    pub data: Value,
    /// The id of the entry of the game data that it changes.
    pub changes: Option<String>,
}

/// `id` and `folder`: the entry to begin with, and where it is from.
#[tauri::command]
pub async fn start_entry(
    edition: String,
    kind: String,
    how: How,
    id: String,
    folder: String,
    state: State<'_, AppState>,
) -> Result<Opened, AppError> {
    let edition = parse_edition(&edition)?;
    let old = async |folder: &str| explained(&state, edition, &kind, &id, folder).await;
    let new = uuid::Uuid::new_v4().to_string();
    Ok(match how {
        How::New => Opened {
            data: edit::blank(&original(&state).await?, edition, &kind, &new).await?,
            changes: None,
        },
        How::Copy => Opened {
            data: edit::copied(old(&folder).await?.data, &new),
            changes: None,
        },
        How::Change => Opened {
            data: old("").await?.data,
            changes: Some(id),
        },
    })
}

/// An entry of an own folder.
#[tauri::command]
pub async fn open_own_entry(
    id: String,
    entry: Entry,
    state: State<'_, AppState>,
) -> Result<Opened, AppError> {
    let edition = own_folders(&own_file(LIST)?).edition(&id)?;
    let (old, data) = edit::opened(&original(&state).await?, edition, &entry).await?;
    if old.is_none() && !entry.adds {
        return Err(AppError::validation(say!(
            "The entry that it changes isn't in the game data anymore"
        )));
    }
    Ok(Opened {
        data,
        changes: old.map(|o| o.id),
    })
}

/// What a bonus or an effect does: `data` is an entry with nothing else.
#[tauri::command]
pub async fn explain_data(edition: String, kind: String, data: Value) -> Result<Meaning, AppError> {
    Ok(editor::meaning(&kind, parse_edition(&edition)?, &data))
}

pub(super) async fn tried(
    list: &Path,
    pool: &SqlitePool,
    work: &Work,
) -> Result<edit::Tried, AppError> {
    let own = own_folders(list);
    let edition = own.edition(&work.folder)?;
    let all: Vec<CustomData> = read_list(list)?;
    let before = all.into_iter().find(|c| c.data.id == work.folder);
    let before = before.map(|c| c.report).unwrap_or_default();
    Ok(edit::check(pool, edition, &own, &before, work).await?)
}

#[tauri::command]
pub async fn check_entry(work: Work, state: State<'_, AppState>) -> Result<Checked, AppError> {
    let pool = original(&state).await?;
    let tried = tried(&own_file(LIST)?, &pool, &work).await?;
    if let Some(with) = tried.with {
        with.layer.pool.close().await;
    }
    Ok(tried.checked)
}

/// Several reasons as one.
pub(super) fn all_of(stops: Vec<Said>) -> Said {
    Said::of(list(stops, Joint::Semicolon))
}

/// Gives its id in the game data.
pub async fn save(list: &Path, pool: &SqlitePool, work: &Work) -> Result<String, AppError> {
    let tried = tried(list, pool, work).await?;
    let Some(with) = tried.with.filter(|_| tried.checked.stops.is_empty()) else {
        return Err(AppError::validation(all_of(tried.checked.stops)));
    };
    with.layer.pool.close().await;
    with.draft.keep()?;
    renew(list, pool, &work.folder).await?;
    Ok(with.item.id)
}

/// The list says again what is in a folder.
async fn renew(list: &Path, pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let own = own_folders(list);
    add(list, pool, own.edition(id)?, &own.place(id)?).await?;
    Ok(())
}

#[tauri::command]
pub async fn save_entry(work: Work, state: State<'_, AppState>) -> Result<String, AppError> {
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    save(&own_file(LIST)?, &pool, &work).await
}

#[tauri::command]
pub async fn delete_own_entry(
    id: String,
    entry: Entry,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    let list = own_file(LIST)?;
    let own = own_folders(&list);
    edit::without(&pool, own.edition(&id)?, &own, &id, &entry).await?;
    renew(&list, &pool, &id).await
}

/// What the kinds of a folder's entries are called.
pub(super) fn labels(entries: &[Entry]) -> BTreeMap<String, Said> {
    let all = entries.iter();
    all.map(|e| (e.kind.clone(), editor::words::kind(&e.kind)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{own_data::all, test_support::game_file};
    use personafix_data::custom::About;
    use serde_json::json;

    #[tokio::test]
    async fn what_is_saved_is_on_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let list = dir.path().join("list.json");
        let own = own_folders(&list);
        let id = uuid::Uuid::new_v4().to_string();
        let about = About {
            name: "Ours".to_string(),
            ..Default::default()
        };
        own.make(&id, Edition::SR5, &about).unwrap();
        all(&list, &pool, Edition::SR5).await.unwrap();
        let work = |name: &str| Work {
            folder: id.clone(),
            was: None,
            kind: "gear/gears".to_string(),
            changes: None,
            data: json!({"id": name, "name": name, "cost": "1"}),
        };
        assert!(save(&list, &pool, &work("Tent")).await.is_err());
        save(&list, &pool, &work("Rope")).await.unwrap();
        let folders = brought(&list, &pool, Edition::SR5).await.unwrap();
        assert_eq!(folders[0].changes.len(), 1);
        let names = editor::names(&pool, Edition::SR5, "gear/gears", &folders).await;
        assert_eq!(names.unwrap(), ["Rope", "Tent"]);
        // As after a crash between the file and the list.
        let entry = own.entries(&id).unwrap().0.remove(0);
        own.draft(&id, Some(&entry), None).unwrap().keep().unwrap();
        let healed = all(&list, &pool, Edition::SR5).await.unwrap();
        assert_eq!(healed[0].report.applied, 0);
        assert_eq!(brought(&list, &pool, Edition::SR5).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_form_offers_what_the_kind_can_have() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let form = async |edition, kind: &str| form(&pool, edition, kind).await.unwrap();
        let gear = form(Edition::SR5, "gear/gears").await;
        assert!(gear.bonuses.iter().any(|b| b.tag == "dodge") && gear.parts.is_empty());
        assert!(gear.needs.is_empty());
        let mods = form(Edition::SR5, "vehicles/mods").await;
        assert!(mods.bonuses.iter().any(|b| b.tag == "handling"));
        assert!(!mods.bonuses.iter().any(|b| b.tag == "dodge"));
        assert!(
            !form(Edition::SR4, "qualities/qualities")
                .await
                .needs
                .is_empty()
        );
        let sixth = form(Edition::SR6, "qualities/qualities").await;
        assert!(sixth.bonuses.is_empty() && sixth.needs.is_empty() && !sixth.parts.is_empty());
        assert!(sixth.tests.contains(&"Defense".to_string()));
    }
}
