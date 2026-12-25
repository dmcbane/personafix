use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::improvements::Improvement;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum QualityType {
    #[default]
    Positive,
    Negative,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quality {
    pub id: String,
    pub name: String,
    pub quality_type: QualityType,
    /// BP cost (SR4) or karma cost (SR5).
    pub cost: i32,
    pub source: String,
    pub page: String,
    pub improvements: Vec<Improvement>,
    /// Quality IDs that are incompatible with this one.
    pub incompatible_with: Vec<String>,
    /// Came with something else, such as the metatype. Costs nothing.
    #[serde(default)]
    pub free: bool,
    /// Paid for, but not counted against the limit on qualities.
    #[serde(default)]
    pub outside_limit: bool,
    /// SR5: a mutation. Those of a changeling are balanced against each other, not paid for.
    #[serde(default)]
    pub metagenic: bool,
    /// SR5: free spells can pay for it, 5 karma each.
    #[serde(default)]
    pub spell_points: bool,
    /// The catalogue entry it came from, which has its effects. None: saved before this was kept.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<serde_json::Value>,
    /// What the player picked for it, such as an attribute.
    #[serde(default)]
    pub choice: String,
}
