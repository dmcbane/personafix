//! What a magic priority gives the SR5 talents that aren't in the core rulebook. The numbers come
//! from the game data and are kept with the character.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{magic::MagicTradition, priority::PriorityLevel};

/// One talent at one level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr5Talent {
    pub level: PriorityLevel,
    pub tradition: MagicTradition,
    pub magic: u8,
    /// Code of the book it is from.
    pub source: String,
    /// One of these skill groups is free up to the rating.
    #[serde(default)]
    pub groups: Vec<String>,
    /// So many of these skills are free up to the rating.
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub rating: u8,
}
