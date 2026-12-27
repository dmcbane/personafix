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
    /// SR5: how much of `rating` was bought with karma, not points.
    #[serde(default)]
    pub karma: u8,
    /// SR5: how much of `rating` came free, below any points (a priority's magic skills).
    #[serde(default)]
    pub free: u8,
    /// SR5: how much of `rating` came free on top of the points (life modules).
    #[serde(default)]
    pub free_karma: u8,
}

impl Skill {
    /// What an exotic skill covers.
    pub fn subject(&self) -> &str {
        let first = self.specializations.first().filter(|_| self.exotic);
        first.map_or("", |s| s.name.as_str())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Specialization {
    pub name: String,
    /// +2 dice bonus in both editions.
    pub bonus: u8,
    /// SR5: bought with karma, not a skill point.
    #[serde(default)]
    pub karma: bool,
    #[serde(default)]
    pub free: bool,
}

/// Skills learned together. In SR5 a member can be raised further by listing it as a skill too,
/// with its whole rating.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillGroup {
    pub name: String,
    pub skills: Vec<String>,
    pub rating: u8,
    /// SR5: how much of `rating` was bought with karma, not points.
    #[serde(default)]
    pub karma: u8,
    /// SR5: how much of `rating` came free.
    #[serde(default)]
    pub free: u8,
    /// Categories of its skills. Empty in older characters.
    #[serde(default)]
    pub categories: Vec<String>,
}

/// A player-defined knowledge or language skill.
/// Not drawn from a fixed game-data list — the player names it freely.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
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
    /// SR5: how much of `rating` was bought with karma, not points.
    #[serde(default)]
    pub karma: u8,
    /// SR5: how much of `rating` came free.
    #[serde(default)]
    pub free: u8,
    /// SR5: a life module gave it, or some of its levels.
    #[serde(default)]
    pub granted: bool,
    /// SR6: id of the quality that it came with.
    #[serde(default)]
    pub brought_by: String,
}
