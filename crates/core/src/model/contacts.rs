use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub connection: u8,
    pub loyalty: u8,
    pub archetype: String,
    pub notes: String,
    /// SR4: membership, area of influence, magical and Matrix resources, added up.
    #[serde(default)]
    pub group_rating: u8,
    /// SR4: an enemy gives points back instead of costing them.
    #[serde(default)]
    pub enemy: bool,
    #[serde(default)]
    pub free: bool,
    /// SR5: 1 point more.
    #[serde(default)]
    pub family: bool,
    /// SR5: 2 points more.
    #[serde(default)]
    pub blackmail: bool,
    /// SR5: a whole group, paid for like a positive quality.
    #[serde(default)]
    pub group: bool,
    /// An animal or the like, which costs nothing.
    #[serde(default)]
    pub pet: bool,
    #[serde(default)]
    pub metatype: String,
    #[serde(default)]
    pub gender: String,
    #[serde(default)]
    pub age: String,
    /// How the two know each other, such as "Customer". SR6: its types, separated by commas.
    #[serde(default)]
    pub relation: String,
    #[serde(default)]
    pub payment: String,
    #[serde(default)]
    pub hobby: String,
    #[serde(default)]
    pub personal_life: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub group_name: String,
    /// Where the contact's own character file is.
    #[serde(default)]
    pub file: String,
    /// What Chummer marks it with, only kept for its files.
    #[serde(default)]
    pub colour: String,
    /// What a group can call on. SR4 adds it up in `group_rating`, SR6 in `connection`.
    #[serde(default)]
    pub reach: GroupReach,
    /// Id of the quality that brought the contact. It can't be given up alone.
    #[serde(default)]
    pub brought_by: String,
    /// SR6: how much of `connection` a quality added.
    #[serde(default)]
    pub raised: u8,
    /// Loyalty that a quality set for good. 0: it can change.
    #[serde(default)]
    pub fixed_loyalty: u8,
    /// SR6: favors owed. Negative: by the character.
    #[serde(default)]
    pub favors: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct GroupReach {
    pub members: u8,
    pub area: u8,
    /// SR6 only.
    pub resources: u8,
    pub magic: u8,
    pub matrix: u8,
}

impl GroupReach {
    pub fn total(&self) -> u8 {
        [
            self.members,
            self.area,
            self.resources,
            self.magic,
            self.matrix,
        ]
        .into_iter()
        .fold(0, u8::saturating_add)
    }
}
