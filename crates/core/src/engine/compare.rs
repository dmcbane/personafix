//! What differs between two states of a character, as a player reads it on the sheet.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value};

use super::bonus_guide::words::spaced;
use crate::model::character::ComputedCharacter;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    /// Where on the sheet it is.
    pub part: String,
    pub what: String,
    /// "": it wasn't there.
    pub before: String,
    pub after: String,
}

/// Parts of a character that the sheet shows, with a title. What isn't here is a means to
/// these, or it is money and karma.
const PARTS: &[(&str, &str)] = &[
    ("computed_attributes", "Attributes"),
    ("physical_condition_monitor", "Physical monitor"),
    ("stun_condition_monitor", "Stun monitor"),
    ("initiative", "Initiative"),
    ("initiative_dice", "Initiative dice"),
    ("effective_armor", "Armor"),
    ("impact_armor", "Impact armor"),
    ("pools", "Dice"),
    ("movement", "Movement"),
    ("arms", "Weapons and armor"),
    ("vehicles", "Vehicles"),
    ("matrix", "Matrix"),
    ("magic", "Magic"),
    ("resonance", "Resonance"),
    ("drugs", "Drugs"),
    ("critter", "Critter powers"),
];
/// The value that something is about, so it needs no name.
const MAIN: [&str; 6] = ["value", "pool", "dice", "rating", "facts", "details"];
/// For the app, or counted in another one.
const HIDDEN: [&str; 10] = [
    "id", "item_id", "bonus", "holder", "numbers", "problems", "cost", "source", "page", "granted",
];
const NAMES: [&str; 6] = ["name", "label", "against", "category", "way", "mode"];

/// What is different, in the order of the sheet.
pub fn differences(
    before: &ComputedCharacter,
    after: &ComputedCharacter,
) -> Result<Vec<Difference>, serde_json::Error> {
    let (before, after) = (serde_json::to_value(before)?, serde_json::to_value(after)?);
    let mut out = vec![];
    for (field, title) in PARTS {
        let (before, after) = (&before[field], &after[field]);
        let mut found = Found {
            part: title,
            out: &mut out,
        };
        found.compare("", before, after);
    }
    // SR6 has a sheet of its own beside them.
    let of = |sheet: &Value, field: &str| sheet["sr6"].get(field).cloned().unwrap_or_default();
    let fields = after["sr6"].as_object().into_iter().flatten();
    for (field, _) in fields {
        let part = joined("", &spaced(field));
        let mut found = Found {
            part: &part,
            out: &mut out,
        };
        found.compare("", &of(&before, field), &of(&after, field));
    }
    // Kept in hundredths.
    let parts = |d: &&mut Difference| d.what == "Essence" || d.what.starts_with("Power points");
    for d in out.iter_mut().filter(parts) {
        for value in [&mut d.before, &mut d.after] {
            if let Ok(hundredths) = value.parse::<f64>() {
                *value = (hundredths / 100.0).to_string();
            }
        }
    }
    let nothing = |v: &str| ["", "0", "no"].contains(&v);
    out.retain(|d| !(nothing(&d.before) && nothing(&d.after)));
    Ok(together(out))
}

/// One line for all skills, or tests, that change alike.
fn together(all: Vec<Difference>) -> Vec<Difference> {
    let mut out: Vec<Difference> = vec![];
    for d in all {
        let alike = |o: &&mut Difference| {
            let (a, b) = (o.what.split_once(": "), d.what.split_once(": "));
            let list = |x: Option<(&str, &str)>| x.map(|x| x.0.to_string());
            o.part == "Dice"
                && d.part == "Dice"
                && list(a) == list(b)
                && (&o.before, &o.after) == (&d.before, &d.after)
        };
        match (out.iter_mut().find(alike), d.what.split_once(": ")) {
            (Some(same), Some((_, name))) => {
                same.what.push_str(", ");
                same.what.push_str(name);
            }
            _ => out.push(d),
        }
    }
    out
}

struct Found<'a> {
    part: &'a str,
    out: &'a mut Vec<Difference>,
}

impl Found<'_> {
    fn add(&mut self, what: &str, before: String, after: String) {
        if before != after {
            self.out.push(Difference {
                part: self.part.to_string(),
                what: what.to_string(),
                before,
                after,
            });
        }
    }

    fn compare(&mut self, what: &str, before: &Value, after: &Value) {
        if before == after {
            return;
        }
        let empty = Map::new();
        match (before, after) {
            (Value::Object(_), Value::Object(_))
            | (Value::Null, Value::Object(_))
            | (Value::Object(_), Value::Null) => {
                let of = |v: &Value| v.as_object().unwrap_or(&empty).clone();
                let (old, new) = (of(before), of(after));
                let names = new
                    .keys()
                    .chain(old.keys().filter(|k| !new.contains_key(*k)));
                for field in names.filter(|f| !HIDDEN.contains(&f.as_str())) {
                    let get = |of: &Map<String, Value>| of.get(field).cloned().unwrap_or_default();
                    self.compare(&path(what, field), &get(&old), &get(&new));
                }
            }
            _ if named(before) || named(after) => {
                let none = vec![];
                let old = before.as_array().unwrap_or(&none);
                let new = after.as_array().unwrap_or(&none);
                let (old, new) = (keyed(old), keyed(new));
                for (key, now) in &new {
                    let what = joined(what, key);
                    match old.iter().find(|(k, _)| k == key) {
                        Some((_, was)) => self.compare(&what, was, now),
                        None => self.add(&what, String::new(), told(now, true)),
                    }
                }
                for (key, was) in &old {
                    if !new.iter().any(|(k, _)| k == key) {
                        self.add(&joined(what, key), told(was, true), String::new());
                    }
                }
            }
            _ => self.add(what, told(before, false), told(after, false)),
        }
    }
}

