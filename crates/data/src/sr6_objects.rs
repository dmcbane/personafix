//! What it takes to work magic on a lifeless thing: `magic/objects` in the game data. Core p. 129.

use personafix_core::model::edition::Edition;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{DataError, DataResult, shop};

/// More dice than this are a mistake in the data.
const MOST: u32 = 60;

/// An entry's `object`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ObjectKind {
    /// Filled in from the entry itself.
    pub name: String,
    pub page: String,
    /// Dice against the spell.
    pub rating: u32,
    /// It can be more, as the gamemaster says.
    pub or_more: bool,
    /// Examples.
    pub such_as: String,
}

/// The kinds of things, the easiest first. Empty: the data was made without them.
pub async fn kinds(pool: &SqlitePool) -> DataResult<Vec<ObjectKind>> {
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, Edition::SR6, "magic/objects").await? {
        let name = listing.name;
        let kind = ObjectKind::deserialize(&data["object"])
            .map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        if !(1..=MOST).contains(&kind.rating) {
            let problem = format!("{name}: its rating can't be {}", kind.rating);
            return Err(DataError::Invalid(problem));
        }
        let page = shop::text(&data, "page").to_string();
        out.push(ObjectKind { name, page, ..kind });
    }
    out.sort_by_key(|k| k.rating);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sr6_shop::tests::shop;
    use serde_json::{Value, json};

    async fn read(objects: &[(&str, Value)]) -> DataResult<Vec<ObjectKind>> {
        let entry = |(name, object): &(&str, Value)| {
            let entry = json!({"name": name, "page": "4", "object": object});
            ("magic/objects", entry)
        };
        kinds(&shop(&objects.iter().map(entry).collect::<Vec<_>>()).await).await
    }

    #[tokio::test]
    async fn the_easiest_comes_first() {
        let all = [
            ("Robots", json!({"rating": 40, "orMore": true})),
            ("Mud", json!({"rating": 2, "suchAs": "puddles"})),
        ];
        let all = read(&all).await.unwrap();
        assert_eq!((all[0].name.as_str(), all[0].rating), ("Mud", 2));
        assert_eq!((all[1].or_more, all[1].page.as_str()), (true, "4"));
    }

    #[tokio::test]
    async fn what_makes_no_sense_is_an_error() {
        for odd in [
            json!({}),
            json!({"rating": 99}),
            json!({"rating": 2, "mood": 1}),
        ] {
            assert!(read(&[("Mud", odd)]).await.is_err());
        }
    }
}
