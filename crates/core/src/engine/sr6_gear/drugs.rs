//! Drugs and toxins that a character has. p. 121-125.

use serde_json::Value;

use super::data::text;
use crate::engine::drugs::DrugSheet;
use crate::model::items::OwnedItem;

/// Lines for display, in the data's own words.
fn facts(item: &OwnedItem) -> Vec<String> {
    let mut out = vec![];
    for change in item.data["modifiers"].as_array().into_iter().flatten() {
        if let (Some(target), Some(by)) = (change["target"].as_str(), change["value"].as_i64()) {
            out.push(format!("{target} {by:+}"));
        }
    }
    let list = |field: &str| {
        let all = item.data[field].as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
    };
    let power = item.data["power"].as_i64();
    for (label, value) in [
        ("causes", list("statuses")),
        ("taken by", list("vector").to_lowercase()),
        ("works after", text(item, "speedText").to_lowercase()),
        ("lasts", text(item, "durationText").to_string()),
        ("power", power.map_or(String::new(), |p| p.to_string())),
    ] {
        if !value.is_empty() {
            out.push(format!("{label} {value}"));
        }
    }
    out
}

pub fn of(items: &[OwnedItem]) -> Vec<DrugSheet> {
    let mine = items.iter().filter(|i| i.kind == "drugs/drugs");
    mine.map(|i| DrugSheet {
        item_id: i.id.clone(),
        name: i.name.clone(),
        quantity: i.quantity,
        taken: i.active,
        facts: facts(i),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_drug_says_what_it_does() {
        let cocoa = OwnedItem {
            kind: "drugs/drugs".to_string(),
            data: json!({"modifiers": [{"target": "Sleep", "value": -2}], "vector": ["Cup"],
                "durationText": "a while", "power": 3}),
            ..Default::default()
        };
        let facts = &of(&[cocoa])[0].facts;
        assert_eq!(
            *facts,
            ["Sleep -2", "taken by cup", "lasts a while", "power 3"]
        );
    }
}
