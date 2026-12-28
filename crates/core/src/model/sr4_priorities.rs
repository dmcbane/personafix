//! What the priorities give an SR4 character (Runner's Companion p. 38-40). The numbers come from
//! the reader's own book, by way of the game data, and are kept with the character.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{magic::MagicTradition, priority::PriorityLevel};

type ByLetter<T> = BTreeMap<PriorityLevel, T>;

/// The nuyen of each letter are with the build settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sr4Priorities {
    /// Special attribute points by metatype. Who is missing can't be had with that letter.
    pub heritage: ByLetter<BTreeMap<String, i32>>,
    /// The same for every sapient critter.
    #[serde(default)]
    pub sapient: ByLetter<i32>,
    pub talents: ByLetter<Vec<Sr4Talent>>,
    pub attributes: ByLetter<i32>,
    pub skills: ByLetter<Sr4SkillPoints>,
    /// How many contacts there are.
    pub contacts: ByLetter<i32>,
    /// What Connection and Loyalty of each may add up to, on average.
    pub contact_points: i32,
    /// The letter of those who only have a knack for magic.
    #[serde(default)]
    pub knack: Option<PriorityLevel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sr4Talent {
    pub tradition: MagicTradition,
    /// Magic or Resonance.
    pub rating: u8,
    #[serde(default)]
    pub spells: i32,
    /// Points for complex forms.
    #[serde(default)]
    pub forms: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sr4SkillPoints {
    pub points: i32,
    /// The most skill groups that can be learned with them.
    pub groups: i32,
}
