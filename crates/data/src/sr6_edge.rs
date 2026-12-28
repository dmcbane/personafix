//! What the game data has for spending Edge in SR6. Core p. 45-48, 175.

use personafix_core::model::edition::Edition;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::{DataError, DataResult, shop};

/// When it is decided, by the roll it is used on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum When {
    Before,
    After,
    #[default]
    Any,
}

/// What the app does by itself once it is paid for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Does {
    /// Heals a box.
    Stun,
    Physical,
    /// Adds to the score.
    Initiative,
}

/// An entry's `edge`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct EdgeUse {
    /// These five are filled in from the entry itself.
    pub id: String,
    pub name: String,
    pub group: String,
    pub source: String,
    pub page: String,
    pub cost: u32,
    /// It takes a point of the attribute for good, and all Edge there is.
    pub burn: bool,
    pub when: When,
    /// The action it goes with. "": any.
    pub with: String,
    /// "Matrix Edge", "Resonance" or, for those of an optional rule, "Optional rule".
    pub needs: Vec<String>,
    /// It can be paid for several times at once.
    pub many: bool,
    pub does: Option<Does>,
    /// Boxes, or points of the score.
    pub amount: u32,
    pub summary: String,
}

fn checked(it: EdgeUse) -> Result<EdgeUse, String> {
    let name = &it.name;
    // Nothing makes it free (p. 46), and nobody has more than 7 to spend.
    if it.burn != (it.cost == 0) || it.cost > 7 {
        return Err(format!("{name}: it can't cost {} Edge", it.cost));
    }
    if it.does.is_some() != (1..=30).contains(&it.amount) {
        return Err(format!("{name}: it can't do {}", it.amount));
    }
    let known = |n: &String| ["Matrix Edge", "Resonance", "Optional rule"].contains(&n.as_str());
    match it.needs.iter().find(|n| !known(n)) {
        Some(odd) => Err(format!("{name}: needs an unknown '{odd}'")),
        None => Ok(it),
    }
}

/// Everything that Edge can be spent on, the cheapest first. Empty: the data was made without it.
pub async fn uses(pool: &SqlitePool) -> DataResult<Vec<EdgeUse>> {
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, Edition::SR6, "edge/uses").await? {
        let read = EdgeUse::deserialize(&data["edge"]).map_err(|e| e.to_string());
        let read = read.map_err(|e| format!("{}: {e}", listing.name));
        let named = read.and_then(|e| {
            checked(EdgeUse {
                group: shop::text(&data, "category").to_string(),
                page: shop::text(&data, "page").to_string(),
                source: shop::text(&data, "source").to_string(),
                name: listing.name,
                id: listing.id,
                ..e
            })
        });
        out.push(named.map_err(DataError::Invalid)?);
    }
    out.sort_by_key(|e| e.cost);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sr6_shop::tests::shop;
    use serde_json::{Value, json};

    async fn read(edge: Value) -> DataResult<Vec<EdgeUse>> {
        let entry =
            json!({"name": "Wink", "category": "Faces", "source": "XX", "page": "3", "edge": edge});
        uses(&shop(&[("edge/uses", entry)]).await).await
    }

    #[tokio::test]
    async fn prices_come_from_the_data() {
        let wink = json!({"cost": 6, "when": "after", "many": true, "does": "stun", "amount": 2});
        let wink = read(wink).await.unwrap().remove(0);
        assert_eq!((wink.name.as_str(), wink.cost), ("Wink", 6));
        assert_eq!((wink.source.as_str(), wink.page.as_str()), ("XX", "3"));
        assert_eq!((wink.when, wink.does), (When::After, Some(Does::Stun)));
        assert!(read(json!({"cost": 0, "burn": true})).await.is_ok());
    }

    #[tokio::test]
    async fn what_makes_no_sense_is_an_error() {
        for odd in [
            json!({"cost": 0}),
            json!({"cost": 8}),
            json!({"cost": 2, "burn": true}),
            json!({"cost": 2, "needs": ["luck"]}),
            json!({"cost": 2, "colour": "red"}),
            json!({"cost": 2, "does": "sing", "amount": 1}),
            json!({"cost": 2, "does": "stun"}),
            json!({"cost": 2, "amount": 1}),
        ] {
            assert!(read(odd.clone()).await.is_err(), "{odd}");
        }
    }
}
