//! Drugs, bought and home-made.

use personafix_core::engine::drugs::DRUG;
use personafix_core::model::items::OwnedItem;
use serde_json::json;

use super::magic::element;
use crate::error::ImportResult;

fn drug(item: &OwnedItem) -> ImportResult<String> {
    let components = match item.data.get("drugcomponents") {
        Some(list) => list.clone(),
        None => json!(""),
    };
    let grade = match item.field("drug_grade") {
        "" => "Standard",
        grade => grade,
    };
    let data = json!({
        "sourceid": item.catalog_id,
        "guid": item.id,
        "name": item.name,
        "category": item.field("category"),
        "quantity": item.quantity.to_string(),
        "drugcomponents": components,
        "availability": item.field("avail"),
        "cost": item.field("cost"),
        "rating": item.field("rating"),
        "threshold": item.field("threshold"),
        "grade": grade,
        "source": item.field("source"),
        "page": item.field("page"),
        "discountedcost": if item.discounted { "True" } else { "False" },
    });
    element("drug", &data)
}

pub(super) fn xml(items: &[OwnedItem]) -> ImportResult<String> {
    let all = items.iter().filter(|i| i.kind == DRUG).map(drug);
    let all = all.collect::<ImportResult<Vec<_>>>()?.concat();
    Ok(format!("  <drugs>{all}</drugs>\n"))
}
