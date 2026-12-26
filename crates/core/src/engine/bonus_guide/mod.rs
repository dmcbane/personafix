//! Which bonuses the engine applies, the fields each has, and what a bonus does in words. For
//! whoever looks at game data or writes some.

use serde::Serialize;
use serde_json::{Value, json};

pub mod needs;
pub mod sr6;
mod table;
pub mod words;

pub use table::{Field, Holds, On};

use self::table::{In, Row, TABLE};
use super::{
    drugs::is_drug,
    effects::{Compiled, Context, Support, compile, support},
    vehicles,
};
use crate::model::{
    attributes::Metatype, character::CharacterBase, edition::Edition, items::OwnedItem,
};

/// A bonus to choose from.
#[derive(Debug, Clone, Serialize)]
pub struct Bonus {
    pub tag: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    /// What the player picks when taking the thing. Empty: nothing.
    pub asks: &'static str,
    pub on: On,
    pub fields: &'static [Field],
}

impl In {
    fn includes(self, edition: Edition) -> bool {
        match edition {
            Edition::SR4 => self != In::Sr5,
            Edition::SR5 => self != In::Sr4,
            Edition::SR6 => false,
        }
    }
}

fn rows(edition: Edition) -> impl Iterator<Item = &'static Row> {
    TABLE.iter().filter(move |r| r.within.includes(edition))
}

/// Somebody without anything, to try things on.
pub fn average(edition: Edition) -> CharacterBase {
    let json = json!({
        "id": "", "campaign_id": "", "name": "An ordinary person", "edition": edition,
        "metatype": Metatype::Human,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 2, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
    });
    serde_json::from_value(json).expect("these are the fields of a character")
}

/// Tags that the engine applies and that are left to the raw view.
pub fn raw_only(edition: Edition) -> impl Iterator<Item = &'static str> {
    let all = table::RAW_ONLY.iter();
    all.filter(move |(within, _)| within.includes(edition))
        .map(|(_, tag)| *tag)
}

/// Those of SR4 or SR5; SR6 has [`sr6::list`].
pub fn list(edition: Edition) -> Vec<Bonus> {
    let bonus = |r: &Row| Bonus {
        tag: r.tag,
        group: r.group,
        label: r.label,
        asks: r.asks,
        on: r.on,
        fields: r.fields,
    };
    rows(edition).map(bonus).collect()
}

/// What an entry does, and what of it the app doesn't apply.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Meaning {
    pub does: Vec<String>,
    pub not: Vec<String>,
}

/// Stands for what the player will pick.
const PICKED: &str = "what is picked";
/// Attributes that are picked have to look like the code of one.
const PICKED_CODE: &str = "???";

fn compile_one(tag: &str, node: &Value, edition: Edition, rating: f64, choice: &str) -> Compiled {
    let mut vars = vec![("Rating", rating)];
    let attributes = [
        "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES", "ESS",
    ];
    vars.extend(attributes.map(|a| (a, 3.0)));
    let context = Context {
        edition,
        vars: vars.as_slice(),
        choice: Some(choice).filter(|c| !c.is_empty()),
    };
    compile(&json!({ tag: node }), &context)
}

/// What bonuses of an entry count for. The category tells drugs that are sold as gear.
pub fn place(kind: &str, category: &str) -> On {
    let item = OwnedItem {
        kind: kind.to_string(),
        data: json!({ "category": category }),
        ..Default::default()
    };
    match kind.split('/').next().unwrap_or_default() {
        _ if is_drug(&item) => On::Drug,
        "vehicles" => On::Vehicle,
        "weapons" | "lifestyles" => On::Nothing,
        "lifemodules" => On::Module,
        "qualities" => On::Quality,
        _ => On::Character,
    }
}

/// What a `<bonus>` block does to someone who has the thing at this rating.
pub fn meaning(bonus: &Value, edition: Edition, rating: i32, on: On) -> Meaning {
    let mut out = Meaning::default();
    let Value::Object(tags) = bonus else {
        return out;
    };
    for (tag, payload) in tags {
        if tag.starts_with(['@', '$']) {
            continue;
        }
        let nodes = match payload {
            Value::Array(all) => all.iter().collect(),
            one => vec![one],
        };
        for node in nodes {
            one(tag, node, edition, rating.max(1).into(), on, &mut out);
        }
    }
    out
}

