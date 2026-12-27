//! What the rules of the SR5 Matrix know by name is called so in the game data.

use personafix_core::model::edition::Edition;
use personafix_data::{catalog, matrix};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn names_of_the_rules_are_in_the_data() {
    let pool = game().await;
    for (kind, name) in [
        ("gear/gears", "Signal Scrub"),
        ("gear/gears", "Receiver"),
        ("gear/gears", "Vectored Signal Filter"),
        ("gear/gears", "Smartsoft"),
        ("cyberware/cyberwares", "Datajack"),
        ("cyberware/cyberwares", "Antennae"),
        ("armor/mods", "Fresnel Fabric"),
        ("echoes/echoes", "Quiet"),
    ] {
        let items = catalog::listed(&pool, Edition::SR5, kind).await.unwrap();
        assert!(items.iter().any(|i| i.name == name), "{kind} {name}");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn defenses_in_the_matrix_are_known() {
    let facts = matrix::facts(&game().await, Edition::SR5).await.unwrap();
    for action in &facts.actions {
        let named = action.name.ends_with(" Defense") && action.name != "Full Matrix Defense";
        assert_eq!(action.defense, named, "{}", action.name);
    }
    assert!(facts.actions.iter().any(|a| a.defense));
}
