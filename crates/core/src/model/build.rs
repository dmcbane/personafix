use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::allies::Ally;
use crate::engine::feeding::Fed;
use crate::engine::habits::Habit;
use crate::engine::quickening::Quickened;

use super::{
    edition::Edition,
    house_rules::HouseRules,
    life_modules::LifeModule,
    magic::GradeStep,
    priority::PriorityLevel,
    rule_table::Rule,
    sr4_priorities::Sr4Priorities,
    sr5_talents::Sr5Talent,
    sr6::Sr6Priorities,
    sr6_methods::{Sr6Method, Sr6Purchases},
};

/// How a new character is paid for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum BuildMethod {
    BuildPoints,
    /// One level of the priority array per category.
    Priority,
    /// Any levels whose values (A = 4 … E = 0) add up to a target.
    SumToTen,
    Karma,
    LifeModules,
    /// SR6, with character points.
    PointBuy,
}

/// The creation rules a character was made under. Stored with the character, so it stays valid
/// without the game data they came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BuildSettings {
    pub name: String,
    pub method: BuildMethod,
    /// Build points in SR4; karma in SR5 and SR6.
    pub points: i32,
    /// What the levels must add up to with [`BuildMethod::SumToTen`].
    pub sum_to_ten: i32,
    /// The levels to hand out with [`BuildMethod::Priority`].
    pub priority_array: Vec<PriorityLevel>,
    /// Most points of positive, and of negative, qualities. SR6: most karma they can add up to.
    pub quality_limit: i32,
    /// Free contact points per point of Charisma.
    pub contact_multiplier: i32,
    /// Nuyen from each resources priority.
    pub resources: BTreeMap<PriorityLevel, i64>,
    /// SR5: most karma that can be turned into nuyen.
    #[serde(default = "default_max_nuyen_karma")]
    pub max_nuyen_karma: i32,
    /// Highest availability of what a new character can own.
    #[serde(default = "default_max_availability")]
    pub max_availability: i32,
    /// Limbs a cyberlimb's attributes are averaged over.
    #[serde(default = "default_limb_count")]
    pub limb_count: u32,
    /// SR4: what the priorities give.
    #[serde(default)]
    pub sr4: Option<Sr4Priorities>,
    /// SR5: talents of other books than the core rulebook.
    #[serde(default)]
    pub sr5_talents: Vec<Sr5Talent>,
    /// SR6: what the priorities give.
    #[serde(default)]
    pub sr6: Option<Sr6Priorities>,
    /// SR6: how else it was made. None: with priorities.
    #[serde(default)]
    pub sr6_method: Option<Sr6Method>,
    #[serde(default)]
    pub house: HouseRules,
    /// What this way of making a character changes by itself. The table's own rules go first.
    #[serde(default)]
    pub rules: BTreeMap<Rule, i32>,
    /// SR6: what playing at another level changes. None: a usual shadowrunner.
    #[serde(default)]
    pub sr6_level: Option<Sr6Level>,
}

/// Rules of a level of play that no other field holds. Core p. 63, Companion p. 14-15.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Level {
    /// The highest letter there is. None: A.
    pub highest: Option<PriorityLevel>,
    /// The letter that someone without magic can have too, as there is no E.
    pub mundane_at: Option<PriorityLevel>,
    /// A letter gives what this many rows below it say.
    pub rows_lower: u8,
    /// Nothing illegal can be bought, except from these categories.
    pub legal_only: bool,
    pub illegal_allowed: Vec<String>,
}

impl Sr6Level {
    /// The row of the table that a letter stands for.
    pub fn row(&self, letter: PriorityLevel) -> PriorityLevel {
        let all = PriorityLevel::ALL;
        let at = all.iter().position(|l| *l == letter).unwrap_or(0);
        all[(at + usize::from(self.rows_lower)).min(all.len() - 1)]
    }
}

fn default_max_availability() -> i32 {
    12
}

fn default_limb_count() -> u32 {
    6
}

fn default_max_nuyen_karma() -> i32 {
    10
}

impl BuildSettings {
    /// Karma point-buy as Runner's Companion has it.
    pub fn sr4_karma() -> Self {
        BuildSettings {
            name: "Karma".to_string(),
            method: BuildMethod::Karma,
            points: 750,
            quality_limit: 70,
            ..BuildSettings::standard(Edition::SR4)
        }
    }

