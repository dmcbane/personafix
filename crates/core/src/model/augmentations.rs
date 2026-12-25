use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::improvements::Improvement;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum AugmentationGrade {
    Standard,
    Alpha,
    Beta,
    Delta,
    Used,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum AugmentationType {
    Cyberware,
    Bioware,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Augmentation {
    pub id: String,
    pub name: String,
    pub augmentation_type: AugmentationType,
    pub grade: AugmentationGrade,
    /// Base essence cost in centessence (hundredths). 100 = 1.00 Essence.
    pub essence_cost: i32,
    pub availability: String,
    pub cost: i64,
    pub source: String,
    pub page: String,
    pub improvements: Vec<Improvement>,
    /// Genetic work: it has no grade, and nothing changes its Essence cost.
    #[serde(default)]
    pub ungraded: bool,
    /// SR5: whether Prototype Transhuman's free Essence covers it. None: if there is any left.
    #[serde(default)]
    pub prototype: Option<bool>,
    /// What its grade does to its Essence cost, in percent, for grades `grade` doesn't list.
    #[serde(default)]
    pub grade_percent: Option<i32>,
}

/// Computed essence value. Stored as centessence to avoid floating point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Essence(pub i32);

impl Essence {
    pub const MAX: Essence = Essence(600);

    /// Points of Magic or Resonance lost: one for each point of Essence, or part of one.
    pub fn special_loss(self) -> u8 {
        let lost = (Self::MAX.0 - self.0).max(0);
        u8::try_from((lost + 99) / 100).unwrap_or(u8::MAX)
    }

    pub fn as_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }
}
