//! What the catalogue says about actions, for [`personafix_core::engine::actions`].

use personafix_core::{
    engine::actions::{Boost, Listed},
    model::edition::Edition,
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{self, CatalogItem},
};

/// The actions of the books in use. Only SR5 has them.
pub async fn listed(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Listed>> {
    if edition != Edition::SR5 {
        return Ok(vec![]);
    }
    let all = catalog::listed(pool, edition, "actions/actions").await?;
    all.iter().map(read).collect()
}

fn read(item: &CatalogItem) -> DataResult<Listed> {
    let text = |data: &Value, path: &str| {
        let found = data.pointer(path).and_then(Value::as_str);
        found.unwrap_or_default().to_string()
    };
    let wrong = |what: String| DataError::Invalid(format!("{}: {what}", item.name));
    let cost = |field: &str| {
        let found = text(&item.data, field);
        match found.trim() {
            "" => Ok(0),
            number => number
                .parse()
                .map_err(|_| wrong(format!("{field} {number}"))),
        }
    };
    // One stands alone, several are a list.
    let boosts = match item.data.pointer("/boosts/boost") {
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
        None => vec![],
    };
    let boost = |b: &Value| {
        let whole_turn = match text(b, "/duration").as_str() {
            "Rest of Turn" => true,
            "One Attack" => false,
            other => return Err(wrong(format!("duration {other}"))),
        };
        Ok(Boost {
            test: text(b, "/name"),
            dice: text(b, "/dicebonus"),
            limit: text(b, "/addlimit"),
            whole_turn,
        })
    };
    Ok(Listed {
        name: item.name.clone(),
        kind: text(&item.data, "/type"),
        initiative: cost("/initiativecost")?,
        edge: cost("/edgecost")?,
        source: item.source.clone(),
        page: item.page.clone(),
        dice: text(&item.data, "/test/dice"),
        limit: text(&item.data, "/test/limit"),
        boosts: boosts.into_iter().map(boost).collect::<DataResult<_>>()?,
        training: item.data.get("requireunlock").is_some(),
        specialization: text(&item.data, "/specname"),
        matrix: text(&item.data, "/category") == "Matrix",
    })
}
