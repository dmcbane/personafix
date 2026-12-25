use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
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
}
