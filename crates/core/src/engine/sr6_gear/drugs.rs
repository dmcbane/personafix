//! Drugs and toxins that a character has. p. 121-125.

use serde_json::Value;

use super::data::text;
use crate::engine::drugs::DrugSheet;
use crate::model::items::OwnedItem;
use crate::model::said::{Said, name, word};
use crate::say;

/// Lines for display.
fn facts(item: &OwnedItem) -> Vec<Said> {
    let mut out = vec![];
    for change in item.data["modifiers"].as_array().into_iter().flatten() {
        if let (Some(target), Some(by)) = (change["target"].as_str(), change["value"].as_i64()) {
            out.push(say!(
                "{target} {by}",
                target = word(target),
                by = format!("{by:+}")
            ));
        }
    }
    let list = |field: &str| {
        let all = item.data[field].as_array().into_iter().flatten();
        all.filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
    };
    let power = item.data["power"].as_i64();
    let own = |text: String| name("", text);
    let given = |text: &str| !text.is_empty();
    let states = list("statuses");
    out.extend(given(&states).then(|| say!("causes {states}", states = own(states))));
    let ways = list("vector").to_lowercase();
    out.extend(given(&ways).then(|| say!("taken by {ways}", ways = own(ways))));
    let time = text(item, "speedText").to_lowercase();
    out.extend(given(&time).then(|| say!("works after {time}", time = own(time))));
    let time = text(item, "durationText").to_string();
    out.extend(given(&time).then(|| say!("lasts {time}", time = own(time))));
    out.extend(power.map(|power| say!("power {power}", power)));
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
        ..Default::default()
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
            active: true,
            ..Default::default()
        };
        let sheet = &of(&[cocoa])[0];
        // SR6 has no overdoses, so the screen offers no dose on top.
        assert_eq!((sheet.taken, sheet.doses), (true, 0));
        assert_eq!(
            sheet.facts,
            ["Sleep -2", "taken by cup", "lasts a while", "power 3"]
        );
    }
}
