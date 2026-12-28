//! Makes one SR6 character of each kind with each method, from the user's own book, and takes it
//! through saving, play, karma and a file. Entries are chosen by what they are, not by name.

use personafix_core::engine::sr6::ATTRIBUTES;
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    condition::Condition,
    items::OwnedItem,
    magic::MagicTradition,
    priority::PriorityLevel,
    qualities::Quality,
    sr6_methods::{Sr6Method, Sr6Purchases, rating as rating_of},
};
use personafix_data::{
    build::BuildPreset,
    metatypes::MetatypeOption,
    shop::{Listing, Order},
    sr6::{QualityList, QualityOffer, metatypes, presets, qualities, settle},
    sr6_life,
    sr6_magic::spell,
    sr6_matrix::resonance,
    sr6_shop,
};
use serde_json::json;
use sqlx::SqlitePool;

use super::campaign::create_campaign_db;
use super::character::{add_character_db, get_character_db, review_draft_db, with_pools};
use super::import_export::{export_character_json_db, import_character_json_db};
use super::ledger::{apply_with_grants, check_events_db};
use super::test_support::setup_test_db;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Augmented,
    Decker,
    Rigger,
    Magician,
    Adept,
    MysticAdept,
    Technomancer,
    Infected,
    Changeling,
    Metasapient,
}

use Kind::*;

const KINDS: [Kind; 10] = [
    Augmented,
    Decker,
    Rigger,
    Magician,
    Adept,
    MysticAdept,
    Technomancer,
    Infected,
    Changeling,
    Metasapient,
];

impl Kind {
    fn talent(self) -> Option<MagicTradition> {
        match self {
            Magician => Some(MagicTradition::Magician),
            Adept => Some(MagicTradition::Adept),
            MysticAdept => Some(MagicTradition::MysticAdept),
            Technomancer => Some(MagicTradition::Technomancer),
            _ => None,
        }
    }

    /// Kinds of things it can't do without.
    fn gear(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Augmented => &[("cyberware/cyberwares", ""), ("bioware/biowares", "")],
            Decker => &[("gear/gears", "deck"), ("gear/gears", "program")],
            Rigger => &[("gear/gears", "console"), ("vehicles/vehicles", "")],
            _ => &[("weapons/weapons", ""), ("armor/armors", "")],
        }
    }
}

struct Game {
    pool: SqlitePool,
    metatypes: Vec<MetatypeOption>,
    qualities: QualityList,
}

async fn game() -> Game {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
    let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap();
    Game {
        metatypes: metatypes(&pool).await.unwrap(),
        qualities: qualities(&pool).await.unwrap(),
        pool,
    }
}

/// The letters that let this kind be made; the others get what is left.
fn letters(
    build: &BuildSettings,
    kind: Kind,
    limits: &MetatypeOption,
) -> Option<serde_json::Value> {
    let level = build.sr6_level.clone().unwrap_or_default();
    let table = build.sr6.as_ref()?;
    let mut left = build.priority_array.clone();
    let mut take = |fits: &dyn Fn(PriorityLevel) -> bool| {
        let at = left.iter().position(|l| fits(*l))?;
        Some(left.remove(at))
    };
    let magic = match kind.talent() {
        Some(t) => take(&|l| table.talent(level.row(l), t).is_some())?,
        None => take(&|l| level.mundane_at == Some(l) || level.row(l) == PriorityLevel::E)?,
    };
    let races = &limits.limits.priority;
    let metatype = take(&|l| races.iter().any(|g| g.level == level.row(l)))?;
    let any = |_: PriorityLevel| true;
    let first = take(&any)?;
    let second = take(&any)?;
    let last = take(&any)?;
    let (resources, attributes) = match kind {
        Augmented | Decker | Rigger => (first, second),
        _ => (last, first),
    };
    let skills = if resources == first { last } else { second };
    Some(
        json!({"metatype": metatype, "magic_or_resonance": magic, "attributes": attributes,
        "skills": skills, "resources": resources}),
    )
}

