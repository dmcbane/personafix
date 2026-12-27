//! What the game data says an item, a program or an echo does in the Matrix.

use std::collections::BTreeMap;

use crate::model::said::{self, Said, k};
use crate::say;
use serde::Deserialize;
use serde_json::Value;

/// Attack, Sleaze, Data Processing and Firewall: field and name, in the order of the book.
pub const ATTRIBUTES: [(&str, &str); 4] = [
    ("attack", k("Attack")),
    ("sleaze", k("Sleaze")),
    ("dataProcessing", k("Data Processing")),
    ("firewall", k("Firewall")),
];
pub const ATTACK: usize = 0;
pub const SLEAZE: usize = 1;
pub const DATA_PROCESSING: usize = 2;
pub const FIREWALL: usize = 3;

/// No number in the books is near this.
const MOST: i32 = 100;

/// An entry's `matrix`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct MatrixEffect {
    /// Added to the persona's attributes, by field.
    pub attributes: BTreeMap<String, i32>,
    pub slots: i32,
    /// Added to the lower attribute of a cyberjack.
    pub cyberjack: i32,
    /// Added to the Firewall of a rigger command console it runs on (p. 198).
    pub console_firewall: i32,
    /// It is a rigger command console (p. 197).
    pub console: bool,
    /// It links a team, and whoever has it on has what it does, whatever persona they use
    /// (Firing Squad p. 89).
    pub network: bool,
    /// It runs on such a network only.
    pub app: bool,
    /// Half of the network's Device Rating is added to the Firewall of a cyberjack or a rigger
    /// command console (Firing Squad p. 91).
    pub shares_rating: bool,
    /// Points of noise it takes away.
    pub noise: i32,
    pub defense_rating: i32,
    /// Dice for Matrix actions, by name.
    pub dice: BTreeMap<String, i32>,
    /// Matrix actions that it gives a point of Edge for.
    pub edge: Vec<String>,
    /// "attack" or "sleaze": using it with the lower of the two takes dice (p. 178).
    pub link: String,
    /// What it makes possible, such as "hot sim".
    pub gives: Vec<String>,
    /// A hacking program: every action it helps with raises the Overwatch Score (p. 176).
    pub hacking: bool,
    /// Of an echo: added to the attribute it was learned for.
    pub chosen_attribute: i32,
    /// Dice against biofeedback.
    pub biofeedback: i32,
    /// Initiative dice in hot sim, each with a Minor action.
    pub hot_sim_dice: i32,
    /// Dice for whatever action it is used with.
    pub any_dice: i32,
    /// The actions it can be used with, besides those it has dice or Edge for.
    pub offered: Offered,
    /// Dice for those.
    pub offered_dice: i32,
    /// A kind of damage against which Device Rating or Body can be rolled with it.
    pub resists: String,
    /// Dice against damage for someone who rigs in hot sim (p. 198).
    pub rigger_dice: i32,
    /// Boxes more, which can't be resisted, from each attack that hits.
    pub more_damage: i32,
    /// In a few words, for whoever plays.
    pub summary: String,
    /// The numbers here aren't all of what the text says.
    pub partly: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Offered {
    #[default]
    None,
    /// With a test.
    Any,
    /// Against someone or something.
    Illegal,
    /// Those that do Matrix damage.
    Damage,
}

/// An entry's `autosoft`: a skill for drones (p. 201).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct AutosoftFacts {
    /// "pilot" or "sensor".
    pub attribute: String,
    /// What the drone can do with it.
    pub test: String,
    /// "drone" or "weapon": it is for only one, which the choice names after a colon.
    pub specific: String,
}

/// None: it is no autosoft, or the data doesn't say which.
pub fn autosoft(data: &Value, name: &str) -> Result<Option<AutosoftFacts>, Said> {
    let Some(data) = data.get("autosoft") else {
        return Ok(None);
    };
    let wrong = |e: Said| {
        say!(
            "{name}: what it does for a drone: {problem}",
            name = said::name("programs/programs", name),
            problem = e
        )
    };
    let facts =
        AutosoftFacts::deserialize(data).map_err(|e| wrong(Said::untranslated(e.to_string())))?;
    if !["pilot", "sensor"].contains(&facts.attribute.as_str()) {
        return Err(wrong(say!(
            "no attribute '{attribute}'",
            attribute = &facts.attribute
        )));
    }
    if !["", "drone", "weapon"].contains(&facts.specific.as_str()) {
        return Err(wrong(say!(
            "it can't be for one '{specific}'",
            specific = &facts.specific
        )));
    }
    Ok(Some(facts))
}

/// None: the data says nothing of the Matrix.
pub fn effect(data: &Value, name: &str) -> Result<Option<MatrixEffect>, Said> {
    let Some(data) = data.get("matrix") else {
        return Ok(None);
    };
    let wrong = |e: Said| {
        say!(
            "{name}: what it does in the Matrix: {problem}",
            name = said::name("programs/programs", name),
            problem = e
        )
    };
    let effect =
        MatrixEffect::deserialize(data).map_err(|e| wrong(Said::untranslated(e.to_string())))?;
    let known = |field: &String| ATTRIBUTES.iter().any(|a| a.0 == field);
    if let Some(odd) = effect.attributes.keys().find(|field| !known(field)) {
        return Err(wrong(say!("there is no attribute '{odd}'", odd)));
    }
    if !["", "attack", "sleaze"].contains(&effect.link.as_str()) {
        return Err(wrong(say!(
            "it can't be linked to '{link}'",
            link = &effect.link
        )));
    }
    let numbers = effect.attributes.values().chain(effect.dice.values());
    let numbers = numbers.chain([
        &effect.slots,
        &effect.cyberjack,
        &effect.console_firewall,
        &effect.noise,
        &effect.defense_rating,
        &effect.chosen_attribute,
        &effect.biofeedback,
        &effect.hot_sim_dice,
        &effect.any_dice,
        &effect.offered_dice,
        &effect.rigger_dice,
        &effect.more_damage,
    ]);
    let odd = { numbers }.find(|n| !(-MOST..=MOST).contains(*n)).copied();
    match odd {
        Some(odd) => Err(wrong(say!("{odd} is too much", odd))),
        None => Ok(Some(effect)),
    }
}
