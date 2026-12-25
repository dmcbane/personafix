use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub linked_attribute: String,
    pub group: Option<String>,
    pub rating: u8,
    pub specializations: Vec<Specialization>,
    /// As in the game data, e.g. "Technical Active".
    #[serde(default)]
    pub category: String,
    /// Covers one unusual weapon or vehicle, named by the specialization, which is free.
    #[serde(default)]
    pub exotic: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Specialization {
    pub name: String,
    /// +2 dice bonus in both editions.
    pub bonus: u8,
}

/// SR4 has explicit skill groups; SR5 collapsed them.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillGroup {
    pub name: String,
    pub skills: Vec<String>,
    pub rating: u8,
}

/// A player-defined knowledge or language skill.
/// Not drawn from a fixed game-data list — the player names it freely.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct KnowledgeSkill {
    pub name: String,
    /// "Academic", "Interest", "Language", "Professional", "Street", "Technical"
    pub category: String,
    pub rating: u8,
    #[serde(default)]
    pub specializations: Vec<Specialization>,
    /// Spoken from childhood: no rating and no cost.
    #[serde(default)]
    pub native: bool,
}