fn path(what: &str, field: &str) -> String {
    match MAIN.contains(&field) && !what.is_empty() {
        true => what.to_string(),
        false => joined(what, &spaced(field)),
    }
}

fn joined(what: &str, more: &str) -> String {
    let mut letters = more.chars();
    match what {
        "" => letters
            .next()
            .map_or(String::new(), |c| c.to_uppercase().chain(letters).collect()),
        what => format!("{what}: {more}"),
    }
}

/// A list of things with names.
fn named(list: &Value) -> bool {
    let all = list.as_array().filter(|l| !l.is_empty());
    all.is_some_and(|l| l.iter().all(|v| name(v).is_some()))
}

fn name(v: &Value) -> Option<&str> {
    if let Some([Value::String(_), Value::String(label)]) = v.as_array().map(Vec::as_slice) {
        return Some(label);
    }
    let all = NAMES.iter().filter_map(|n| v.get(n)?.as_str());
    all.into_iter().find(|n| !n.is_empty())
}

/// Two of a name are told apart by their place.
fn keyed(all: &[Value]) -> Vec<(String, &Value)> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    let mut out = vec![];
    for v in all {
        let name = name(v).unwrap_or_default();
        let n = count.entry(name).or_default();
        *n += 1;
        let key = match n {
            1 => name.to_string(),
            n => format!("{name} ({n})"),
        };
        out.push((key, v));
    }
    out
}

/// A value in a few words. `whole`: it is something new, and its name is said already.
fn told(v: &Value, whole: bool) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or(n.to_string(), |n| n.to_string()),
        // SR6 vehicles list a number and what it is.
        Value::Array(pair) if name(v).is_some() => told(&pair[0], false),
        Value::Array(all) => {
            let all: Vec<String> = match named(v) && all[0].is_array() {
                true => keyed(all)
                    .iter()
                    .map(|(name, v)| format!("{name} {}", told(v, false)))
                    .collect(),
                false => all.iter().map(|v| told(v, false)).collect(),
            };
            all.into_iter()
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        }
        Value::Object(fields) => {
            let known = whole.then(|| name(v)).flatten();
            let mut out = vec![];
            for (field, v) in fields {
                let nothing = matches!(v, Value::Null | Value::Bool(false))
                    || v == 0
                    || v == ""
                    || v.as_array().is_some_and(Vec::is_empty);
                if nothing
                    || HIDDEN.contains(&field.as_str())
                    || (known.is_some() && v.as_str() == known)
                {
                    continue;
                }
                let value = told(v, false);
                match value.is_empty() {
                    true => {}
                    false if MAIN.contains(&field.as_str()) || NAMES.contains(&field.as_str()) => {
                        out.insert(0, value)
                    }
                    false if v == true => out.push(spaced(field)),
                    false => out.push(format!("{} {value}", spaced(field))),
                }
            }
            match out.is_empty() && whole {
                true => "new".to_string(),
                false => out.join(", "),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bonus_guide::average;
    use crate::engine::pools::{Pool, SkillPool};
    use crate::model::edition::Edition;
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};

    #[test]
    fn it_says_what_changed_and_nothing_else() {
        let mut before = SR5Rules.apply_improvements(&average(Edition::SR5), &[]);
        let skill = |name: &str, pool| SkillPool {
            name: name.to_string(),
            pool,
            ..Default::default()
        };
        before.pools.skills = vec![skill("Juggling", Some(3)), skill("Knots", Some(3))];
        let mut after = before.clone();
        assert_eq!(differences(&before, &after).unwrap(), []);
        after.computed_attributes.body += 1;
        after.computed_attributes.essence = 550;
        after.initiative_dice += 1;
        after.nuyen -= 100;
        after.pools.skills[0].pool = Some(5);
        after.pools.skills[0].bonus = 2;
        after.pools.skills[1].pool = Some(5);
        after.pools.tests.push(Pool {
            name: "Balance".to_string(),
            value: 4,
            ..Default::default()
        });
        let all = differences(&before, &after).unwrap();
        let all: Vec<String> = all
            .iter()
            .map(|d| format!("{}|{}|{}|{}", d.part, d.what, d.before, d.after))
            .collect();
        assert_eq!(
            all,
            [
                "Attributes|Body|3|4",
                "Attributes|Essence|6|5.5",
                "Initiative dice||1|2",
                "Dice|Skills: Juggling, Knots|3|5",
                "Dice|Tests: Balance||4",
            ]
        );
    }
}
