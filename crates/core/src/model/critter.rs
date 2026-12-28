//! Characters made from an entry of the critters instead of a metatype.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What such a character has besides limits of attributes. The rules of creation don't count
/// for one, except those limits.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Critter {
    /// Several critters can have the same name.
    pub catalog_id: String,
    /// Force, level, or the number rolled for entries with dice. 0: the entry has neither.
    pub force: u8,
    /// What a critter with Force can raise all its skills to. 0: the usual.
    pub most_skill: u8,
    pub magic: Option<(u8, u8)>,
    pub resonance: Option<(u8, u8)>,
    /// Matrix initiative of a sprite, which isn't worked out from attributes.
    pub initiative: Option<u8>,
    /// How many of its optional powers it has, such as "floor({MAG} div 3)". SR4 has power points
    /// for that.
    pub optional_powers: String,
    /// "Possession" or "Inhabitation" for a spirit that does this instead of materializing.
    pub possession: String,
    pub blood_spirit: bool,
    /// Name of the lifeless thing a spirit is in.
    pub vessel: String,
    /// The character of the same campaign it belongs to.
    pub owner: Option<Owner>,
    pub sr6: Option<Sr6Critter>,
    /// SR4: a mutant's skill points before it changed. None: it isn't one, or has paid for it.
    pub mutates_from: Option<u16>,
    /// SR4: the Intuition its mutation cost it.
    pub intuition_lost: u8,
}

/// What SR6 prints for a critter instead of having it worked out from attributes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Critter {
    pub initiative_dice: u8,
    pub major_actions: u8,
    /// "Body", "Willpower" or, for a sprite, "Matrix": the only condition monitor comes from
    /// that. "": it has both.
    pub monitor: String,
    /// A sprite's Attack, Sleaze, Data Processing and Firewall. Empty for all others.
    pub matrix: Vec<i32>,
    /// The optional powers it was made with.
    pub powers: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Owner {
    pub character_id: String,
    /// The bound spirit or registered sprite among the owner's things that it is. "": none, as
    /// for a pet.
    pub item_id: String,
}
