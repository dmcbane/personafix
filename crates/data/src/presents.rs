//! Gear and implants that come with a quality or another implant.

use personafix_core::model::{character::CharacterDraft, items::OwnedItem, qualities::GRANTED};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    shop::{self, Order, text},
};

struct Present {
    id: String,
    order: Order,
    parts: Vec<Order>,
}

fn many(node: &Value) -> Vec<&Value> {
    match node {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn order(kind: &str, node: &Value) -> Order {
    Order {
        id: text(node, "id").to_string(),
        rating: text(node, "rating").parse().unwrap_or(0),
        grade: kind.contains("ware/").then(|| "Standard".to_string()),
        ..Order::of(kind, text(node, "name"))
    }
}

fn from_bonus(source: &str, bonus: &Value, out: &mut Vec<Present>) {
    let mut add = |tag: &str, n: usize, kind: &str, node: &Value| {
        let parts = many(&node["children"]["child"]).into_iter();
        out.push(Present {
            id: format!("{GRANTED}{source}:{tag}{n}"),
            order: order(kind, node),
            parts: parts.map(|part| order(kind, part)).collect(),
        });
    };
    for (n, node) in many(&bonus["addware"]).into_iter().enumerate() {
        let kind = match text(node, "type").to_lowercase().as_str() {
            "bioware" => "bioware/biowares",
            _ => "cyberware/cyberwares",
        };
        add("ware", n, kind, node);
    }
    for (n, node) in many(&bonus["addgear"]).into_iter().enumerate() {
        // A technomancer's persona is no commlink here; `resonance` works it out.
        if text(node, "name") != "Living Persona" {
            add("gear", n, "gear/gears", node);
        }
    }
}

fn from_items(items: &[OwnedItem], out: &mut Vec<Present>) {
    for item in items.iter().filter(|i| i.in_use()) {
        from_bonus(&item.id, &item.data["bonus"], out);
        from_items(&item.children, out);
    }
}

fn wanted(character: &CharacterDraft) -> Vec<Present> {
    let mut out = vec![];
    for q in &character.qualities {
        if let Some(data) = &q.data {
            from_bonus(&q.id, &data["bonus"], &mut out);
        }
    }
    from_items(&character.items, &mut out);
    out
}

pub(crate) fn ids(character: &CharacterDraft) -> Vec<String> {
    wanted(character).into_iter().map(|p| p.id).collect()
}

/// Those the character doesn't have. What the game data doesn't know is noted.
pub(crate) async fn missing(
    pool: &SqlitePool,
    character: &CharacterDraft,
    notes: &mut Vec<String>,
) -> DataResult<Vec<OwnedItem>> {
    let mut out: Vec<OwnedItem> = vec![];
    for Present { id, order, parts } in wanted(character) {
        // In a file of Chummer's it is only marked as something that came with something else.
        let same = |i: &OwnedItem| {
            let named = i.name == order.name || (!order.id.is_empty() && i.catalog_id == order.id);
            i.id == id || (i.kind == order.kind && i.included && named)
        };
        if character.items.iter().any(same) {
            continue;
        }
        match make(pool, character, &id, &order, &parts).await {
            Ok(item) => out.push(item),
            Err(DataError::Invalid(problem)) => notes.push(problem),
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

pub(crate) async fn make(
    pool: &SqlitePool,
    character: &CharacterDraft,
    id: &str,
    order: &Order,
    parts: &[Order],
) -> DataResult<OwnedItem> {
    let mut count = 0;
    let mut new_id = || {
        count += 1;
        format!("{id}:part{count}")
    };
    let mut free = async |order: &Order| {
        let offer = shop::offer(pool, character, order, None, &mut new_id).await?;
        let mut item = offer.item;
        // Some are asked for by their id only.
        item.name = text(&item.data, "name").to_string();
        item.included = true;
        item.data["cost"] = Value::from("0");
        Ok::<_, DataError>(item)
    };
    let mut item = free(order).await?;
    for part in parts {
        item.children.push(free(part).await?);
    }
    item.id = id.to_string();
    Ok(item)
}
