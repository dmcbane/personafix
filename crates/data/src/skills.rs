//! The skills there are, from the catalogue.

use personafix_core::{engine::pools::SkillFacts, model::edition::Edition};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

pub async fn facts(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<SkillFacts>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog
         WHERE edition = ? AND kind = 'skills/skills' ORDER BY name",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(name, json)| {
            let data: Value = serde_json::from_str(&json)
                .map_err(|e| DataError::Invalid(format!("skill {name}: {e}")))?;
            let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();
            let yes = |field: &str| matches!(text(field).as_str(), "Yes" | "True");
            Ok(SkillFacts {
                attribute: text("attribute"),
                category: text("category"),
                group: text("skillgroup"),
                defaults: yes("default"),
                exotic: yes("exotic"),
                name,
            })
        })
        .collect()
}
