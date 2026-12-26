use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub connection: u8,
    pub loyalty: u8,
    pub archetype: String,
    pub notes: String,
    /// SR4: membership, area of influence, magical and Matrix resources, added up.
    #[serde(default)]
    pub group_rating: u8,
    /// SR4: an enemy gives points back instead of costing them.
    #[serde(default)]
    pub enemy: bool,
    #[serde(default)]
    pub free: bool,
    /// SR5: 1 point more.
    #[serde(default)]
    pub family: bool,
    /// SR5: 2 points more.
    #[serde(default)]
    pub blackmail: bool,
    /// SR5: a whole group, paid for like a positive quality.
    #[serde(default)]
    pub group: bool,
}
