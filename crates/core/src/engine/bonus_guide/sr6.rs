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
use crate::model::{
    items::OwnedItem,
    magic::Spell,
    qualities::Quality,
    said::{Arg, IntoArg, Joint, Said, k, list, name, skill_name, word},
    sr6,
};
use crate::say;

pub const QUALITY: &str = "qualities/qualities";
const SPELL: &str = "spells/spells";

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
    part("unarmedDamage", "Damage without a weapon", Number),
    part(
        "chosenKindStrength",
        "Points of Strength for each more damage, with the kind of weapon picked for it",
        Number,
    ),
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
        ..part("damage", "Damage of the weapon", Number)
    },
    Part {
        on: Where::Weapon,
        ..part("addsRange", "Reaches one range further", Flag)
    },
    Part {
        on: Where::Weapon,
        ..part("dropsRange", "Reaches one range less", Flag)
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
pub(super) const DETAILS: [&str; 18] = [
    "when",
    "perRating",
    "group",
    "alone",
    "situation",
    "addsWhenWireless",
    "includedInRating",
    "halfAgain",
    "stacksByRule",
    "ranges",
    "needs",
    "leastRecoil",
    "gives",
    "setting",
    "on",
    "onPart",
    "damageType",
    "damageElement",
];

pub fn parts() -> &'static [Part] {
    PARTS
}

fn signed(value: &Value) -> Arg {
    match value.as_i64() {
        Some(v) if v >= 0 => say!("+{n}", n = v).into_arg(),
        Some(v) => v.into_arg(),
        None => value.to_string().into_arg(),
    }
}

/// One effect in words.
fn sentence(effect: &Map<String, Value>) -> Said {
    let mut said: Vec<Said> = vec![];
    for (field, value) in effect {
        let Some(part) = PARTS.iter().find(|p| p.field == field) else {
            continue;
        };
        let label = word(part.label);
        match value {
            Value::Object(all) => said.extend(all.iter().map(|(key, v)| {
                let attribute = ATTRIBUTES.iter().find(|a| a.0 == key);
                let what = match (attribute, part.takes) {
                    (Some(a), _) => word(a.2),
                    (None, BySkill) => skill_name(key),
                    (None, _) => word(key),
                };
                match part.takes {
                    ByFiringMode => {
                        say!(
                            "{label}, {mode}: {n}",
                            label,
                            mode = what,
                            n = v.to_string()
                        )
                    }
                    ByAttribute => say!("{what}: {n}", what, n = signed(v)),
                    _ => say!("{what}: {dice}", what, dice = dice(v)),
                }
            })),
            Value::Bool(_) => said.push(Said::of(label)),
            v => said.push(say!("{what}: {n}", what = label, n = signed(v))),
        }
    }
    if let Some(all) = effect.get("gives").and_then(Value::as_array) {
        let all = all.iter().filter_map(Value::as_str);
        said.extend(all.map(|what| say!("Gives: {what}", what = name("", what))));
    }
    let text = |field: &str| effect.get(field).and_then(Value::as_str).and_then(some);
    said.extend(text("damageType").map(|_| {
        let kind = effect["damageType"].as_str().unwrap_or_default();
        say!(
            "Its damage is {kind}",
            kind = word(if kind == "S" { "Stun" } else { "Physical" })
        )
    }));
    said.extend(text("damageElement").map(|what| say!("Its damage has an element: {what}", what)));
    let mut out = Said::of(list(said, Joint::Semicolon));
    if let Some(setting) = text("setting") {
        out = say!(
            "{effect}, only when set to {setting}",
            effect = out,
            setting
        );
    }
    if effect.get("perRating") == Some(&Value::Bool(true)) {
        out = say!("{effect}, for each point of rating", effect = out);
    }
    out = match effect.get("when").and_then(Value::as_str) {
        Some("wireless") => say!("{effect}, only when wireless", effect = out),
        Some("active") => say!("{effect}, only while it is on", effect = out),
        _ => out,
    };
    match effect.get("situation").and_then(Value::as_str) {
        Some(text) if !text.is_empty() => say!("{effect}, only then: {text}", effect = out, text),
        _ => out,
    }
}

fn some(text: &str) -> Option<Arg> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.into_arg())
}

fn dice(n: &Value) -> Said {
    say!("{n} dice", n = signed(n))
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
        name: data["name"].as_str().unwrap_or(k("It")).to_string(),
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
            let field = spaced(field).into_arg();
            match value {
                Value::Bool(_) => Said::of(field),
                value => say!(
                    "{label}: {what}",
                    label = field,
                    what = super::details(value)
                ),
            }
        }));
    }
    if let Ok(play) = play(&item) {
        for line in play.lines {
            let mut what = vec![];
            if line.dice != 0 {
                what.push(dice(&line.dice.into()).into_arg());
            }
            if line.edge != 0 {
                what.push(say!("{n} Edge", n = line.edge).into_arg());
            }
            what.extend(some(&line.text));
            let at = list(line.at.into_iter().map(word), Joint::Comma);
            out.does.push(match what.is_empty() {
                true => say!("In play, at {at}:", at),
                false => say!(
                    "In play, at {at}: {what}",
                    at,
                    what = list(what, Joint::Space)
                ),
            });
        }
        out.does.extend(play.states.into_iter().map(|s| {
            let mut what = vec![];
            if s.dice != 0 {
                what.push(say!("{dice}.", dice = dice(&s.dice.into())).into_arg());
            }
            what.extend(some(&s.text));
            let (name, none) = (s.label, what.is_empty());
            let what = list(what, Joint::Space);
            match none {
                true => say!("A state to switch on, {name}:", name),
                false => say!("A state to switch on, {name}: {what}", name, what),
            }
        }));
    }
    if kind == SPELL {
        let spell = Spell {
            name: item.name.clone(),
            data: Some(data.clone()),
            ..Default::default()
        };
        // What can't be read is among those that aren't applied.
        out.does
            .extend(sr6_magic::spells::meaning(&spell).unwrap_or_default());
        out.not.extend(sr6_magic::spells::untold(&[spell]));
    } else {
        out.not.extend(sr6_traits::left_out(&item));
    }
    out.not.extend(problems(data, kind));
    out
}

/// What of an entry the app couldn't read once somebody has it.
pub fn problems(data: &Value, kind: &str) -> Vec<Said> {
    let item = as_item(data, kind, 1);
    let mut out: Vec<Said> = vec![];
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
    let mut attributes = vec![];
    let bad = |v: &Value| !ATTRIBUTES.iter().any(|a| Some(a.0) == v.as_str());
    let effects = match &item.data["effects"] {
        Value::Array(all) => all.clone(),
        one => vec![one.clone()],
    };
    for effect in effects {
        let named = effect["attributes"].as_object().into_iter().flatten();
        let wrong = named.map(|(key, _)| json!(key)).filter(bad);
        attributes.extend(wrong.map(|key| {
            say!(
                "{name}: there is no attribute {key}",
                name = match data["name"].as_str() {
                    Some(own) => name(kind, own),
                    None => word(&item.name),
                },
                key = key.to_string()
            )
        }));
    }
    out.extend(attributes);
    out
}
