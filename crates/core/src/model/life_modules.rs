use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::qualities::Quality;

/// A stage of the character's life (SR5 Run Faster), with what it gives. The choices it left to the
/// player are already made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LifeModule {
    /// This one, as a module can be taken more than once.
    pub id: String,
    pub module_id: String,
    pub name: String,
    /// The variant chosen, such as a home town. Empty: there are none.
    pub version: String,
    pub stage: String,
    pub karma: i32,
    pub source: String,
    pub page: String,
    pub grants: Vec<ModuleGrant>,
    /// What it should give that isn't applied, worded for display.
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ModuleGrant {
    /// By name: "body", "resonance", …
    Attribute {
        attribute: String,
        levels: u8,
    },
    Skill {
        name: String,
        linked_attribute: String,
        category: String,
        levels: u8,
        /// Empty: none.
        specialization: String,
    },
    SkillGroup {
        name: String,
        skills: Vec<String>,
        levels: u8,
    },
    Knowledge {
        name: String,
        category: String,
        levels: u8,
        /// A mother tongue.
        native: bool,
        specialization: String,
    },
    /// Levels for the player to spread over knowledge skills.
    KnowledgePoints {
        points: i32,
    },
    Quality {
        quality: Box<Quality>,
        /// How many times over.
        times: u8,
    },
    /// The SINner quality of this level. The highest of all modules counts.
    Sinner {
        level: u8,
        quality: Box<Quality>,
    },
    Contact {
        name: String,
        connection: u8,
        loyalty: u8,
    },
    Nuyen {
        amount: i64,
    },
}
