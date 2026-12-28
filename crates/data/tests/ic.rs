//! The IC of the game data. No entry of any book is in here.

use std::path::Path;

use personafix_core::model::edition::Edition;
use personafix_data::ic;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

async fn game() -> SqlitePool {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game_data.db");
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    SqlitePool::connect_with(options).await.unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db with the user's own books"]
async fn both_later_editions_have_their_ic() {
    let pool = game().await;
    for (edition, least) in [(Edition::SR5, 17), (Edition::SR6, 13)] {
        let all = ic::kinds(&pool, edition).await.unwrap();
        assert!(all.len() >= least, "{edition:?}: {}", all.len());
        for one in &all {
            assert!(!one.effect.is_empty(), "{}", one.name);
            assert!(!one.name.ends_with(" IC"), "{}", one.name);
            // SR6 has no limits.
            assert_eq!(
                one.limit.is_empty(),
                edition == Edition::SR6,
                "{}",
                one.name
            );
        }
        let mut names: Vec<&str> = all.iter().map(|i| i.name.as_str()).collect();
        names.dedup();
        assert_eq!(names.len(), all.len());
    }
    assert!(ic::kinds(&pool, Edition::SR4).await.unwrap().is_empty());
}
