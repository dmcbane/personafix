//! The weapons that qualities bring, in the real data.

use personafix_core::engine::{arms, two_forms};
use personafix_core::model::{character::CharacterDraft, edition::Edition};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use personafix_data::{grants, metatypes};
use serde_json::json;
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

/// Run Faster p. 102.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn horns_and_bite_belong_to_the_animal() {
    let game = game().await;
    let races = metatypes::list(&game, Edition::SR5).await.unwrap();
    for (race, own) in [
        ("Shapeshifter: Bovine", "Goring Horns"),
        ("Shapeshifter: Canine", "Bite (Canine Form)"),
    ] {
        let mut found = races.iter().map(|r| &r.limits);
        let limits =
            found.find(|l| l.metatype.name() == race && l.metavariant.as_deref() == Some("Human"));
        let mut d: CharacterDraft = serde_json::from_value(json!({
            "name": "Test", "edition": "SR5", "metatype": race, "racial_limits": limits.unwrap(),
            "attributes": {
                "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
                "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": 1,
                "resonance": null,
            },
            "skills": [], "skill_groups": [], "creation_points_spent": 0, "nuyen_spent": 0, "knowledge_skills": [], "qualities": [], "augmentations": [],
            "spells": [], "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [],
            "armor": [], "gear": [], "vehicles": [],
        }))
        .unwrap();
        grants::settle(&game, &mut d, 6.0).await.unwrap();
        let base = d.as_base();
        let animal = two_forms::as_animal(&base).unwrap();
        for (base, has) in [(base, false), (animal, true)] {
            let now = SR5Rules.apply_improvements(&base, &[]);
            let needed = arms::needed(&now);
            let facts = personafix_data::arms::facts(&game, Edition::SR5, &needed)
                .await
                .unwrap();
            let all = arms::of(&now, &facts).weapons;
            assert_eq!(all.iter().any(|w| w.name == own), has, "{race}");
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn weapons_of_qualities_can_be_found() {
    let game = game().await;
    for (code, edition) in [("SR4", Edition::SR4), ("SR5", Edition::SR5)] {
        let names: Vec<(String,)> = sqlx::query_as(
            "SELECT DISTINCT json_extract(data_json, '$.addweapon') FROM catalog
             WHERE edition = ? AND kind = 'qualities/qualities'
             AND json_type(data_json, '$.addweapon') = 'text'",
        )
        .bind(code)
        .fetch_all(&game)
        .await
        .unwrap();
        assert!(!names.is_empty());
        let names: Vec<String> = names.into_iter().map(|(name,)| name).collect();
        let facts = personafix_data::arms::facts(&game, edition, &names)
            .await
            .unwrap();
        let lost: Vec<_> = names
            .iter()
            .filter(|n| !facts.weapons.contains_key(*n))
            .collect();
        assert!(lost.is_empty(), "{code}: {lost:?}");
    }
}
