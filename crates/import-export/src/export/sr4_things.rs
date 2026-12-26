//! What Chummer for SR4 asks of the things in its files. It refuses a file in which one of these
//! fields is missing or isn't a number.

use personafix_core::model::items::OwnedItem;
use serde_json::{Map, Value, json};

use super::people::uuid_of;
use crate::error::{ImportError, ImportResult};
use crate::items::text;

/// Text fields, whole numbers, and flags.
type Fields = (
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

const PRICED: &[&str] = &["name", "category", "avail", "cost", "source", "bonus"];

fn required(tag: &str) -> Option<Fields> {
    Some(match tag {
        "armormod" => (PRICED, &["b", "i", "maxrating", "rating"], &[]),
        "armor" => (
            &["name", "category", "b", "i", "avail", "source", "bonus"],
            &["cost"],
            &[],
        ),
        "cyberware" => (
            &[
                "name",
                "category",
                "ess",
                "capacity",
                "avail",
                "cost",
                "source",
                "subsystems",
                "bonus",
                "improvementsource",
            ],
            &["rating", "maxrating"],
            &[],
        ),
        "weapon" => (
            &[
                "name", "category", "type", "spec", "spec2", "damage", "ap", "mode", "rc", "ammo",
                "avail", "source",
            ],
            &["reach", "cost"],
            &[],
        ),
        "accessory" => (
            &["name", "mount", "rc", "avail", "cost", "source"],
            &[],
            &["included"],
        ),
        "weaponmod" => (
            &["name", "avail", "cost", "source"],
            &["slots"],
            &["included"],
        ),
        "lifestyle" => (
            &["name", "source"],
            &["cost", "dice", "multiplier", "months"],
            &["purchased"],
        ),
        "gear" => (
            &[
                "name", "category", "capacity", "avail", "cost", "cost3", "cost6", "extra",
                "bonus", "source",
            ],
            &["maxrating", "rating", "qty"],
            &[],
        ),
        "mod" => (
            &[
                "name",
                "category",
                "limit",
                "slots",
                "maxrating",
                "avail",
                "cost",
                "source",
            ],
            &["rating"],
            &["included"],
        ),
        "vehicle" => (
            &[
                "name",
                "category",
                "accel",
                "avail",
                "cost",
                "source",
                "locations",
            ],
            &["handling", "speed", "pilot", "body", "armor", "sensor"],
            &[],
        ),
        "quality" => (
            &[
                "name",
                "extra",
                "qualitytype",
                "qualitysource",
                "source",
                "page",
                "bonus",
            ],
            &["bp"],
            &["contributetolimit", "print"],
        ),
        "power" => (
            &["name", "extra", "pointsperlevel", "bonus"],
            &["rating", "maxlevel"],
            &["levels"],
        ),
        "techprogram" => (&["name", "tags"], &["rating"], &[]),
        "critterpower" => (
            &[
                "name", "extra", "category", "type", "action", "range", "duration", "source",
                "page", "bonus",
            ],
            &[],
            &[],
        ),
        "metamagic" => (
            &["name", "source", "page", "bonus", "improvementsource"],
            &[],
            &[],
        ),
        "improvement" => (
            &[
                "improvedname",
                "sourcename",
                "exclude",
                "improvementttype",
                "improvementsource",
                "customname",
            ],
            &["max", "min", "aug", "augmax", "val", "rating"],
            &["custom"],
        ),
        _ => return None,
    })
}

/// Fields that kinds of gear have beyond those of all.
fn of_category(entry: &Value) -> &'static [&'static str] {
    match text(entry, "category") {
        "Commlink" | "Commlink Upgrade" => &["response", "signal"],
        "Commlink Operating System" | "Commlink Operating System Upgrade" => {
            &["firewall", "system"]
        }
        _ => &[],
    }
}

