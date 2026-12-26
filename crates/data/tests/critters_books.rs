//! Critters of books a table doesn't use can't be chosen, but those there are stay as they are.

use personafix_core::model::{edition::Edition, house_rules::HouseRules};
use personafix_data::critters::{self, CritterOrder};
use personafix_data::layer::Layer;
use sqlx::SqlitePool;
use std::collections::BTreeSet;

#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn only_critters_of_the_books_in_use_are_offered() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    for edition in [Edition::SR4, Edition::SR5] {
        let all = critters::list(&pool, edition).await.unwrap();
        let house = HouseRules {
            books: Some(vec![edition.to_string()]),
            ..Default::default()
        };
        let layer = Layer::new(&pool, edition, &[], &house).await.unwrap();
        let few = critters::list(&layer.pool, edition).await.unwrap();
        assert!(!few.is_empty() && few.len() < all.len(), "{edition}");
        let left: BTreeSet<_> = few.iter().map(|c| c.source.clone()).collect();
        assert_eq!(left, BTreeSet::from([edition.to_string()]));
        let gone = all.iter().find(|c| !left.contains(&c.source)).unwrap();
        let order = CritterOrder {
            id: gone.id.clone(),
            force: if gone.ask.is_empty() { 0 } else { 3 },
            ..Default::default()
        };
        let (draft, _) = critters::build(&layer.pool, edition, &order).await.unwrap();
        let name = draft.metatype.name();
        assert!(gone.name.starts_with(name), "{name}");
    }
}
