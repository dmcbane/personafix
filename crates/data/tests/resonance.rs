//! What streams, paragons and qualities bring technomancers, and what they are asked.

use personafix_core::engine::resonance::{ECHO, PARAGON, action_skill};
use personafix_core::model::{
    character::CharacterDraft, edition::Edition, magic::ComplexForm, qualities::Quality,
};
use personafix_data::{choices::options, grants::settle, magic, shop};
use serde_json::{Value, json};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

async fn asked(pool: &SqlitePool, edition: Edition, kind: &str, name: &str) -> Vec<String> {
    let found = shop::describe(pool, edition, kind, name).await.unwrap();
    let pick = options(pool, edition, &found.data).await.unwrap();
    pick.expect("it asks").options
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_sourceror_has_the_echo_until_the_quality_goes() {
    let pool = game().await;
    let mut draft: CharacterDraft = serde_json::from_value(json!({
        "name": "", "edition": "SR5", "metatype": "Human", "magic_tradition": "Technomancer",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": null,
            "resonance": 5,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap();
    let name = "Resonant Stream: Sourceror";
    let found = shop::describe(&pool, Edition::SR5, "qualities/qualities", name);
    draft.qualities = vec![Quality {
        id: "stream".to_string(),
        name: name.to_string(),
        data: Some(found.await.unwrap().data),
        ..Default::default()
    }];
    for _ in 0..2 {
        let notes = settle(&pool, &mut draft, 6.0).await.unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        let echoes = draft.items.iter().map(|i| (i.kind.as_str(), &*i.name));
        assert_eq!(echoes.collect::<Vec<_>>(), [(ECHO, "Sourcerer Daemon")]);
    }
    draft.qualities.clear();
    settle(&pool, &mut draft, 6.0).await.unwrap();
    assert!(draft.items.is_empty());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn choices_have_their_options() {
    let pool = game().await;
    let forms = "complexforms/complexforms";
    let name = "Infusion of [Matrix Attribute]";
    let attributes = asked(&pool, Edition::SR5, forms, name).await;
    assert_eq!(
        attributes,
        ["Attack", "Data Processing", "Firewall", "Sleaze"]
    );
    let programs = asked(&pool, Edition::SR5, ECHO, "Resonance [Program]").await;
    assert!(programs.contains(&"Browse".to_string()) && programs.contains(&"Exploit".to_string()));
    // An advanced program, and an autosoft.
    assert!(!programs.iter().any(|p| p == "[Model] Evasion Autosoft"));
    let link = asked(&pool, Edition::SR4, ECHO, "Sprite Link").await;
    assert!(
        link.contains(&"Tank Sprite".to_string()) && link.len() == 10,
        "{link:?}"
    );
    let qualities = "qualities/qualities";
    let sprites = asked(&pool, Edition::SR5, qualities, "Sprite Affinity").await;
    assert_eq!(sprites.len(), 7);
    let actions = asked(&pool, Edition::SR5, qualities, "Codeslinger").await;
    assert!(actions.contains(&"Data Spike".to_string()));
    // Nothing is rolled to send a message.
    assert!(!actions.contains(&"Send Message".to_string()));
}

/// The skill of every Matrix action is the one the game data rolls it with.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn matrix_actions_use_the_skill_of_the_game_data() {
    let pool = game().await;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog WHERE edition = 'SR5' AND kind = 'actions/actions'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut checked = 0;
    for (name, json) in rows {
        let data: Value = serde_json::from_str(&json).unwrap();
        let dice = data["test"]["dice"].as_str().unwrap_or_default();
        // One is rolled with the better of two skills.
        if data["category"] != "Matrix" || name == "Popup" {
            continue;
        }
        let rolled = dice.split(" v. ").next().unwrap();
        let known = action_skill(&name).map(|s| format!("{{{s}}}"));
        match known {
            Some(skill) => assert!(rolled.contains(&skill), "{name}: {dice}"),
            // Defences, and what is done without a test.
            None => assert!(
                !rolled.contains("} + {") || rolled.contains("Icon"),
                "{name}: {dice}"
            ),
        }
        checked += 1;
    }
    assert!(checked > 60, "{checked}");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn paragons_offer_what_they_have() {
    let pool = game().await;
    let mut ids = (1..).map(|n: u32| n.to_string());
    let mut id = || ids.next().unwrap();
    let alias = magic::mentor_choices(&pool, Edition::SR4, PARAGON, "Alias", &mut id);
    let alias = alias.await.unwrap();
    assert_eq!(alias.len(), 2);
    // They only say what they give, and need no text of the player's.
    assert!(alias.iter().all(|c| c.pick.is_none()));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_complex_form_can_be_learned() {
    let pool = game().await;
    for (edition, kind, count) in [
        (Edition::SR4, "programs/programs", 71),
        (Edition::SR5, "complexforms/complexforms", 38),
    ] {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data_json FROM catalog WHERE edition = ? AND kind = ?")
                .bind(edition.to_string())
                .bind(kind)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(rows.len(), count);
        for (json,) in rows {
            let data: Value = serde_json::from_str(&json).unwrap();
            let form = ComplexForm::new("x".to_string(), data).unwrap();
            assert_eq!(form.rating > 0, edition == Edition::SR4);
            assert_eq!(form.fading.is_empty(), edition == Edition::SR4);
        }
    }
}
