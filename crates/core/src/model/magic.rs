use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which awakened tradition a character follows (SR5 only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum MagicTradition {
    Magician,
    Adept,
    MysticAdept,
    Technomancer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SpellCategory {
    Combat,
    Detection,
    Health,
    Illusion,
    Manipulation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SpellType {
    Physical,
    Mana,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Spell {
    pub id: String,
    pub name: String,
    pub category: SpellCategory,
    pub spell_type: SpellType,
    pub range: String,
    pub damage: String,
    pub duration: String,
    pub drain: String,
    pub source: String,
    pub page: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AdeptPower {
    pub id: String,
    pub name: String,
    /// Power point cost in hundredths (25 = 0.25 PP).
    pub cost: i32,
    pub levels: bool,
    pub source: String,
    pub page: String,
    /// Levels taken; 0 means 1 (powers from before levels were recorded).
    #[serde(default)]
    pub rating: u8,
    /// Paid once, on top of the cost of each level.
    #[serde(default)]
    pub extra_cost: i32,
    /// The catalogue entry it came from, which has its effects. None: saved before this was kept.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<serde_json::Value>,
    /// What the player picked for it, such as an attribute.
    #[serde(default)]
    pub choice: String,
}

impl AdeptPower {
    pub fn total_cost(&self) -> i32 {
        self.extra_cost + self.cost * i32::from(self.rating.max(1))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ComplexForm {
    pub id: String,
    pub name: String,
    pub target: String,
    pub duration: String,
    pub fading: String,
    pub source: String,
    pub page: String,
    /// SR4 only; SR5 forms have no rating.
    #[serde(default)]
    pub rating: u8,
    /// SR4 program category, e.g. "Hacking" or "Skillsofts".
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InitiationGrade(pub u8);
