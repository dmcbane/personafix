//! The same for SR6, whose entries say what they do in fields: `effects`, or `bonuses` for a
//! quality, and `play` for what is up to the situation.

use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{Meaning, words::spaced};
use crate::engine::{
    sr6::ATTRIBUTES,
    sr6_arts, sr6_gear, sr6_magic, sr6_matrix,
    sr6_traits::{self, data::play},
};
use crate::model::{items::OwnedItem, qualities::Quality, sr6};

pub const QUALITY: &str = "qualities/qualities";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Takes {
    Number,
    /// A number for each of these that is named.
    ByAttribute,
    BySkill,
    ByTest,
    ByFiringMode,
    Flag,
}

/// Something an effect can change.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Part {
    pub field: &'static str,
    pub label: &'static str,
    pub takes: Takes,
    pub on: Where,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Where {
    /// Whatever a character uses.
    Character,
    /// Only what goes on a weapon.
    Weapon,
    Both,
}

const fn part(field: &'static str, label: &'static str, takes: Takes) -> Part {
    Part {
        field,
        label,
        takes,
        on: Where::Character,
    }
}

use Takes::*;

pub const PARTS: &[Part] = &[
    part("attributes", "An attribute", ByAttribute),
    part("skills", "Dice for a skill", BySkill),
    part("tests", "Dice for a test", ByTest),
    part("initiative", "Initiative", Number),
    part("initiativeDice", "Initiative dice", Number),
    part("minorActions", "Minor Actions", Number),
    part("defenseRating", "Defense Rating", Number),
    part(
        "astralDefenseRating",
        "Defense Rating on the astral plane",
        Number,
    ),
    part("physicalBoxes", "Boxes of Physical damage", Number),
    part("stunBoxes", "Boxes of Stun damage", Number),
    part("overflow", "Boxes beyond the Physical ones", Number),
    part(
        "woundOffset",
        "First boxes on each monitor that take no dice",
        Number,
    ),
    part(
        "woundBoxes",
        "First boxes of both monitors together that take no dice",
        Number,
    ),
    part("woundLess", "Fewer dice lost to damage", Number),
    part("doubleWounds", "Damage takes twice as many dice", Flag),
    part("ignoresWounds", "Damage takes no dice", Flag),
    part("meleeDamage", "Damage in close combat", Number),
    part(
        "unarmedAttackRating",
        "Attack rating without a weapon",
        Number,
    ),
    part(
        "wieldedAttackRating",
        "Attack rating with any weapon",
        Number,
    ),
    part("chosenSkill", "Rank of the skill picked for it", Number),
    part("chosenAttribute", "The attribute picked for it", Number),
    part("chosenWeapon", "Dice with the weapon picked for it", Number),
    part(
        "chosenWeaponDamage",
        "Damage of the weapon picked for it",
        Number,
    ),
    part(
        "chosenWeaponRating",
        "Attack rating of the weapon picked for it",
        Number,
    ),
    part("armorPercent", "Percent more to pay for armor", Number),
    part(
        "lifestylePercent",
        "Percent more to pay for lifestyles",
        Number,
    ),
    Part {
        on: Where::Both,
        ..part(
            "attackRating",
            "Attack rating of weapons that take ammunition",
            Number,
        )
    },
    Part {
        on: Where::Both,
        ..part("dice", "Dice with weapons that take ammunition", Number)
    },
    Part {
        on: Where::Weapon,
        ..part(
            "recoil",
            "Less attack rating lost to a firing mode",
            ByFiringMode,
        )
    },
];

/// How an effect works, and what only the raw view takes.
#[cfg(test)]
pub(super) const DETAILS: [&str; 12] = [
    "when",
    "perRating",
    "group",
    "alone",
    "situation",
    "addsWhenWireless",
    "includedInRating",
    "halfAgain",
    "ranges",
    "needs",
    "leastRecoil",
    "gives",
];

pub fn list() -> &'static [Part] {
    PARTS
}

fn signed(value: &Value) -> String {
    match value.as_i64() {
        Some(v) if v >= 0 => format!("+{v}"),
        _ => value.to_string(),
    }
}

fn name(key: &str) -> &str {
    let found = ATTRIBUTES.iter().find(|a| a.0 == key);
    found.map_or(key, |a| a.2)
}

