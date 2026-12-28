//! SR6: the Companion's other ways to make a character.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    magic::MagicTradition,
    sr6::Sr6Talent,
    sr6_life::{Sr6Life, Sr6LifePath},
};

/// The numbers of a method that doesn't use the priority table. Saved with the character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Sr6Method {
    PointBuy(Sr6PointBuy),
    LifePath(Sr6LifePath),
}

/// Paid with character points. Companion p. 28-29.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6PointBuy {
    pub points: i32,
    pub talent_cost: i32,
    pub talents: Vec<Sr6Talent>,
    pub attributes: Sr6Pool,
    pub adjustment: Sr6Pool,
    pub skills: Sr6Pool,
    /// Counted in steps of `nuyen_step`.
    pub nuyen: Sr6Pool,
    pub free_nuyen: i64,
    pub nuyen_step: i64,
    /// For an adept's power point, and for a mystic adept's.
    pub power_cost: i32,
    pub mystic_power_cost: i32,
    /// For a spell, ritual or complex form, unless it is paid with karma.
    pub learned_cost: i32,
}

/// Points for one purpose: some are free, and more can be bought.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Pool {
    pub free: i32,
    /// How many can be bought.
    pub more: i32,
    /// For each that is bought.
    pub cost: i32,
}

impl Sr6Pool {
    pub fn free(points: i32) -> Self {
        Sr6Pool {
            free: points,
            ..Default::default()
        }
    }

    pub fn most(self) -> i32 {
        self.free + self.more
    }

    /// The price of what was used beyond the free ones.
    pub fn price(self, used: i32) -> i32 {
        (used - self.free).max(0).saturating_mul(self.cost)
    }
}

/// What was chosen with these methods and nothing else records.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Purchases {
    /// Character points turned into nuyen.
    #[serde(default)]
    pub nuyen: i32,
    /// How many spells, rituals or complex forms were paid with character points.
    #[serde(default)]
    pub learned: i32,
    /// The life that a character with a life path had.
    #[serde(default)]
    pub life: Option<Sr6Life>,
    // -- Optional rules, in play (Companion p. 146) --
    /// Grades of training to bear more augmentations.
    #[serde(default)]
    pub transhuman: u8,
    /// Magic or Resonance came in play.
    #[serde(default)]
    pub awakened: bool,
    /// Points that Essence had taken before that, which count no more.
    #[serde(default)]
    pub spared: u8,
    /// Lost all of it, for good.
    #[serde(default)]
    pub burned_out: bool,
}

/// The rating this talent starts with.
pub fn rating(talents: &[Sr6Talent], tradition: Option<MagicTradition>) -> Option<i32> {
    let found = talents.iter().find(|t| Some(t.tradition) == tradition)?;
    Some(found.rating.into())
}
