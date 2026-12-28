//! Maneuvers of a team. They aren't in the repository: they come from the user's own books.

use personafix_core::model::{
    edition::Edition,
    tactics::{Maneuver, SHIFTS, Shift},
};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{self, CatalogItem},
    metatypes::field,
};

const KIND: &str = "tactics/maneuvers";

/// "defense 3, attack 1/2": three dice for defense, and one for attacks for every two hits.
fn shifts(text: &str) -> Option<Vec<Shift>> {
    let one = |part: &str| {
        let (on, amount) = part.trim().split_once(' ')?;
        let (by, per) = match amount.split_once('/') {
            Some((by, per)) => (by, per.parse().ok().filter(|per| *per > 0)?),
            None => (amount, 0),
        };
        SHIFTS.contains(&on).then_some(Shift {
            on: on.to_string(),
            by: by.parse().ok()?,
            per,
        })
    };
    let parts = text.split(',').filter(|p| !p.trim().is_empty());
    parts.map(one).collect()
}

fn read(item: CatalogItem) -> DataResult<Maneuver> {
    let text = |key: &str| field(&item.data, key).unwrap_or_default().to_string();
    let odd = |key: &str| DataError::Invalid(format!("{}: {key} is {:?}", item.name, text(key)));
    Ok(Maneuver {
        name: item.name.clone(),
        hits: text("hits").parse().map_err(|_| odd("hits"))?,
        team: shifts(&text("team")).ok_or_else(|| odd("team"))?,
        enemy: shifts(&text("enemy")).ok_or_else(|| odd("enemy"))?,
        note: text("note"),
        source: item.source.clone(),
        page: item.page.clone(),
    })
}

/// Empty: the game data has none. SR4 has no rules for them.
pub async fn maneuvers(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Maneuver>> {
    let rows = catalog::everything(pool, edition, KIND).await?;
    rows.into_iter().map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(data: serde_json::Value) -> CatalogItem {
        CatalogItem {
            kind: KIND.to_string(),
            id: "honking".to_string(),
            name: "Honking".to_string(),
            category: String::new(),
            source: "XX".to_string(),
            page: "7".to_string(),
            data,
        }
    }

    #[test]
    fn a_maneuver_changes_both_sides() {
        let found = read(item(
            json!({ "hits": "9", "team": "defense 7, attack 1/5", "enemy": "all -6", "note": "Loud" }),
        ))
        .unwrap();
        let shift = |on: &str, by, per| Shift {
            on: on.to_string(),
            by,
            per,
        };
        assert_eq!(found.hits, 9);
        assert_eq!(found.team, [shift("defense", 7, 0), shift("attack", 1, 5)]);
        assert_eq!(found.enemy, [shift("all", -6, 0)]);
        assert_eq!(found.note, "Loud");
    }

    #[test]
    fn what_cannot_be_read_is_an_error() {
        for odd in [
            json!({}),
            json!({ "hits": "many" }),
            json!({ "hits": "1", "team": "feathers 3" }),
            json!({ "hits": "1", "team": "attack" }),
            json!({ "hits": "1", "enemy": "attack 1/0" }),
        ] {
            assert!(read(item(odd.clone())).is_err(), "{odd}");
        }
    }
}
