//! What play did to a character that wears off: damage, and Edge that was spent.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Condition {
    /// Boxes filled on each monitor.
    pub physical: u32,
    pub stun: u32,
    pub edge_spent: u32,
    /// SR6: Edge above the attribute.
    pub edge_gained: u32,
    /// SR6: Edge gained in this combat round.
    pub edge_round: u32,
    /// SR6, by an optional rule: Edge that anyone in the team can use until the round ends.
    pub edge_bank: u32,
    /// Boxes of Matrix damage, by the device's id.
    pub matrix: BTreeMap<String, u32>,
    /// Boxes of damage, by the vehicle's id.
    pub vehicles: BTreeMap<String, u32>,
    pub sr6_matrix: Sr6MatrixState,
    pub sr5_matrix: Sr5MatrixState,
    /// Spells that are kept up now, and complex forms before SR6.
    pub sustained: Vec<Sustained>,
    /// SR5: alchemical preparations that weren't set off yet.
    pub preparations: Vec<Preparation>,
    /// SR6: states such as being ill, by id, with their step.
    pub states: BTreeMap<String, u32>,
    /// SR6: boxes of damage, by the spirit's id.
    pub spirits: BTreeMap<String, u32>,
    /// SR5 shapeshifters: it is in its animal form.
    pub animal: bool,
}

/// How an SR5 character is in the Matrix now, and how its drones are set up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr5MatrixState {
    pub noise: u32,
    pub overwatch: u32,
    pub marks: Vec<Marks>,
    /// The console that a drone is slaved to: their ids. "": none. Not said: the first one.
    pub slaved: BTreeMap<String, String>,
    /// The Sharing rating of consoles, by id. Not said: all of the Device Rating.
    pub sharing: BTreeMap<String, u32>,
}

/// Marks between the character and something in the Matrix.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Marks {
    pub name: String,
    /// The character's on it.
    pub own: u32,
    /// Its marks on the character.
    pub theirs: u32,
}

/// How an SR6 character is in the Matrix now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6MatrixState {
    /// Whose value Attack, Sleaze, Data Processing and Firewall have, counted from 0. Empty: their
    /// own.
    pub order: Vec<u8>,
    /// Points of a living persona on the same four.
    pub bonus: Vec<u8>,
    /// The way of being connected, by name. "": in the physical world.
    pub mode: String,
    pub noise: u32,
    pub overwatch: u32,
    pub sustained: Vec<Sr6Sustained>,
    /// Overwatch Scores of sprites, by id.
    pub sprites: BTreeMap<String, u32>,
    /// The rigger command console that a drone or vehicle is slaved to: their ids.
    pub slaved: BTreeMap<String, String>,
}

/// A complex form that lasts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Sustained {
    /// Its id.
    pub form: String,
    pub hits: u32,
    /// A sprite keeps it up, so it costs the character nothing.
    pub by_sprite: bool,
}

/// A spell waiting in an object (SR5 p. 304-306).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Preparation {
    pub id: String,
    pub name: String,
    pub category: String,
    pub force: u32,
    /// When it was made.
    pub potency: u32,
    /// "Command", "Contact" or "Time".
    pub trigger: String,
    /// How long ago that was.
    pub hours: u32,
}

/// A spell that is kept up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sustained {
    pub name: String,
    pub category: String,
    /// With its adjustments.
    pub drain: i32,
    /// Id of the focus that does it. "": the caster. "other": something else, such as a spirit.
    pub focus: String,
    /// Force or level, before SR6.
    pub force: i32,
    /// Id of the spell or complex form. "": not kept, from an older version.
    pub of: String,
    /// Net hits, if they are known.
    pub hits: i32,
}
