use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{critter::Critter, edition::Edition, priority::PriorityLevel};

/// The core physical and mental attributes shared across SR4 and SR5.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Attributes {
    pub body: u8,
    pub agility: u8,
    pub reaction: u8,
    pub strength: u8,
    pub willpower: u8,
    pub logic: u8,
    pub intuition: u8,
    pub charisma: u8,
    /// Edge attribute (both editions, but mechanics differ).
    pub edge: u8,
    /// Essence is tracked as centessence (integer hundredths) to avoid floating point.
    /// 600 = 6.00 Essence.
    pub essence: i32,
    /// Magic rating. None if mundane.
    pub magic: Option<u8>,
    /// Resonance rating. None if not a technomancer.
    pub resonance: Option<u8>,
    /// SR5: only A.I.s have it.
    #[serde(default)]
    pub depth: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Metatype {
    Human,
    Elf,
    Dwarf,
    Ork,
    Troll,
    /// Any other metatype in the game data, by its exact name.
    #[serde(untagged)]
    Other(String),
}

impl Metatype {
    /// The metatypes whose limits are built in, so they work without game data.
    pub const CORE: [Metatype; 5] = [
        Metatype::Human,
        Metatype::Elf,
        Metatype::Dwarf,
        Metatype::Ork,
        Metatype::Troll,
    ];

    pub fn name(&self) -> &str {
        match self {
            Metatype::Human => "Human",
            Metatype::Elf => "Elf",
            Metatype::Dwarf => "Dwarf",
            Metatype::Ork => "Ork",
            Metatype::Troll => "Troll",
            Metatype::Other(name) => name,
        }
    }
}

impl From<&str> for Metatype {
    fn from(name: &str) -> Self {
        Metatype::CORE
            .into_iter()
            .find(|m| m.name() == name)
            .unwrap_or_else(|| Metatype::Other(name.to_string()))
    }
}

impl std::fmt::Display for Metatype {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// Racial attribute limits for a metatype in a given edition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RacialLimits {
    pub metatype: Metatype,
    pub edition: Edition,
    pub body: (u8, u8),
    pub agility: (u8, u8),
    pub reaction: (u8, u8),
    pub strength: (u8, u8),
    pub willpower: (u8, u8),
    pub logic: (u8, u8),
    pub intuition: (u8, u8),
    pub charisma: (u8, u8),
    pub edge: (u8, u8),
    #[serde(default)]
    pub metavariant: Option<String>,
    /// "Metahuman", "Shapeshifter" and so on.
    #[serde(default)]
    pub category: String,
    /// BP in SR4; karma in SR5, where only point-buy characters pay it.
    #[serde(default)]
    pub cost: i32,
    /// SR5: what choosing it at each metatype priority gives. Levels not listed aren't allowed.
    /// Empty if unknown.
    #[serde(default)]
    pub priority: Vec<PriorityGrant>,
    /// What the metatype gives besides attributes, as in the game data's `bonus`.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub bonus: Option<Value>,
    /// It is a critter, not one of the metatypes for players.
    #[serde(default)]
    pub critter: Option<Critter>,
    /// SR5: only A.I.s have Depth.
    #[serde(default)]
    pub depth: Option<(u8, u8)>,
    /// SR5 shapeshifters: the animal, where all the rest is about the metahuman.
    #[serde(default)]
    pub animal: Option<Animal>,
    /// SR4: the most Initiative there can be, whatever raises it (SR4A p. 81). None: not known.
    #[serde(default)]
    pub most_initiative: Option<u8>,
}

/// The other form of a shapeshifter. Its attributes are in the order of
/// `engine::two_forms::NAMES`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Animal {
    pub limits: [(u8, u8); 8],
    /// Its attributes once it was in play. None: as far above their least as the metahuman's.
    #[serde(default)]
    pub attributes: Option<[u8; 8]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PriorityGrant {
    pub level: PriorityLevel,
    /// Special attribute points, for Edge, Magic and Resonance.
    pub special_points: i32,
    /// Extra karma some metavariants cost.
    pub karma: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metatypes_are_saved_as_plain_names() {
        for (name, metatype) in [
            ("Ork", Metatype::Ork),
            ("Naga", Metatype::Other("Naga".to_string())),
        ] {
            let json = format!("\"{name}\"");
            assert_eq!(serde_json::to_string(&metatype).unwrap(), json);
            assert_eq!(serde_json::from_str::<Metatype>(&json).unwrap(), metatype);
            assert_eq!(Metatype::from(name), metatype);
            assert_eq!(metatype.to_string(), name);
        }
    }
}
