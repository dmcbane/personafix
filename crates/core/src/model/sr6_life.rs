//! SR6: a character's life in modules. Companion p. 30-48.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{qualities::QualityType, sr6::Sr6Talent};

/// Stands for every type of contact in a module.
pub const ANY_TYPE: &str = "Any";

/// The numbers of the method, from the game data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6LifePath {
    pub talents: Vec<Sr6Talent>,
    /// Where an attribute starts, and where one that the metatype can have above 6 does.
    pub attribute_start: i32,
    pub high_attribute_start: i32,
    /// More Edge for those without a talent.
    pub mundane_edge: i32,
    pub childhood_skills: Vec<String>,
    pub childhood_picks: u8,
    pub childhood_rank: i32,
    /// The rank of the strongest skill, and its rank if it was learned as a child.
    pub strongest_rank: i32,
    pub strongest_childhood_rank: i32,
    /// What the best attribute gains.
    pub best_attribute: i32,
    pub nuyen: i64,
    pub contact_types: Vec<String>,
    /// For the first contact.
    pub contact_points: i32,
    /// How many modules an adult life has.
    pub modules: u8,
}

/// Something to raise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum LifePick {
    /// By its field in `Attributes`.
    Attribute(String),
    Skill(String),
    Nuyen(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum LifeAny {
    Skill,
    /// Physical or mental.
    Attribute,
    Physical,
    Mental,
    /// Edge, Magic or Resonance.
    Special,
    /// The one that a tradition adds to Willpower.
    Drain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(untagged)]
pub enum LifeOption {
    Pick(LifePick),
    Any(LifeAny),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LifeChoice {
    /// How many different ones.
    pub choose: u8,
    pub bonus: i32,
    pub options: Vec<LifeOption>,
    /// Nothing else that the module raises.
    #[serde(default)]
    pub other: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum LifeNeed {
    Awakened,
    Emerged,
    /// Mystic adepts too.
    Adept,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct LifePathModule {
    pub id: String,
    pub name: String,
    pub source: String,
    pub page: String,
    /// Something that happened. Its contact points only improve contacts, of any type.
    pub event: bool,
    pub requires: Option<LifeNeed>,
    /// Modules of which one should come before it.
    pub preceded_by: Vec<String>,
    pub choices: Vec<LifeChoice>,
    pub nuyen: i64,
    pub contact_points: i32,
    pub contact_types: Vec<String>,
    /// How many knowledge skills or languages.
    pub knowledge: u8,
    /// How many of them have to be languages.
    pub languages: u8,
    /// They can be left out.
    pub knowledge_optional: bool,
    pub knowledge_suggestions: Vec<String>,
    /// Only for the story.
    pub alignments: Vec<String>,
    /// Of what type the quality is that comes with it. Empty: none does.
    pub quality_types: Vec<QualityType>,
    pub quality_needed: bool,
    pub martial_arts: bool,
    /// The quality path that can start with it.
    pub quality_path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct LifeKnowledge {
    pub name: String,
    pub language: bool,
}

/// Contact points for one contact.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ContactShare {
    /// The contact's id.
    pub contact: String,
    pub connection: u8,
    pub loyalty: u8,
    /// The type that a new contact has, or that another gains.
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct LifeContact {
    pub id: String,
    pub name: String,
    /// Bought with karma.
    pub connection_karma: u8,
    pub loyalty_karma: u8,
}

/// A module as it was in the game data, and what was chosen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct LifeStep {
    pub module: LifePathModule,
    /// For each of the module's choices.
    pub picks: Vec<Vec<LifePick>>,
    pub knowledge: Vec<LifeKnowledge>,
    pub contacts: Vec<ContactShare>,
    pub alignment: String,
    /// By name, with what was chosen for it.
    pub qualities: Vec<String>,
    /// Martial arts to buy. The app doesn't apply them.
    pub martial_arts: String,
    /// The goal of the quality path. The app doesn't start it.
    pub quality_path: String,
}

/// One point goes from one to another.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct LifeMove {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Life {
    pub nationality: String,
    pub native_language: String,
    pub childhood_skills: Vec<String>,
    /// Where they grew up.
    pub home: String,
    pub strongest_skill: String,
    pub best_attribute: String,
    /// Takes what the best attribute has no room for.
    pub second_attribute: String,
    /// The qualities of birth, childhood and coming of age, as in `LifeStep`.
    pub early_qualities: [Vec<String>; 3],
    pub contacts: Vec<LifeContact>,
    pub first_contact: Vec<ContactShare>,
    pub steps: Vec<LifeStep>,
    /// For those whose qualities don't let anything start at its highest.
    pub attribute_moved: Option<LifeMove>,
    pub skill_moved: Option<LifeMove>,
}
