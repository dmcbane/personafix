//! The actions of the game data are all understood.

use std::collections::BTreeSet;

use personafix_core::{engine::actions, model::edition::Edition};
use personafix_data::{actions::listed, catalog};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

/// Each action for trained fighters can be learned: as a technique, or as a quality.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn what_needs_training_can_be_learned() {
    let pool = game().await;
    let all = listed(&pool, Edition::SR5).await.unwrap();
    let mut known = BTreeSet::new();
    for kind in ["martialarts/techniques", "qualities/qualities"] {
        let items = catalog::listed(&pool, Edition::SR5, kind).await.unwrap();
        known.extend(items.into_iter().map(|i| i.name.to_lowercase()));
    }
    let trained: Vec<_> = all.iter().filter(|a| a.training).collect();
    assert_eq!(trained.len(), 24);
    for action in trained {
        let needed = match actions::replaces_willpower(action) {
            true => &action.name,
            false => actions::technique(&action.name),
        };
        assert!(
            known.contains(&needed.to_lowercase()),
            "{}: {needed}",
            action.name
        );
    }
}
