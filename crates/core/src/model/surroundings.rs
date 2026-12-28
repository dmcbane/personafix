//! What changes the dice of everybody in a place: light, weather, noise, background count. It is
//! no part of any character: once it is taken away, everything is as before.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Surroundings {
    /// The id of a [`SightRow`] in SR4; in SR5 a step of light or glare, such as "dim". "": none.
    pub light: String,
    /// SR5: rain, fog or smoke, and wind, from 0 to 3.
    pub air: u32,
    /// Thermographic vision doesn't help against this smoke.
    pub thermal: bool,
    pub wind: u32,
    /// Added to the noise that somebody has already.
    pub noise: u32,
    /// Below 0: a mana ebb.
    pub background: i32,
    pub others: Vec<OtherModifier>,
    pub barriers: Vec<Barrier>,
    /// By the id of a character, or of an opponent in the fight.
    pub people: BTreeMap<String, Senses>,
}

/// Whatever else the game master wants.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct OtherModifier {
    pub what: String,
    pub dice: i32,
    /// "": every test. Otherwise a kind, such as "ranged"; "attack" is shots and close combat.
    pub tests: String,
    /// Ids as in [`Surroundings::people`]. Empty: everybody.
    pub who: Vec<String>,
    /// None: until somebody takes it away.
    pub until: Option<Until>,
    /// What isn't dice, such as "ar 2": the Attack Rating.
    pub note: String,
}

/// The last moment of a fight in which something counts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Until {
    pub round: u32,
    /// 0: the whole turn.
    pub pass: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Barrier {
    pub id: String,
    pub name: String,
    pub structure: u32,
    /// None in SR6.
    pub armor: u32,
    pub damage: u32,
    pub transparent: bool,
}

/// How one of them perceives the place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Senses {
    /// Such as "lowlight". None: what their belongings say.
    pub aids: Option<Vec<String>>,
    /// What doesn't affect them: "sight", "noise", "background", "others".
    pub spared: Vec<String>,
}

/// One row of the table on sight, from the user's own book.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SightRow {
    pub id: String,
    pub name: String,
    pub source: String,
    pub page: String,
    /// SR4: with ordinary, low-light, thermographic and ultrasound vision. SR5: for each step.
    pub dice: Vec<i32>,
}
