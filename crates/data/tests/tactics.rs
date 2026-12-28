//! The maneuvers in the local game data. What they do is in the user's books, not here.

use personafix_core::model::edition::Edition;
use personafix_data::tactics::maneuvers;
use sqlx::SqlitePool;

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_maneuver_can_be_read_and_does_something() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro")).await;
    let pool = pool.expect("game_data.db");
    for (edition, source) in [(Edition::SR5, "RG"), (Edition::SR6, "FS")] {
        let all = maneuvers(&pool, edition).await.expect("maneuvers");
        assert!(!all.is_empty(), "{edition:?} has none");
        for m in all {
            assert_eq!(m.source, source, "{}", m.name);
            assert!(!m.page.is_empty(), "{} has no page", m.name);
            let does = !m.team.is_empty() || !m.enemy.is_empty() || !m.note.is_empty();
            assert!(does, "{} does nothing", m.name);
        }
    }
    let sr4 = maneuvers(&pool, Edition::SR4).await.expect("maneuvers");
    assert!(sr4.is_empty());
}
