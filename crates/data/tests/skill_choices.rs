//! What a player picks from for things that teach or change skills.

use personafix_core::model::edition::Edition;
use personafix_data::shop::describe;
use sqlx::SqlitePool;

async fn asks(kind: &str, name: &str) -> Option<Vec<String>> {
    let db = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{db}?mode=ro");
    let pool = SqlitePool::connect(&url);
    let found = describe(&pool.await.unwrap(), Edition::SR5, kind, name).await;
    found.unwrap().pick.map(|p| p.options)
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn choices_come_from_the_game_data() {
    let has = |all: &[String], name: &str| all.iter().any(|o| o == name);
    let groups = asks("qualities/qualities", "Incompetent").await.unwrap();
    assert!(has(&groups, "Firearms"));
    assert!(!has(&groups, "Pistols"));
    let known = asks("gear/gears", "Knowsoft").await.unwrap();
    assert!(has(&known, "Biology"));
    assert!(!has(&known, "Pistols"));
    // Its skill and attribute are given.
    let settled = asks("qualities/qualities", "Empathic Listener").await;
    assert_eq!(settled, None);
}
