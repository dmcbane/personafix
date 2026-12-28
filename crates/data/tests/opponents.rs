//! The opponents of the user's own books. No name or value of them is in here.

use std::path::Path;

use personafix_core::model::edition::Edition;
use personafix_data::opponents;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

async fn game_data() -> SqlitePool {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game_data.db");
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    SqlitePool::connect_with(options).await.unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db with the user's own books"]
async fn every_stat_block_can_be_fought_with() {
    let pool = game_data().await;
    for (edition, highest) in [(Edition::SR4, 6), (Edition::SR5, 6), (Edition::SR6, 10)] {
        let all = opponents::list(&pool, edition).await.unwrap();
        for rating in 0..=highest {
            let found = all.iter().filter(|o| o.rating == rating);
            let leads = found.clone().filter(|o| o.lieutenant).count();
            assert!(leads > 0 && found.count() > leads, "{edition:?} {rating}");
        }
        for one in &all {
            let what = format!("{edition:?} {}", one.name);
            assert!(
                one.boxes >= 9 && one.initiative > 0 && one.dice > 0,
                "{what}"
            );
            assert!(one.attributes.iter().all(|a| a.value > 0), "{what}");
            assert!(!one.skills.is_empty() && !one.lines.is_empty(), "{what}");
            assert_eq!(one.armor.is_none(), edition == Edition::SR4, "{what}");
            let printed = serde_json::to_string(one).unwrap();
            assert!(!printed.contains("Order #"), "{what}: whose book it is");
        }
        // Knowledge has no attribute here, nor have groups with several.
        let skills = all.iter().flat_map(|o| &o.skills);
        let (known, unknown): (Vec<_>, Vec<_>) = skills.partition(|s| !s.attribute.is_empty());
        for s in &unknown {
            println!("{edition:?} without an attribute: {} {}", s.name, s.group);
        }
        assert!(known.len() > 5 * unknown.len(), "{edition:?}");
    }
}
