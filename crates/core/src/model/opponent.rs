//! Someone the game master has others fight, with the numbers that a book prints in a stat block.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Opponent {
    pub id: String,
    pub name: String,
    /// Those who belong together, such as a gang. A lieutenant leads the others of it.
    pub category: String,
    /// "": made by the game master.
    pub source: String,
    pub page: String,
    /// The Professional Rating, which is also the Edge of the group.
    pub rating: u32,
    pub lieutenant: bool,
    pub attributes: Vec<Rated>,
    pub essence: String,
    pub initiative: i32,
    /// Initiative Dice, or passes in SR4.
    pub dice: u32,
    /// There is only one monitor.
    pub boxes: u32,
    /// Armor, or the Defense Rating in SR6. SR4 prints none.
    pub armor: Option<u32>,
    pub limits: String,
    pub movement: String,
    pub skills: Vec<OpponentSkill>,
    /// Everything else, as it is printed: gear, weapons, spells.
    pub lines: Vec<Line>,
}

/// An attribute with what augmentations make of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Rated {
    /// Such as "BOD".
    pub code: String,
    pub natural: u32,
    pub value: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct OpponentSkill {
    pub name: String,
    pub group: bool,
    /// With what augmentations add.
    pub rating: u32,
    /// Without that. 0: nothing is added.
    pub natural: u32,
    /// Such as "Street +2".
    pub note: String,
    /// The code of its attribute. "": not known, as for a group with several.
    pub attribute: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Line {
    pub label: String,
    pub texts: Vec<String>,
}
