//! What an item from the catalogue costs at a given rating and grade.

use personafix_core::engine::expr::{self, Cost};
use personafix_core::model::{augmentations::AugmentationGrade, edition::Edition};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    /// In nuyen, with the grade's markup. The lowest price if the player may choose one.
    pub cost: i64,
    /// The highest price the player may choose, if they may.
    pub max_cost: Option<i64>,
    /// In hundredths, before the grade changes it. 0 for ordinary gear.
    pub essence: i32,
    /// None: the item has no rating.
    pub max_rating: Option<u8>,
    pub min_rating: u8,
    /// Genetic work, which has no grade.
    pub ungraded: bool,
}

fn grade_name(edition: Edition, grade: AugmentationGrade) -> &'static str {
    match (grade, edition) {
        (AugmentationGrade::Standard, _) => "Standard",
        (AugmentationGrade::Alpha, _) => "Alphaware",
        (AugmentationGrade::Beta, _) => "Betaware",
        (AugmentationGrade::Delta, _) => "Deltaware",
        (AugmentationGrade::Used, Edition::SR4) => "Standard (Second-Hand)",
        (AugmentationGrade::Used, _) => "Used",
    }
}

async fn item(pool: &SqlitePool, edition: Edition, kind: &str, name: &str) -> DataResult<Value> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ? ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(name)
    .fetch_optional(pool)
    .await?;
    let (json,) =
        row.ok_or_else(|| DataError::Invalid(format!("no {edition} item '{name}' in {kind}")))?;
    serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))
}

/// `kind` is a catalogue kind such as "weapons/weapons". `rating` is ignored for items without one.
pub async fn quote(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    name: &str,
    rating: u8,
    grade: Option<AugmentationGrade>,
) -> DataResult<Quote> {
    let data = item(pool, edition, kind, name).await?;
    let field = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or("").trim();
    let max_rating = field("rating").parse().ok().filter(|r| *r > 0);
    let min_rating = field("minrating").parse().unwrap_or(1).max(1);
    let rating = match max_rating {
        Some(max) => rating.clamp(min_rating, max),
        None => rating.max(1),
    };
    let vars = [
        ("Rating", f64::from(rating)),
        ("MinRating", f64::from(min_rating)),
    ];
    let invalid = |e: expr::ExprError| DataError::Invalid(format!("{name}: {e}"));

    let ungraded = field("forcegrade") == "None";
    let markup = match grade.filter(|_| !ungraded) {
        None => 1.0,
        Some(grade) => {
            let file = kind.split('/').next().unwrap_or_default();
            let wanted = grade_name(edition, grade);
            let data = item(pool, edition, &format!("{file}/grades"), wanted).await?;
            data.get("cost")
                .and_then(Value::as_str)
                .and_then(|c| c.parse::<f64>().ok())
                .ok_or_else(|| DataError::Invalid(format!("grade {wanted} has no price")))?
        }
    };
    let nuyen = |value: f64| (value * markup).round() as i64;
    let (cost, max_cost) = match field("cost") {
        "" => (0, None),
        text => match expr::cost(text, &vars).map_err(invalid)? {
            Cost::Fixed(value) => (nuyen(value), None),
            Cost::Variable { min, max } => (nuyen(min), Some(nuyen(max.unwrap_or(1_000_000.0)))),
            Cost::ParentMultiple(_) => {
                return Err(DataError::Invalid(format!(
                    "{name} is priced by what it's fitted to"
                )));
            }
        },
    };
    let essence = match field("ess") {
        "" => 0,
        text => (expr::evaluate(text, &vars).map_err(invalid)? * 100.0).round() as i32,
    };
    Ok(Quote {
        cost,
        max_cost,
        essence,
        max_rating,
        min_rating,
        ungraded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn game() -> SqlitePool {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
        SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap()
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn prices_follow_rating_and_grade() {
        let pool = game().await;
        let ware = |edition, name, rating, grade| {
            let pool = pool.clone();
            async move {
                let kind = "cyberware/cyberwares";
                let q = quote(&pool, edition, kind, name, rating, Some(grade)).await;
                let q = q.unwrap();
                (q.cost, q.essence)
            }
        };
        use AugmentationGrade::{Alpha, Standard, Used};
        let wired = "Wired Reflexes";
        assert_eq!(ware(Edition::SR4, wired, 2, Standard).await, (32_000, 300));
        assert_eq!(ware(Edition::SR4, wired, 2, Alpha).await, (64_000, 300));
        assert_eq!(ware(Edition::SR4, wired, 1, Used).await, (5_500, 200));
        assert_eq!(ware(Edition::SR5, wired, 1, Alpha).await, (46_800, 200));
    }

    /// Items whose price depends on something else are errors, never 0¥.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn everything_the_builder_offers_has_a_price() {
        let pool = game().await;
        let kinds = [
            "weapons/weapons",
            "armor/armors",
            "vehicles/vehicles",
            "cyberware/cyberwares",
            "bioware/biowares",
        ];
        let mut failed = Vec::new();
        for edition in [Edition::SR4, Edition::SR5] {
            for kind in kinds {
                let names: Vec<(String,)> =
                    sqlx::query_as("SELECT name FROM catalog WHERE edition = ? AND kind = ?")
                        .bind(edition.to_string())
                        .bind(kind)
                        .fetch_all(&pool)
                        .await
                        .unwrap();
                for (name,) in names {
                    if let Err(e) = quote(&pool, edition, kind, &name, 1, None).await {
                        failed.push(format!("{edition} {name}: {e}"));
                    }
                }
            }
        }
        // Priced by the item they hold or are fitted to.
        let depends = ["SR4 Modular Cyberlimb:", "SR5 Chemical Gland"];
        let all = failed.len();
        failed.retain(|f| !depends.iter().any(|d| f.starts_with(d)));
        assert_eq!(all - failed.len(), 6);
        assert!(
            failed.is_empty(),
            "{}:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }
}
