//! Every weapon in the game data gets numbers, or is known to have text in their place.

use std::collections::{BTreeMap, BTreeSet};

use personafix_core::{
    engine::arms,
    model::{character::CharacterBase, edition::Edition, items::OwnedItem},
    rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules},
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

/// Damage that depends on what is fired or poured, or is written in a way that has no number.
const NO_NUMBER: [&str; 13] = [
    "Grenade",
    "Rocket",
    "Missile",
    "Mortar",
    "Special",
    "Chemical",
    "Toxin",
    "drone",
    "mines",
    "adius",
    "Drug",
    "Pepper Punch",
    "Narcoject",
];
const NO_NUMBER_IN_FULL: [&str; 6] = [
    "0",
    "as round",
    "Torpedo",
    "1-8S(e) (Special)",
    // A slip in the data.
    "1PP(f) (-1/m)",
    "as grenade",
];

fn base(edition: Edition, items: Vec<OwnedItem>) -> CharacterBase {
    let json = json!({
        "id": "", "campaign_id": "", "name": "", "edition": edition, "metatype": "Human",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": 3, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null, "items": items,
    });
    serde_json::from_value(json).unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_weapon_has_numbers() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let (mut wrong, mut no_ranges) = (BTreeSet::new(), BTreeMap::new());
    for edition in [Edition::SR4, Edition::SR5] {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, data_json FROM catalog WHERE edition = ? AND kind = 'weapons/weapons'",
        )
        .bind(edition.to_string())
        .fetch_all(&pool)
        .await
        .unwrap();
        let items = rows
            .into_iter()
            .enumerate()
            .map(|(i, (name, json))| OwnedItem {
                id: i.to_string(),
                kind: "weapons/weapons".to_string(),
                name,
                rating: 1,
                data: serde_json::from_str::<Value>(&json).unwrap(),
                ..Default::default()
            });
        let base = base(edition, items.collect());
        let mut c = match edition {
            Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
            _ => SR5Rules.apply_improvements(&base, &[]),
        };
        let skills = personafix_data::skills::facts(&pool, edition)
            .await
            .unwrap();
        c.pools = personafix_core::engine::pools::of(&c, &skills);
        let needed = arms::needed(&c);
        let facts = personafix_data::arms::facts(&pool, edition, &needed);
        let found = arms::of(&c, &facts.await.unwrap()).weapons;
        assert!(found.len() > 600);
        for (weapon, item) in found.iter().zip(&base.items) {
            let mut say = |what: &str| {
                wrong.insert(format!(
                    "{edition} {} ({}): {what}",
                    weapon.name, weapon.category
                ));
            };
            for problem in &weapon.problems {
                match problem.strip_prefix("the game data has no ranges for ") {
                    // Fired from orbit: only those who add this book from its pages have them.
                    Some("Exotic Ranged Weapons") if item.field("source") == "WAR" => {}
                    Some(category) => *no_ranges.entry(category.to_string()).or_insert(0) += 1,
                    None => say(problem),
                }
            }
            let mut known = skills.iter();
            if weapon.category != "Gear" && !known.any(|s| weapon.skill.starts_with(&s.name)) {
                say(&format!("there is no skill called {}", weapon.skill));
            }
            let raw = item.field("damage");
            let numbered = weapon.damage.starts_with(|c: char| c.is_ascii_digit());
            let text = NO_NUMBER
                .iter()
                .any(|w| raw.to_lowercase().contains(&w.to_lowercase()))
                || NO_NUMBER_IN_FULL.contains(&raw);
            if (!numbered || weapon.damage == raw && raw.contains("STR")) && !text {
                say(&format!("damage {raw}"));
            }
            if weapon.ap.contains(['{', '(']) || weapon.accuracy.contains(['{', '+']) {
                say(&format!("AP {} accuracy {}", weapon.ap, weapon.accuracy));
            }
        }
    }
    // SR4 gives these neither a range table nor the name of one.
    let expected = [
        ("Clubs", 1),
        ("Crossbows", 2),
        ("Cyberware Exotic Ranged Weapons", 2),
        ("Cyberware Throwing Weapons", 1),
        ("Exotic Ranged Weapons", 2),
        ("Special Weapons", 1),
        ("Sporting Rifles", 1),
        ("Vehicle Weapons", 3),
    ];
    let expected = expected.map(|(category, n)| (category.to_string(), n));
    assert_eq!(no_ranges, BTreeMap::from(expected));
    let list: Vec<_> = wrong.iter().cloned().collect();
    assert!(list.is_empty(), "{}:\n{}", list.len(), list.join("\n"));
}
