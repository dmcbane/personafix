//! What the catalogue says about weapons in general, for [`personafix_core::engine::arms`].

use personafix_core::{engine::arms::Facts, model::edition::Edition};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

/// `weapons` names the ones to look up.
pub async fn facts(pool: &SqlitePool, edition: Edition, weapons: &[String]) -> DataResult<Facts> {
    let entries = async |kind: &str| -> DataResult<Vec<(String, Value)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, data_json FROM catalog WHERE edition = ? AND kind = ? ORDER BY rowid",
        )
        .bind(edition.to_string())
        .bind(kind)
        .fetch_all(pool)
        .await?;
        rows.into_iter().map(read).collect()
    };
    let mut facts = Facts {
        ranges: entries("ranges/ranges").await?.into_iter().collect(),
        ..Default::default()
    };
    for (_, modifier) in entries("ranges/modifiers").await? {
        let dice = modifier.as_str().and_then(|dice| dice.parse().ok());
        facts.range_modifiers.push(dice.ok_or_else(|| {
            DataError::Invalid(format!("the dice for shooting far are {modifier}"))
        })?);
    }
    for (name, category) in entries("weapons/categories").await? {
        if let Some(takes) = category["@type"].as_str() {
            facts.weapon_types.insert(name, takes.to_string());
        }
    }
    for name in weapons {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT name, data_json FROM catalog
             WHERE edition = ? AND kind = 'weapons/weapons' AND name = ? ORDER BY rowid",
        )
        .bind(edition.to_string())
        .bind(name)
        .fetch_optional(pool)
        .await?;
        // One that isn't there is listed as missing on the sheet.
        facts.weapons.extend(row.map(read).transpose()?);
    }
    Ok(facts)
}

fn read((name, json): (String, String)) -> DataResult<(String, Value)> {
    let data = serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")));
    Ok((name, data?))
}
