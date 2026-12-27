//! What an Awakened SR6 character learns, from the game data. The fields are described in
//! `docs/parity/sr6-data.md`.

use personafix_core::{
    engine::{sr6_gear::data::rules_of, sr6_magic::powers},
    model::{
        edition::Edition,
        magic::{AdeptPower, Spell},
    },
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, choices::Pick, shop, sr6::split_name, sr6_shop::picks};

const SR6: Edition = Edition::SR6;

/// A spell or ritual. Its numbers are read from its data when they are needed; the fields shared
/// with the other editions are filled in to be shown.
pub async fn spell(pool: &SqlitePool, name: &str, id: String) -> DataResult<Spell> {
    let (_, data) = shop::entry(pool, SR6, "spells/spells", name).await?;
    made(id, data).map_err(DataError::Invalid)
}

/// The spell of an entry.
pub fn made(id: String, data: Value) -> Result<Spell, String> {
    let spell = Spell::new(id, data)?;
    let data = spell.data.as_ref().unwrap_or(&Value::Null);
    let keywords = data["keywords"].as_array().into_iter().flatten();
    let keywords: Vec<&str> = keywords.filter_map(Value::as_str).collect();
    Ok(Spell {
        drain: data["drainValue"]
            .as_i64()
            .map_or(String::new(), |d| d.to_string()),
        damage: data["damageType"].as_str().unwrap_or("").to_string(),
        descriptors: keywords.join(", "),
        ..spell.clone()
    })
}

/// A power without what the player picks for it, and what that can be.
pub async fn power(
    pool: &SqlitePool,
    name: &str,
    id: String,
) -> DataResult<(AdeptPower, Option<Pick>)> {
    let (_, data) = shop::entry(pool, SR6, "powers/powers", name).await?;
    let wanted = rules_of(&data, name)?.pick;
    let mut power = AdeptPower::new(id, data).map_err(DataError::Invalid)?;
    let Some(wanted) = wanted else {
        let power = powers::priced(&power)?;
        return Ok((power, None));
    };
    // The brackets in print say what to pick.
    power.name = split_name(name).0;
    let (pick, _) = picks(pool, &[], &wanted).await?;
    Ok((power, Some(pick)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::{
        Order,
        tests::{human, order},
    };
    use personafix_core::engine::sr6_magic::foci;
    use serde_json::json;

    async fn game() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        for (kind, data) in [
            (
                "spells/spells",
                json!({"name": "Hum", "category": "Health", "type": "M", "drainValue": 3,
                    "keywords": ["Loud", "Area"]}),
            ),
            (
                "powers/powers",
                json!({"name": "Itch (Limb)", "points": "0.5", "levels": "True",
                    "rules": {"pick": {"options": ["Nose", "Toe"]}}}),
            ),
            (
                "powers/powers",
                json!({"name": "Hop", "points": "1.5", "levels": "False"}),
            ),
            (
                "gear/gears",
                json!({"name": "Bauble", "cost": "Rating * 10", "ratingIs": "force",
                    "bondingKarma": "Rating", "magic": {"focus": {"": "power"}},
                    "rules": {"pick": {"kind": "powers/powers"}}}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '', ?)",
            )
            .bind(kind)
            .bind(data["name"].as_str())
            .bind(data["name"].as_str())
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn learns_from_the_game_data() {
        let pool = game().await;
        let hum = spell(&pool, "Hum", "1".to_string()).await.unwrap();
        assert_eq!(
            (hum.drain.as_str(), hum.descriptors.as_str()),
            ("3", "Loud, Area")
        );
        let (itch, pick) = power(&pool, "Itch (Limb)", "2".to_string()).await.unwrap();
        assert_eq!(
            (itch.name.as_str(), pick.unwrap().options.len()),
            ("Itch", 2)
        );
        let (hop, pick) = power(&pool, "Hop", "3".to_string()).await.unwrap();
        assert_eq!((hop.cost, hop.levels, pick), (150, false, None));
        assert!(power(&pool, "Skip", "4".to_string()).await.is_err());
    }

    #[tokio::test]
    async fn a_focus_is_made_for_a_power_and_what_that_is_for() {
        let pool = game().await;
        let draft = human(Edition::SR6);
        let order = Order {
            choice: "Itch (Toe)".to_string(),
            ..order("gear/gears", "Bauble", 4)
        };
        let mut id = || "1".to_string();
        let offer = crate::sr6_shop::offer(&pool, &draft, &order, None, &mut id).await;
        let offer = offer.unwrap();
        assert_eq!(
            offer.pick.unwrap().options,
            ["Hop", "Itch (Nose)", "Itch (Toe)"]
        );
        let given = powers::given(&offer.item).unwrap();
        assert_eq!(
            (given[0].name.as_str(), given[0].choice.as_str()),
            ("Itch", "Toe")
        );
        assert_eq!(foci::held(&offer.item).unwrap()[0].1, 2);
    }
}
