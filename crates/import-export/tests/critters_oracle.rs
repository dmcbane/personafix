//! Critters that come with Chummer: their files are read with a critter's rules, and what the
//! game data makes of the same critters is what Chummer wrote down.

mod common;

use common::{physical_and_mental, saved_attribute, sr4_saves};
use personafix_core::engine::{ai, pools};
use personafix_core::ledger::projection::project;
use personafix_core::model::{character::CharacterBase, edition::Edition, items::OwnedItem};
use personafix_core::rules::sr4::SR4Rules;
use personafix_data::catalog::xml_to_json;
use personafix_data::{
    critters::{self, CritterOrder},
    shop, skills,
};
use personafix_import_export::{
    export::{people::Career, sr4::export_sr4, sr5::export_sr5},
    sr4, sr5,
};
use serde_json::Value;

fn number(node: &Value, field: &str) -> i32 {
    node[field].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db and Chummer's characters"]
async fn critters_in_files_are_critters() {
    let pool = common::pool().await;
    let facts = skills::facts(&pool, Edition::SR4).await.unwrap();
    let (mut count, mut numbers) = (0, 0);
    let mut differ = vec![];
    for (file, raw, base) in sr4_saves("").await {
        let limits = base.racial_limits.as_ref().unwrap();
        assert_eq!(
            limits.critter.is_some(),
            raw["iscritter"] == "True",
            "{file}"
        );
        let Some(critter) = &limits.critter else {
            continue;
        };
        count += 1;
        assert_eq!(
            critter.force,
            if base.metatype.name() == "Spirit of Fire" {
                6
            } else {
                0
            }
        );
        let now = project(&base, &[], &SR4Rules);
        for (code, ours) in physical_and_mental(&now.computed_attributes) {
            numbers += 1;
            let theirs = saved_attribute(&raw, code, "totalvalue");
            if ours != theirs {
                differ.push(format!("{file} {code}: {ours}, saved {theirs}"));
            }
        }
        let all = pools::of(&now, &facts).skills;
        for saved in raw["skills"]["skill"].as_array().unwrap() {
            if saved["rating"] == "0" || saved["knowledge"] == "True" {
                continue;
            }
            let name = saved["name"].as_str().unwrap();
            let ours = all
                .iter()
                .find(|s| s.name == name || s.name.starts_with(&format!("{name} (")));
            let ours = ours.and_then(|s| s.pool);
            numbers += 1;
            if ours != Some(number(saved, "totalvalue")) {
                differ.push(format!(
                    "{file} {name}: {ours:?}, saved {}",
                    saved["totalvalue"]
                ));
            }
        }
    }
    println!("{numbers} numbers of {count} critters");
    assert_eq!(count, 5);
    assert_eq!(differ, Vec::<String>::new());
}

async fn built(name: &str, order: CritterOrder) -> CharacterBase {
    let pool = common::pool().await;
    let all = critters::list(&pool, Edition::SR4).await.unwrap();
    let id = all.into_iter().find(|c| c.name == name).unwrap().id;
    let order = CritterOrder { id, ..order };
    let (draft, notes) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
    assert_eq!(notes, Vec::<String>::new());
    draft.as_base()
}

/// Values, lowest limits, skills and powers. The highest limits were changed by hand in some.
#[tokio::test]
#[ignore = "needs game_data.db and Chummer's characters"]
async fn the_game_data_makes_the_same_critters() {
    let saves = sr4_saves("").await;
    let find = |file: &str| saves.iter().find(|(name, ..)| name.contains(file)).unwrap();
    let stone = CritterOrder {
        force: 6,
        vessel: "Stone Homunculus".to_string(),
        ..Default::default()
    };
    let mut differ = vec![];
    for (file, order) in [
        ("Mastiff", CritterOrder::default()),
        ("Stone Homunculi", stone),
    ] {
        let (_, raw, saved) = find(file);
        let ours = built(saved.metatype.name(), order).await;
        for (code, value) in physical_and_mental(&ours.attributes) {
            let theirs = saved_attribute(raw, code, "value");
            if value != theirs {
                differ.push(format!("{file} {code}: {value}, saved {theirs}"));
            }
        }
        let limits = |base: &CharacterBase| {
            let l = base.racial_limits.clone().unwrap();
            [
                l.body,
                l.agility,
                l.reaction,
                l.strength,
                l.willpower,
                l.logic,
                l.intuition,
                l.charisma,
                l.edge,
            ]
        };
        assert_eq!(limits(&ours), limits(saved), "{file}");
        let skills = |base: &CharacterBase| {
            let mut all: Vec<_> = base
                .skills
                .iter()
                .map(|s| (s.name.clone(), s.rating))
                .collect();
            all.sort();
            all
        };
        let mine = skills(&ours);
        let changed = skills(saved).into_iter().filter(|s| !mine.contains(s));
        differ.extend(changed.map(|(name, rating)| format!("{file}: {name} {rating}")));
        let mut powers: Vec<_> = saved
            .items
            .iter()
            .filter(|i| i.kind.starts_with("critter"))
            .collect();
        powers.retain(|p| {
            !ours
                .items
                .iter()
                .any(|o| o.name == p.name && o.rating == p.rating)
        });
        differ.extend(
            powers
                .iter()
                .map(|p| format!("{file}: {} {}", p.name, p.rating)),
        );
    }
    // Raised by whoever made the character: the limits are those around the entry's number.
    let raised = ["Mastiff BOD: 2, saved 3", "Mastiff: Perception 4"];
    // The two optional powers that Magic 6 pays for.
    let chosen = ["Stone Homunculi: Fear 0", "Stone Homunculi: Guard 0"];
    assert_eq!(differ, [raised, chosen].concat());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_sr5_critter_comes_back_from_its_file() {
    let pool = common::pool().await;
    let all = critters::list(&pool, Edition::SR5).await.unwrap();
    let id = all
        .into_iter()
        .find(|c| c.name == "Spirit of Fire")
        .unwrap()
        .id;
    let order = CritterOrder {
        id,
        force: 4,
        ..Default::default()
    };
    let (draft, _) = critters::build(&pool, Edition::SR5, &order).await.unwrap();
    let base = draft.as_base();
    let xml = export_sr5(&base, &pool).await.unwrap();
    let chum = sr5::parse_str(&xml).unwrap();
    let again = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
    let critter = again.racial_limits.unwrap().critter.unwrap();
    let was = base.racial_limits.unwrap().critter.unwrap();
    assert_eq!(
        (critter.catalog_id, critter.force),
        (was.catalog_id, was.force)
    );
    assert_eq!(critter.optional_powers, was.optional_powers);
    assert_eq!(again.attributes.essence, base.attributes.essence);
    assert_eq!(again.attributes.magic, base.attributes.magic);
}

/// No save has an A.I. in it.
#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn an_ai_comes_back_from_its_file() {
    let pool = common::pool().await;
    let all = personafix_data::metatypes::list(&pool, Edition::SR5).await;
    let mut all = all.unwrap().into_iter().map(|o| o.limits);
    let limits = all.find(|l| l.metatype.name() == "A.I.").unwrap();
    assert_eq!((limits.depth, limits.body), (Some((1, 6)), (0, 0)));

    let order = CritterOrder {
        name: "Spirit of Fire".to_string(),
        force: 4,
        ..Default::default()
    };
    let (mut draft, _) = critters::build(&pool, Edition::SR5, &order).await.unwrap();
    draft.metatype = limits.metatype.clone();
    draft.racial_limits = Some(limits);
    draft.magic_tradition = None;
    let a = &mut draft.attributes;
    (a.body, a.agility, a.reaction, a.strength) = (0, 0, 0, 0);
    (a.magic, a.depth) = (None, Some(4));
    draft.items.clear();
    draft.skills.clear();
    let program = |name: &str| shop::Order::of(ai::PROGRAM, name);
    for name in ["Exploit", "Authority"] {
        let order = program(name);
        let mut id = || name.to_string();
        let offer = shop::offer(&pool, &draft, &order, None, &mut id);
        draft.items.push(offer.await.unwrap().item);
    }
    assert_eq!(draft.items[0].field("karma"), "5");
    assert_eq!(draft.items[1].field("karma"), "8");
    let base = draft.as_base();
    let xml = export_sr5(&base, &pool).await.unwrap();
    let chum = sr5::parse_str(&xml).unwrap();
    let again = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
    assert_eq!(again.attributes.depth, Some(4));
    assert!(ai::is_one(&again));
    assert_eq!(ai::karma_spent(&again), 13);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_sr4_critter_comes_back_from_its_file() {
    let pool = common::pool().await;
    let spirit = CritterOrder {
        force: 7,
        possession: "Possession".to_string(),
        ..Default::default()
    };
    for (name, order) in [("Spirit of Fire", spirit), ("Dog", Default::default())] {
        let base = built(name, order).await;
        let career = Career {
            events: &[],
            written: &[],
        };
        let (condition, extras) = Default::default();
        let made = export_sr4(&base, &condition, &career, &extras, &pool).await;
        let xml = made.unwrap().xml;
        let root = xml_to_json(&xml).unwrap();
        let again = sr4::import_sr4(&root, &pool, "c", "id").await.unwrap();
        let values = |c: &CharacterBase| format!("{:?}", c.attributes);
        assert_eq!(values(&again), values(&base), "{name}");
        let (now, was) = (again.racial_limits.unwrap(), base.racial_limits.unwrap());
        assert_eq!(now.body, was.body, "{name}");
        let (now, was) = (now.critter.expect(name), was.critter.unwrap());
        assert_eq!((now.magic, now.force), (was.magic, was.force), "{name}");
        assert_eq!(now.catalog_id, was.catalog_id);
        let names = |items: &[OwnedItem]| {
            let mut all: Vec<_> = items.iter().map(|i| i.label()).collect();
            all.sort();
            all
        };
        assert_eq!(names(&again.items), names(&base.items), "{name}");
    }
}