fn blank(build: &BuildSettings, option: &MetatypeOption) -> CharacterDraft {
    serde_json::from_value(json!({
        "name": "Walker", "edition": "SR6", "metatype": option.limits.metatype,
        "racial_limits": option.limits, "build": build,
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [],
        "spells": [], "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [],
        "armor": [], "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

fn chosen(offer: &QualityOffer) -> Quality {
    let price = &offer.prices[0];
    let option = offer.ask.as_ref().and_then(|a| a.options.first().cloned());
    Quality {
        cost: price.karma,
        level: price.level,
        option: if price.level == 0 {
            price.label.clone()
        } else {
            String::new()
        },
        choice: option.unwrap_or_else(|| {
            offer
                .ask
                .as_ref()
                .map_or(String::new(), |_| "Something".to_string())
        }),
        ..offer.quality.clone()
    }
}

/// With an infection as the app adds it: its points in the first attributes that take them.
fn infect(draft: &mut CharacterDraft, q: &Quality) {
    let mut q = q.clone();
    let data = q.data.as_mut().unwrap();
    let rules = data["arts"]["infection"].clone();
    let power = std::mem::take(&mut q.choice);
    data["picks"] = json!({
        "physical": ["body", "agility"], "mental": ["willpower", "logic"],
        "power": power, "was": draft.magic_tradition,
    });
    let mut own = serde_json::to_value(&draft.attributes).unwrap();
    for name in ["body", "agility", "willpower", "logic"] {
        own[name] = json!(own[name].as_i64().unwrap() + 1);
    }
    for (name, by) in rules["attributes"].as_object().into_iter().flatten() {
        own[name] = json!((own[name].as_i64().unwrap() + by.as_i64().unwrap()).max(1));
    }
    own["magic"] = json!(1);
    draft.attributes = serde_json::from_value(own).unwrap();
    draft.magic_tradition = serde_json::from_value(rules["awakens"].clone()).unwrap();
    draft.qualities.push(q);
}

/// One of an entry as the shop makes it, with the first of what can be picked.
async fn ordered(
    game: &Game,
    draft: &CharacterDraft,
    (kind, listed): (&str, &Listing),
    holder: Option<&str>,
) -> Result<OwnedItem, String> {
    let mut choice = String::new();
    for last in [false, true] {
        let order: Order = serde_json::from_value(json!({
            "kind": kind, "name": listed.name, "id": listed.id, "rating": 1, "choice": choice,
        }))
        .unwrap();
        let mut n = 0;
        let mut id = || {
            n += 1;
            format!("{kind}-{}-{}-{n}", listed.id, draft.items.len())
        };
        let offer = sr6_shop::offer(&game.pool, draft, &order, holder, &mut id).await;
        let offer = offer.map_err(|e| format!("{kind} {}: {e}", listed.label))?;
        match offer.pick {
            Some(pick) if !last => {
                let first = pick.options.first().cloned();
                choice = first.unwrap_or_else(|| "Something".to_string());
            }
            _ => return Ok(offer.item),
        }
    }
    unreachable!()
}

/// Buys the first of a kind that a new character may own.
async fn buy(
    game: &Game,
    draft: &mut CharacterDraft,
    kind: &str,
    word: &str,
    notes: &mut Vec<String>,
) {
    let before = serious(game, draft).await;
    // Programs go into what was bought before them.
    let holder = draft.items.last().filter(|_| word == "program");
    let holder = holder.map(|d| d.id.clone());
    let kinds = sr6_shop::list(&game.pool, kind).await.unwrap();
    for listed in &kinds {
        let text = format!("{} {}", listed.name, listed.category).to_lowercase();
        if !text.contains(word) {
            continue;
        }
        let item = match ordered(game, draft, (kind, listed), holder.as_deref()).await {
            Ok(item) => item,
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        let mut with = draft.clone();
        match holder {
            Some(_) => with.items.last_mut().unwrap().children.push(item),
            None => with.items.push(item),
        }
        if serious(game, &with).await.len() <= before.len() {
            *draft = with;
            return;
        }
    }
    notes.push(format!("nothing of {kind} {word:?} can be owned"));
}

/// Errors that aren't about points left to spend.
async fn serious(game: &Game, draft: &CharacterDraft) -> Vec<String> {
    let review = review_draft_db(Some(&game.pool), draft.clone())
        .await
        .unwrap();
    let errors = review.errors.into_iter();
    errors
        .filter(|e| format!("{:?}", e.severity) == "Error")
        .map(|e| e.message.into())
        .filter(|m: &String| !m.contains("left"))
        .collect()
}

/// Raises attributes, then skills, one by one while the rules let it.
async fn spend(game: &Game, draft: &mut CharacterDraft) {
    let mut now = serious(game, draft).await.len();
    for (name, _, _) in ATTRIBUTES.iter().chain(ATTRIBUTES.iter()) {
        let mut next = serde_json::to_value(&draft.attributes).unwrap();
        next[*name] = json!(next[*name].as_i64().unwrap() + 1);
        let mut with = draft.clone();
        with.attributes = serde_json::from_value(next).unwrap();
        let after = serious(game, &with).await.len();
        if after <= now {
            (*draft, now) = (with, after);
        }
    }
    let review = review_draft_db(Some(&game.pool), draft.clone())
        .await
        .unwrap();
    for s in review
        .learning
        .skills
        .iter()
        .filter(|s| s.blocked.is_empty() && !s.exotic)
    {
        let mut with = draft.clone();
        with.skills.push(
            serde_json::from_value(json!({"id": s.name, "name": s.name, "rating": 1,
                "linked_attribute": s.attribute, "group": null, "specializations": []}))
            .unwrap(),
        );
        let after = serious(game, &with).await.len();
        if after <= now {
            (*draft, now) = (with, after);
        }
    }
}

/// The draft for a kind, or why there is none.
async fn build(
    game: &Game,
    preset: &BuildPreset,
    kind: Kind,
    notes: &mut Vec<String>,
) -> Option<CharacterDraft> {
    let settings = &preset.settings;
    let races = &game.metatypes;
    let race = match kind {
        Metasapient => races.iter().rev().find(|m| !m.limits.priority.is_empty())?,
        _ => &races[0],
    };
    let mut draft = blank(settings, race);
    if settings.sr6_method.is_none() {
        let priorities = letters(settings, kind, race);
        let Some(priorities) = priorities else {
            notes.push("no letters fit".to_string());
            return None;
        };
        draft.priority_selection = serde_json::from_value(priorities).unwrap();
    }
    draft.magic_tradition = kind.talent();
    let rating = match (
        &settings.sr6_method,
        &settings.sr6,
        &draft.priority_selection,
    ) {
        (Some(Sr6Method::PointBuy(p)), _, _) => rating_of(&p.talents, kind.talent()),
        (None, Some(table), Some(p)) => kind.talent().and_then(|t| {
            let row = settings
                .sr6_level
                .clone()
                .unwrap_or_default()
                .row(p.magic_or_resonance);
            table.talent(row, t).map(i32::from)
        }),
        _ => None,
    };
    let rating = rating.map(|r| u8::try_from(r).unwrap());
    if let (Some(Sr6Method::PointBuy(p)), Augmented | Decker | Rigger) =
        (&settings.sr6_method, kind)
    {
        let bought = Sr6Purchases {
            nuyen: p.nuyen.more,
            ..Default::default()
        };
        draft.purchases.sr6 = bought;
    }
    match kind {
        Technomancer => draft.attributes.resonance = rating,
        // Every member of some species has a little.
        _ => {
            let innate = race.limits.bonus.as_ref();
            let innate = innate.and_then(|b| b["magic"][0].as_u64());
            let innate = innate.map(|m| u8::try_from(m).unwrap());
            draft.attributes.magic = rating.or(innate);
        }
    }
    if draft.magic_tradition.is_some() && kind != Technomancer {
        draft.tradition_name = None;
    }
    let fits = |q: &Quality| {
        let data = q.data.as_ref().unwrap();
        match kind {
            Infected => !data["arts"]["infection"].is_null(),
            Changeling => q.id.contains("changelings"),
            _ => false,
        }
    };
    if matches!(kind, Infected | Changeling) {
        let mut found = None;
        for q in game.qualities.offers.iter().map(chosen).filter(|q| fits(q)) {
            let mut with = draft.clone();
            if kind == Infected {
                infect(&mut with, &q);
            } else {
                with.qualities.push(q.clone());
            }
            settle(&game.pool, &mut with).await.unwrap();
            let errors = serious(game, &with).await;
            if errors.is_empty() {
                found = Some(with);
                break;
            }
            println!("  {} {kind:?} {}: {errors:?}", preset.settings.name, q.name);
        }
        match found {
            Some(with) => draft = with,
            None => notes.push("no such quality fits".to_string()),
        }
    }
    if matches!(kind, Magician | MysticAdept) {
        let all = sr6_shop::list(&game.pool, "spells/spells").await.unwrap();
        for item in all.iter().take(2) {
            draft.spells.push(
                spell(&game.pool, &item.name, item.name.clone())
                    .await
                    .unwrap(),
            );
        }
    }
    if kind == Technomancer {
        let forms = resonance(&game.pool).await.unwrap().forms;
        let plain = forms.iter().filter(|f| f.pick.is_none()).take(2);
        draft.complex_forms = plain.map(|f| f.entry.clone()).collect();
    }
    if matches!(kind, Adept | MysticAdept) {
        let powers = sr6_shop::list(&game.pool, "powers/powers");
        for item in powers.await.unwrap() {
            let (power, pick) =
                personafix_data::sr6_magic::power(&game.pool, &item.name, item.name.clone())
                    .await
                    .unwrap();
            let mut with = draft.clone();
            with.adept_powers.push(power);
            if pick.is_none() && serious(game, &with).await.is_empty() {
                draft = with;
                break;
            }
        }
    }
    if matches!(kind, Magician | MysticAdept) {
        buy(game, &mut draft, "traditions/traditions", "", notes).await;
    }
    for (what, word) in kind.gear() {
        buy(game, &mut draft, what, word, notes).await;
    }
    spend(game, &mut draft).await;
    Some(draft)
}

/// Saves it, plays it, improves it and moves it to another campaign. Says what went wrong.
async fn play(game: &Game, draft: &CharacterDraft, notes: &mut Vec<String>) {
    let review = review_draft_db(Some(&game.pool), draft.clone())
        .await
        .unwrap();
    notes.extend(
        review
            .unapplied
            .iter()
            .filter(|u| !u.contains("not applied, see"))
            .map(|u| format!("unapplied: {u}")),
    );
    let pool = setup_test_db().await;
    for id in ["c1", "c2"] {
        create_campaign_db(&pool, id, "Campaign", "SR6")
            .await
            .unwrap();
    }
    let mut settled = draft.clone();
    (settled.qualities, settled.items) = (review.qualities, review.items);
    (settled.spells, settled.adept_powers) = (review.spells, review.adept_powers);
    let mut base = settled.as_base();
    (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
    let earned = LedgerEvent::KarmaReceived {
        amount: 900,
        reason: String::new(),
        run_id: None,
    };
    add_character_db(&pool, &base, &[earned]).await.unwrap();
    let open = || async {
        let c = get_character_db(&pool, "ch1").await.unwrap();
        with_pools(c, Some(&game.pool)).await.unwrap()
    };
    let c: ComputedCharacter = open().await;
    let bad = c
        .validation_errors
        .iter()
        .filter(|e| format!("{:?}", e.severity) == "Error");
    notes.extend(bad.map(|e| format!("reopened: {}", e.message)));
    if c.sr6.is_none() {
        notes.push("no SR6 sheet".to_string());
    }

    let mut hurt: Condition = c.condition.clone();
    (hurt.physical, hurt.edge_spent) = (2, 1);
    let mut events = vec![LedgerEvent::ConditionChanged {
        now: Box::new(hurt),
    }];
    let skills = c.learning.skills.iter();
    if let Some(s) = skills.clone().find(|s| s.blocked.is_empty() && s.from > 0) {
        events.push(LedgerEvent::SkillImproved {
            skill_name: s.name.clone(),
            from: s.from,
            to: s.from + 1,
            karma_cost: s.karma,
            linked_attribute: None,
            subject: String::new(),
        });
    }
    for a in c
        .learning
        .attributes
        .iter()
        .filter(|a| a.blocked.is_empty())
    {
        events.push(LedgerEvent::AttributeImproved {
            attribute: a.name.clone(),
            from: a.from,
            to: a.from + 1,
            karma_cost: a.karma,
        });
    }
    if events.len() < 3 {
        notes.push("karma can raise next to nothing".to_string());
    }
    for event in &events {
        let event = std::slice::from_ref(event);
        let checked = Box::pin(check_events_db(&pool, Some(&game.pool), "ch1", event)).await;
        match checked {
            Ok(()) => {
                let more = Box::pin(apply_with_grants(&pool, &game.pool, "ch1", event)).await;
                notes.extend(more.unwrap().into_iter().map(String::from));
            }
            Err(e) => notes.push(format!("refused {event:?}: {e:?}")),
        }
    }

    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a.json");
    let path = path.to_str().unwrap();
    export_character_json_db(&pool, "ch1", path).await.unwrap();
    let id = import_character_json_db(&pool, "c2", path).await.unwrap();
    let copy = get_character_db(&pool, &id).await.unwrap();
    let mut copy = with_pools(copy, Some(&game.pool)).await.unwrap();
    (copy.base.id, copy.base.campaign_id) = ("ch1".to_string(), "c1".to_string());
    let json = |c: ComputedCharacter| serde_json::to_value(c).unwrap();
    if json(copy) != json(open().await) {
        notes.push("the copy from the file differs".to_string());
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn one_of_each_kind_can_be_made_and_played() {
    let game = game().await;
    let presets = presets(&game.pool).await.unwrap();
    assert!(!sr6_life::modules(&game.pool).await.unwrap().is_empty());
    let mut wrong = 0;
    for preset in &presets {
        // The browser scenario `sr6create` goes through a whole life.
        if preset.settings.method == BuildMethod::LifeModules {
            continue;
        }
        for kind in KINDS {
            let mut notes = vec![];
            if let Some(draft) = Box::pin(build(&game, preset, kind, &mut notes)).await {
                notes.extend(serious(&game, &draft).await);
                Box::pin(play(&game, &draft, &mut notes)).await;
            }
            wrong += notes.len();
            for n in notes {
                println!("{} {kind:?}: {n}", preset.settings.name);
            }
        }
    }
    assert_eq!(wrong, 0);
}

/// Kinds that the shops have, and what goes in them. Programs are bought as software for them.
const SHOPS: [&str; 12] = [
    "weapons/weapons",
    "weapons/accessories",
    "weapons/mods",
    "weapons/ammunitionprices",
    "armor/armors",
    "armor/mods",
    "cyberware/cyberwares",
    "bioware/biowares",
    "drugs/drugs",
    "gear/gears",
    "vehicles/vehicles",
    "vehicles/mods",
];

/// Buys every entry of the shops once: loose, or in the first thing that takes it. Says which it
/// got, and what went wrong.
async fn buy_everything(
    game: &Game,
    draft: &mut CharacterDraft,
) -> (std::collections::BTreeSet<String>, Vec<String>) {
    let mut wrong = vec![];
    let mut had = std::collections::BTreeSet::new();
    for kind in SHOPS {
        for listed in sr6_shop::list(&game.pool, kind).await.unwrap() {
            match ordered(game, draft, (kind, &listed), None).await {
                Ok(item) => {
                    had.insert(listed.id.clone());
                    draft.items.push(item);
                }
                Err(e) => wrong.push(e),
            }
        }
    }
    // Then what goes in all that, and what goes in those parts.
    let mut holders: Vec<String> = draft.items.iter().map(|i| i.id.clone()).collect();
    while !holders.is_empty() {
        let mut parts_that_hold = vec![];
        for kind in SHOPS {
            for holder in &holders {
                let parts = sr6_shop::list_parts(&game.pool, draft, kind, holder).await;
                for listed in parts.unwrap() {
                    if had.contains(&listed.id) {
                        continue;
                    }
                    match ordered(game, draft, (kind, &listed), Some(holder)).await {
                        Ok(item) => {
                            had.insert(listed.id);
                            parts_that_hold.push(item);
                        }
                        Err(e) => println!("  {e}"),
                    }
                }
            }
        }
        holders = parts_that_hold.iter().map(|i| i.id.clone()).collect();
        draft.items.extend(parts_that_hold);
    }
    (had, wrong)
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn everything_in_the_shops_can_be_had() {
    let game = game().await;
    let settings = presets(&game.pool).await.unwrap().remove(0).settings;
    let mut draft = blank(&settings, &game.metatypes[0]);
    let (had, mut wrong) = buy_everything(&game, &mut draft).await;
    for kind in SHOPS {
        let rows = sqlx::query_as::<_, (String, String)>(
            "SELECT id, name FROM catalog WHERE edition = 'SR6' AND kind = ?
             AND data_json ->> 'isGroup' IS NULL AND data_json ->> 'soldAs' IS NULL
             AND data_json ->> 'partOf' IS NULL",
        );
        for (id, name) in rows.bind(kind).fetch_all(&game.pool).await.unwrap() {
            if !had.contains(&id) {
                wrong.push(format!("{kind} {name}: can't be had"));
            }
        }
    }
    for w in &wrong {
        println!("{w}");
    }
    assert_eq!(wrong.len(), 0);
}

/// One of each kind, and a mystic adept and a technomancer who have and know all there is. For
/// tests of files.
pub(super) async fn everyone() -> (SqlitePool, Vec<CharacterBase>) {
    let game = game().await;
    let preset = presets(&game.pool).await.unwrap().remove(0);
    let mut all = vec![];
    for kind in KINDS {
        let mut notes = vec![];
        let draft = Box::pin(build(&game, &preset, kind, &mut notes)).await;
        let mut draft = draft.unwrap_or_else(|| panic!("{kind:?}: {notes:?}"));
        draft.name = format!("{kind:?}");
        let mut more = draft.clone();
        all.push(draft);
        let learned = match kind {
            MysticAdept => {
                let spells = sr6_shop::list(&game.pool, "spells/spells").await.unwrap();
                more.spells.clear();
                for s in spells {
                    let one = spell(&game.pool, &s.name, s.name.clone()).await.unwrap();
                    more.spells.push(one);
                }
                let powers = sr6_shop::list(&game.pool, "powers/powers").await.unwrap();
                more.adept_powers.clear();
                for p in powers {
                    let id = p.name.clone();
                    let one = personafix_data::sr6_magic::power(&game.pool, &p.name, id).await;
                    more.adept_powers.push(one.unwrap().0);
                }
                Box::pin(buy_everything(&game, &mut more)).await;
                "metamagic/metamagics"
            }
            Technomancer => {
                let forms = resonance(&game.pool).await.unwrap().forms;
                more.complex_forms = forms.into_iter().map(|f| f.entry).collect();
                "echoes/echoes"
            }
            _ => continue,
        };
        for kind in [learned, "martialarts/martialarts", "martialarts/techniques"] {
            let rows = sqlx::query_as::<_, (String, String, String)>(
                "SELECT id, name, data_json FROM catalog WHERE edition = 'SR6' AND kind = ?",
            );
            for (id, name, data) in rows.bind(kind).fetch_all(&game.pool).await.unwrap() {
                more.items.push(OwnedItem {
                    id: id.clone(),
                    kind: kind.to_string(),
                    catalog_id: id,
                    name,
                    quantity: 1.0,
                    data: serde_json::from_str(&data).unwrap(),
                    ..Default::default()
                });
            }
        }
        more.name = format!("{kind:?} with everything");
        all.push(more);
    }
    (game.pool, all.iter().map(CharacterDraft::as_base).collect())
}
