//! The tables on sight from the user's own books. No value of them is in here.

use std::path::Path;

use personafix_core::model::edition::Edition;
use personafix_data::surroundings;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};

#[tokio::test]
#[ignore = "needs game_data.db with the user's own books"]
async fn every_way_of_seeing_has_its_dice() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game_data.db");
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    let pool = SqlitePool::connect_with(options).await.unwrap();
    let four = surroundings::sight(&pool, Edition::SR4).await.unwrap();
    assert!(four.len() > 4);
    for row in four {
        assert_eq!(row.dice.len(), 4, "{}", row.name);
        assert!(
            row.dice.iter().all(|d| *d <= 0) && row.dice[0] < 0,
            "{}",
            row.name
        );
    }
    let five = surroundings::sight(&pool, Edition::SR5).await.unwrap();
    assert_eq!((five.len(), five[0].id.as_str()), (1, "steps"));
    // Nothing, three steps, and what comes after them.
    assert!(five[0].dice.len() == 5 && five[0].dice[0] == 0);
    assert!(five[0].dice.is_sorted_by(|a, b| a > b));
    assert!(
        surroundings::sight(&pool, Edition::SR6)
            .await
            .unwrap()
            .is_empty()
    );
}
