//! What the user's own game data says about Heat and dearer lifestyles is applied. Nothing from the
//! book is here.

use personafix_core::{
    engine::people::heat,
    model::{character::CharacterDraft, items::OwnedItem, qualities::Quality},
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

async fn entries(kind: &str) -> Vec<Value> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.expect("game_data.db");
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ?")
            .bind(kind)
            .fetch_all(&pool)
            .await
            .unwrap();
    let read = |(json,): &(String,)| serde_json::from_str(json).unwrap();
    rows.iter().map(read).collect()
}

fn blank() -> CharacterDraft {
    serde_json::from_value(json!({
        "name": "", "edition": "SR6", "metatype": "Human", "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_infected_pay_more_for_a_lifestyle() {
    let mut checked = 0;
    for entry in entries("qualities/qualities").await {
        if entry["infectedMaximums"].is_null() {
            continue;
        }
        let name = entry["name"].as_str().unwrap().to_string();
        let mut draft = blank();
        draft.items = vec![OwnedItem {
            id: "home".to_string(),
            name: "Hut".to_string(),
            kind: "lifestyles/lifestyles".to_string(),
            quantity: 1.0,
            data: json!({"cost": "1000"}),
            ..Default::default()
        }];
        draft.qualities = vec![Quality {
            name: name.clone(),
            data: Some(entry),
            ..Default::default()
        }];
        assert!(draft.item_costs()["home"] > 1_000.0, "{name}");
        checked += 1;
    }
    assert!(checked > 10);
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn what_steps_do_to_heat_can_be_read() {
    let mut checked = 0;
    for entry in entries("qualities/paths").await {
        heat::price(&entry, 9).unwrap();
        heat::change(&entry, 9).unwrap();
        checked += usize::from(!entry["heat"].is_null());
    }
    assert!(checked > 0);
}
