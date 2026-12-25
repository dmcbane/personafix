use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// SR5 priority table categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum PriorityLevel {
    A,
    B,
    C,
    D,
    E,
}

impl PriorityLevel {
    pub const ALL: [PriorityLevel; 5] = [Self::A, Self::B, Self::C, Self::D, Self::E];

    /// What the level is worth with Sum-to-Ten.
    pub fn value(self) -> i32 {
        4 - self as i32
    }
}

/// SR5 priority category types. Each priority level is assigned to exactly one category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum PriorityCategory {
    Metatype,
    Attributes,
    MagicOrResonance,
    Skills,
    Resources,
}

/// A complete SR5 priority selection: one level per category.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PrioritySelection {
    pub metatype: PriorityLevel,
    pub attributes: PriorityLevel,
    pub magic_or_resonance: PriorityLevel,
    pub skills: PriorityLevel,
    pub resources: PriorityLevel,
}

impl PrioritySelection {
    pub fn levels(&self) -> [PriorityLevel; 5] {
        [
            self.metatype,
            self.attributes,
            self.magic_or_resonance,
            self.skills,
            self.resources,
        ]
    }
}