/// One effect in words.
fn sentence(effect: &Map<String, Value>) -> String {
    let mut said = vec![];
    for (field, value) in effect {
        let Some(part) = PARTS.iter().find(|p| p.field == field) else {
            continue;
        };
        match value {
            Value::Object(all) => {
                let word = if part.takes == ByAttribute {
                    ""
                } else {
                    " dice"
                };
                let word = if part.takes == ByFiringMode { "" } else { word };
                said.extend(all.iter().map(|(key, v)| {
                    let key = name(key);
                    match part.takes {
                        ByFiringMode => format!("{}, {key}: {v}", part.label),
                        _ => format!("{key}: {}{word}", signed(v)),
                    }
                }));
            }
            Value::Bool(_) => said.push(part.label.to_string()),
            v => said.push(format!("{}: {}", part.label, signed(v))),
        }
    }
    if let Some(all) = effect.get("gives").and_then(Value::as_array) {
        said.extend(
            all.iter()
                .filter_map(Value::as_str)
                .map(|g| format!("Gives: {g}")),
        );
    }
    let mut out = said.join("; ");
    let is = |field: &str| effect.get(field) == Some(&Value::Bool(true));
    if is("perRating") {
        out.push_str(", for each point of rating");
    }
    match effect.get("when").and_then(Value::as_str) {
        Some("wireless") => out.push_str(", only when wireless"),
        Some("active") => out.push_str(", only while it is on"),
        _ => {}
    }
    if let Some(situation) = effect.get("situation").and_then(Value::as_str)
        && !situation.is_empty()
    {
        out.push_str(&format!(", only then: {situation}"));
    }
    out
}

fn as_item(data: &Value, kind: &str, rating: i32) -> OwnedItem {
    let mut data = data.clone();
    if kind == QUALITY {
        let bonuses = data.get("bonuses").cloned();
        if let Some(fields) = data.as_object_mut() {
            fields.remove("effects");
            fields.extend(bonuses.map(|b| ("effects".to_string(), b)));
        }
    }
    OwnedItem {
        kind: kind.to_string(),
        name: data["name"].as_str().unwrap_or("It").to_string(),
        rating,
        data,
        ..Default::default()
    }
}

/// What an entry does.
pub fn meaning(data: &Value, kind: &str, rating: i32) -> Meaning {
    let item = as_item(data, kind, rating.max(1));
    let mut out = Meaning::default();
    let effects = match &item.data["effects"] {
        Value::Array(all) => all.iter().collect(),
        Value::Null => vec![],
        one => vec![one],
    };
    let said = effects
        .iter()
        .filter_map(|e| Some(sentence(e.as_object()?)));
    out.does.extend(said.filter(|s| !s.is_empty()));
    if kind == QUALITY {
        let own = data["effects"].as_object().into_iter().flatten();
        out.does.extend(own.map(|(field, value)| {
            let field = spaced(field);
            match value {
                Value::Bool(_) => field,
                value => format!("{field}: {}", super::details(value)),
            }
        }));
    }
    if let Ok(play) = play(&item) {
        for line in play.lines {
            let dice = match line.dice {
                0 => String::new(),
                dice => format!(" {dice:+} dice"),
            };
            let edge = match line.edge {
                0 => String::new(),
                edge => format!(" {edge} Edge"),
            };
            let at = line.at.join(", ");
            let text = line.text;
            out.does
                .push(format!("In play, at {at}:{dice}{edge} {text}"));
        }
        let states = play.states.into_iter();
        out.does.extend(states.map(|s| {
            let dice = match s.dice {
                0 => String::new(),
                dice => format!(" {dice:+} dice."),
            };
            format!("A state to switch on, {}:{dice} {}", s.label, s.text)
        }));
    }
    out.does.iter_mut().for_each(|s| *s = s.trim().to_string());
    out.not.extend(problems(data, kind));
    if let Some(note) = sr6_traits::note(&item) {
        let start = format!("{}: ", item.name);
        out.not
            .push(note.trim_start_matches(start.as_str()).to_string());
    }
    out
}

/// What of an entry the app couldn't read once somebody has it.
pub fn problems(data: &Value, kind: &str) -> Vec<String> {
    let item = as_item(data, kind, 1);
    let mut out = vec![];
    out.extend(sr6_gear::data::effects(&item).err());
    out.extend(sr6_gear::data::rules(&item).err());
    out.extend(play(&item).err());
    out.extend(sr6_magic::data::rules(Some(data), &item.name).err());
    out.extend(sr6_matrix::data::effect(data, &item.name).err());
    if kind == QUALITY {
        let quality = Quality {
            name: item.name.clone(),
            data: Some(data.clone()),
            ..Default::default()
        };
        out.extend(sr6_arts::data::rules(&quality).err());
        out.extend(sr6::effects(&quality).err());
    }
    let bad = |v: &Value| !ATTRIBUTES.iter().any(|a| Some(a.0) == v.as_str());
    let effects = match &item.data["effects"] {
        Value::Array(all) => all.clone(),
        one => vec![one.clone()],
    };
    for effect in effects {
        let named = effect["attributes"].as_object().into_iter().flatten();
        let wrong = named.map(|(key, _)| json!(key)).filter(bad);
        out.extend(wrong.map(|key| format!("{}: there is no attribute {key}", item.name)));
    }
    out
}
