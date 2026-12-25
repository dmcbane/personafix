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
    /// Boxes of Matrix damage, by the device's id.
    pub matrix: BTreeMap<String, u32>,
    /// Boxes of damage, by the vehicle's id.
    pub vehicles: BTreeMap<String, u32>,
    /// SR6: spells that are kept up now.
    pub sustained: Vec<Sustained>,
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
    /// Id of the focus that does it. "": the caster.
    pub focus: String,
}