fn one(tag: &str, node: &Value, edition: Edition, rating: f64, on: On, out: &mut Meaning) {
    let row = rows(edition).find(|r| r.tag == tag);
    let label = row.map_or_else(|| tag.to_string(), |r| r.label.to_string());
    match on {
        On::Vehicle if vehicles::applies(tag, edition) => {
            out.does.push(format!("{label}: {}", details(node)));
            return;
        }
        On::Module => {
            // Read by the list of life modules, all of it.
            let label = row.map_or_else(|| module(tag), |_| label);
            out.does.push(match details(node) {
                text if text.is_empty() => label,
                text => format!("{label}: {text}"),
            });
            return;
        }
        On::Drug if tag == "quality" => {
            out.does.push(format!("{label}: {}", details(node)));
            return;
        }
        On::Vehicle | On::Nothing if tag != "selecttext" => {
            out.not
                .push(format!("{label}: not from a thing of this kind"));
            return;
        }
        _ => {}
    }
    if support(tag, edition) == Support::Unsupported {
        out.not.push(format!("{label}: the app doesn't know this"));
        return;
    }
    let mut compiled = compile_one(tag, node, edition, rating, "");
    if !compiled.choices_needed.is_empty() {
        let picks = node.get("selectattribute").map_or(1, |all| match all {
            Value::Array(all) => all.len(),
            _ => 1,
        });
        let sample = match tag {
            "selectattribute" => PICKED_CODE.to_string(),
            "selectattributes" => format!("{PICKED_CODE} ({picks})"),
            _ => PICKED.to_string(),
        };
        let with = compile_one(tag, node, edition, rating, &sample);
        match with.problems.is_empty() {
            true => compiled = with,
            // It wants something it knows, such as a limit.
            false => compiled.problems.clear(),
        }
    }
    out.not.append(&mut compiled.problems);
    let said = compiled.effects.iter().map(|e| {
        let text = words::sentence(e, edition);
        text.replace(PICKED_CODE, "The attribute picked")
    });
    let mut said: Vec<String> = said.collect();
    if said.is_empty() && out.not.is_empty() {
        said.push(match details(node) {
            text if text.is_empty() => label,
            text => format!("{label}: {text}"),
        });
    }
    match support(tag, edition) {
        Support::Recorded if tag != "selecttext" => {
            let noted = said.into_iter().map(|s| format!("{s} (only noted)"));
            out.not.extend(noted);
        }
        _ => out.does.append(&mut said),
    }
}

/// Bonuses that only life modules have.
fn module(tag: &str) -> String {
    match tag {
        "attributelevel" => "An attribute",
        "skilllevel" | "pushtext" => "A skill",
        "knowledgeskilllevel" => "A knowledge skill",
        "freenegativequalities" => "Karma of negative qualities that isn't counted",
        "freepositivequalities" => "Karma of positive qualities that isn't counted",
        other => other,
    }
    .to_string()
}

/// The values inside, one after the other.
pub fn details(node: &Value) -> String {
    match node {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => {
            let all: Vec<String> = all.iter().map(details).collect();
            all.join(", ")
        }
        Value::Object(fields) => {
            // "Allergy (Dust, Mild)"
            if let Some(Value::String(text)) = fields.get("$text") {
                let more = fields.iter().filter(|(name, _)| *name != "$text");
                let more: Vec<String> = more.map(|(_, v)| details(v)).collect();
                return match more.is_empty() {
                    true => text.clone(),
                    false => format!("{text} ({})", more.join(", ")),
                };
            }
            let only = fields.len() == 1;
            let all = fields.iter().map(|(name, value)| {
                let inner = details(value);
                let label = words::spaced(name.trim_start_matches('@'));
                match value {
                    Value::Bool(false) => format!("not {label}"),
                    Value::Bool(true) => label,
                    _ if inner.is_empty() => label,
                    _ if only || name == "name" => inner,
                    _ => format!("{label} {inner}"),
                }
            });
            all.collect::<Vec<_>>().join(", ")
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