/// An entry with everything Chummer asks for, and those in it as well.
pub(super) fn complete(tag: &str, mut entry: Value) -> ImportResult<Value> {
    let numbers_of_kind = if tag == "gear" {
        of_category(&entry)
    } else {
        &[]
    };
    let name = text(&entry, "name").to_string();
    let Some((texts, numbers, flags)) = required(tag) else {
        return Ok(entry);
    };
    let Value::Object(fields) = &mut entry else {
        return Ok(entry);
    };
    let mut missing = |field: &str, value: &str| {
        let empty = fields.get(field).is_none_or(|v| *v == json!(""));
        if empty {
            fields.insert(field.to_string(), json!(value));
        }
    };
    texts.iter().for_each(|f| missing(f, ""));
    numbers.iter().for_each(|f| missing(f, "0"));
    numbers_of_kind.iter().for_each(|f| missing(f, "0"));
    flags.iter().for_each(|f| missing(f, "False"));
    let numbers = numbers.iter().chain(numbers_of_kind);
    for field in numbers {
        let value = fields[*field].as_str().unwrap_or("").trim().to_string();
        let whole = value.parse::<f64>().ok().filter(|n| n.abs() < 2e9);
        let Some(whole) = whole else {
            return Err(ImportError::Invalid(format!(
                "{name}: Chummer needs a number for {field}, and it is '{value}'"
            )));
        };
        fields.insert(field.to_string(), json!(format!("{whole:.0}")));
    }
    let id = fields.get("guid").and_then(Value::as_str).unwrap_or("");
    let id = match id {
        "" => uuid::Uuid::new_v4().to_string(),
        id => uuid_of(id),
    };
    fields.insert("guid".to_string(), json!(id));
    // Whatever is fitted in it. Bonuses aren't things, though they can use the same words.
    for (_, list) in fields.iter_mut().filter(|(name, _)| *name != "bonus") {
        let Value::Object(entries) = list else {
            continue;
        };
        for (tag, inside) in entries.iter_mut().filter(|(t, _)| required(t).is_some()) {
            *inside = match inside.take() {
                Value::Array(all) => {
                    let all = all.into_iter().map(|one| complete(tag, one));
                    Value::Array(all.collect::<ImportResult<_>>()?)
                }
                one @ Value::Object(_) => complete(tag, one)?,
                other => other,
            };
        }
    }
    Ok(entry)
}

/// Fields that mean something else here than in the game data, or than in files for SR5.
pub(super) fn settle(item: &OwnedItem, out: &mut Map<String, Value>) {
    let mut set = |field: &str, value: String| out.insert(field.to_string(), json!(value));
    // The highest rating is just "rating" in the game data.
    if item.data.get("maxrating").is_none() {
        let highest = item.field("rating").parse::<i32>();
        set("maxrating", highest.unwrap_or(item.rating).to_string());
    }
    // A price the player picks, of which only the range is known.
    if let Some(range) = item.field("cost").strip_prefix("Variable(") {
        let least: String = range.chars().take_while(char::is_ascii_digit).collect();
        set("cost", least);
    }
    if item.is_ware() {
        set("location", item.choice.clone());
        set("extra", String::new());
        if item.grade.is_none() {
            set("grade", "Standard".to_string());
        }
    }
    if item.kind == "lifestyles/lifestyles" {
        let named = |q: &OwnedItem| json!(format!("{} [{}LP]", q.name, q.field("lp")));
        let parts = item.children.iter();
        let named: Vec<Value> = parts
            .filter(|c| c.kind == "lifestyles/qualities")
            .map(named)
            .collect();
        out.insert("qualities".to_string(), json!({ "quality": named }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_chummer_asks_for_is_there() {
        let gun = json!({
            "guid": "item-1", "name": "Gun", "cost": "250.0",
            "bonus": {"weapon": "kept"},
            "accessories": {"accessory": [{"name": "Sight"}]},
            "underbarrel": {"weapon": {"name": "Launcher", "reach": ""}},
        });
        let whole = complete("weapon", gun).unwrap();
        assert_eq!(
            (&whole["cost"], &whole["reach"]),
            (&json!("250"), &json!("0"))
        );
        assert!(uuid::Uuid::parse_str(whole["guid"].as_str().unwrap()).is_ok());
        assert_eq!(whole["bonus"], json!({"weapon": "kept"}));
        let sight = &whole["accessories"]["accessory"][0];
        assert_eq!(sight["included"], "False");
        assert_eq!(whole["underbarrel"]["weapon"]["reach"], "0");
        let link = complete("gear", json!({"category": "Commlink"})).unwrap();
        assert_eq!(link["response"], "0");
    }

    #[test]
    fn what_isnt_a_number_is_an_error() {
        let car = json!({"name": "Car", "speed": "fast"});
        let error = complete("vehicle", car).unwrap_err().to_string();
        assert!(error.contains("Car") && error.contains("fast"), "{error}");
    }
}