    /// The rulebook's standard method, for characters that don't record one.
    pub fn standard(edition: Edition) -> Self {
        use PriorityLevel::{A, B, C, D, E};
        let priority = BuildSettings {
            name: "Standard".to_string(),
            method: BuildMethod::Priority,
            points: 25,
            sum_to_ten: 10,
            priority_array: vec![A, B, C, D, E],
            quality_limit: 25,
            contact_multiplier: 3,
            resources: [
                (A, 450_000),
                (B, 275_000),
                (C, 140_000),
                (D, 50_000),
                (E, 6_000),
            ]
            .into(),
            max_nuyen_karma: default_max_nuyen_karma(),
            max_availability: default_max_availability(),
            limb_count: default_limb_count(),
            sr4: None,
            sr5_talents: vec![],
            sr6: None,
            sr6_method: None,
            house: HouseRules::default(),
            rules: BTreeMap::new(),
            sr6_level: None,
        };
        match edition {
            Edition::SR4 => BuildSettings {
                method: BuildMethod::BuildPoints,
                points: 400,
                quality_limit: 35,
                priority_array: vec![],
                contact_multiplier: 0,
                resources: BTreeMap::new(),
                ..priority
            },
            Edition::SR5 => priority,
            // Core p. 66-67. What the priorities give comes from the game data.
            Edition::SR6 => BuildSettings {
                points: 50,
                quality_limit: 20,
                contact_multiplier: 6,
                resources: BTreeMap::new(),
                max_nuyen_karma: i32::MAX,
                max_availability: 6,
                ..priority
            },
        }
    }
}

/// Choices made with creation points that no owned item records.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Purchases {
    /// Points turned into nuyen. None: as many as the gear costs.
    #[serde(default)]
    pub nuyen_points: Option<i32>,
    /// SR5: levels bought with karma, by attribute ("body", "magic", …).
    #[serde(default)]
    pub attribute_karma: BTreeMap<String, u8>,
    /// SR6: levels bought with adjustment points, by attribute.
    #[serde(default)]
    pub attribute_adjusted: BTreeMap<String, u8>,
    /// SR5: how many skills each skill group has. Filled in from the game data.
    #[serde(default)]
    pub group_sizes: BTreeMap<String, u8>,
    /// SR5: levels that came free, by attribute.
    #[serde(default)]
    pub attribute_free: BTreeMap<String, u8>,
    /// SR5: Magic or Resonance before any points. None: what the priority or a karma build gives.
    #[serde(default)]
    pub special_start: Option<u8>,
    /// SR5: spells that cost no karma. None: what the priority gives.
    #[serde(default)]
    pub free_spells: Option<i32>,
    /// SR5: complex forms that cost no karma. None: what the priority gives.
    #[serde(default)]
    pub free_forms: Option<i32>,
    /// A mystic adept's power points: bought with karma in SR5, the share of Magic kept from
    /// spells in SR4. None: as many as the powers cost.
    #[serde(default)]
    pub power_points: Option<u8>,
    /// Grades of initiation reached before play, first to last.
    #[serde(default)]
    pub initiations: Vec<GradeStep>,
    /// The same for submersion.
    #[serde(default)]
    pub submersions: Vec<GradeStep>,
    /// Belongs to a magical group, or to a technomancer's network. Its name is with the details.
    #[serde(default)]
    pub group_member: bool,
    /// SR5: the stages of life the character was built from.
    #[serde(default)]
    pub life_modules: Vec<LifeModule>,
    /// SR6: what the Companion's methods need.
    #[serde(default)]
    pub sr6: Sr6Purchases,
    /// SR5: Essence that one of the Infected drained and lost in play.
    #[serde(default)]
    pub fed: Fed,
    /// SR4 and SR5: what it got used to, or could.
    #[serde(default)]
    pub habits: Vec<Habit>,
    /// SR4 and SR5: spells that sustain themselves.
    #[serde(default)]
    pub quickened: Vec<Quickened>,
    /// SR4 and SR5: ally spirits.
    #[serde(default)]
    pub allies: Vec<Ally>,
    /// SR5: anything else karma was spent on, such as bonding a focus.
    #[serde(default)]
    pub other: Vec<OtherPurchase>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OtherPurchase {
    /// What sort of thing it is, e.g. "Focus".
    pub kind: String,
    pub name: String,
    /// Negative: karma gained.
    pub karma: i32,
}

/// One line of a new character's accounts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Budget {
    /// Stable identifier, e.g. "attributes".
    pub key: String,
    pub label: String,
    pub spent: i64,
    /// None: part of another line, shown for information.
    pub available: Option<i64>,
    /// Going over is allowed (the excess is paid some other way).
    pub soft: bool,
}

impl Budget {
    pub fn new(key: &str, label: &str, spent: impl Into<i64>, available: impl Into<i64>) -> Self {
        Budget {
            key: key.to_string(),
            label: label.to_string(),
            spent: spent.into(),
            available: Some(available.into()),
            soft: false,
        }
    }

    pub fn part(key: &str, label: &str, spent: impl Into<i64>) -> Self {
        Budget {
            available: None,
            ..Budget::new(key, label, spent, 0)
        }
    }

    pub fn soft(self) -> Self {
        Budget { soft: true, ..self }
    }

    pub fn is_over(&self) -> bool {
        self.available.is_some_and(|a| self.spent > a)
    }
}
