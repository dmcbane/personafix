//! The table on sight of SR4 and SR5. It isn't in the repository: it comes from the user's own book.

use personafix_core::model::{edition::Edition, surroundings::SightRow};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{self, CatalogItem},
    metatypes::field,
};

const KIND: &str = "surroundings/sight";

fn read(item: CatalogItem) -> DataResult<SightRow> {
    let text = field(&item.data, "dice").unwrap_or_default();
    let dice: Result<Vec<i32>, _> = text.split_whitespace().map(str::parse).collect();
    match dice {
        Ok(dice) if !dice.is_empty() => Ok(SightRow {
            id: item.id,
            name: item.name,
            source: item.source,
            page: item.page,
            dice,
        }),
        _ => Err(DataError::Invalid(format!(
            "{}: dice are {text:?}",
            item.name
        ))),
    }
}

/// Empty: the game data has none.
pub async fn sight(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<SightRow>> {
    let rows = catalog::everything(pool, edition, KIND).await?;
    rows.into_iter().map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(dice: &str) -> CatalogItem {
        CatalogItem {
            kind: KIND.to_string(),
            id: "feathers".to_string(),
            name: "Feathers".to_string(),
            category: String::new(),
            source: "XX".to_string(),
            page: "7".to_string(),
            data: json!({ "dice": dice }),
        }
    }

    #[test]
    fn a_row_is_a_list_of_dice() {
        assert_eq!(read(item("-9 0 -7")).unwrap().dice, [-9, 0, -7]);
        for odd in ["", "-9 many"] {
            assert!(read(item(odd)).is_err(), "{odd}");
        }
    }
}
