//! What a team can do together. The rules are in `src/tactics.ts` of the app.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Run & Gun p. 98-102 (SR5), Firing Squad p. 86-89 (SR6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Maneuver {
    pub name: String,
    /// 0: the hits say how much it does.
    pub hits: u32,
    pub team: Vec<Shift>,
    pub enemy: Vec<Shift>,
    pub note: String,
    pub source: String,
    pub page: String,
}

/// Something becomes so many higher or lower, or so many for each `per` hits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Shift {
    /// One of [`SHIFTS`].
    pub on: String,
    pub by: i32,
    /// 0: however many hits there are.
    pub per: u32,
}

/// Dice for every test or some, the Attack and Defense Rating, damage, and the Initiative.
pub const SHIFTS: [&str; 8] = [
    "all",
    "attack",
    "defense",
    "sight",
    "ar",
    "dr",
    "dv",
    "initiative",
];
