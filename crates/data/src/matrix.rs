//! What the catalogue says about using the Matrix, for [`personafix_core::engine::matrix`].

use personafix_core::{
    engine::matrix::{Action, Facts},
    model::edition::Edition,
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

pub async fn facts(pool: &SqlitePool, edition: Edition) -> DataResult<Facts> {
    let kind = match edition {
        Edition::SR4 => "programs/programs",
        _ => "actions/actions",
    };
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog WHERE edition = ? AND kind = ? ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let mut facts = Facts::default();
    for (name, json) in rows {
        let data: Value =
            serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        let text = |path: &str| {
            let found = data.pointer(path).and_then(Value::as_str);
            found.unwrap_or_default().to_string()
        };
        if edition == Edition::SR4 {
            if text("/category") == "Hacking" {
                facts.hacking.insert(name.clone());
            }
            facts.program_skills.insert(name, text("/skill"));
        } else if text("/category") == "Matrix" {
            facts.actions.push(Action {
                name,
                dice: text("/test/dice"),
                limit: text("/test/limit"),
                // Those are no actions, so they take none.
                defense: text("/type") == "No",
            });
        }
    }
    Ok(facts)
}
