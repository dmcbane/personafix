use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::said::{Said, name};
use crate::say;

/// Kind of an item for something picked from what another offers, such as a mentor's bonus.
pub const CHOICE: &str = "mentors/choices";

/// Which awakened tradition a character follows (SR5 and SR6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum MagicTradition {
    Magician,
    Adept,
    MysticAdept,
    /// SR6, if the table wants it (Companion p. 148): more for the powers later, and Sorcery only.
    AlternateMystic,
    Technomancer,
    /// SR6: has only one of the three magical skills. SR5: only one of the three groups of them.
    AspectedSorcery,
    AspectedConjuring,
    AspectedEnchanting,
    /// SR5, with those below: one kind of spell and one of spirit.
    Apprentice,
    /// Only enchanting.
    Enchanter,
    /// Sees and fights on the astral plane, and does nothing else with magic.
    Explorer,
    /// Senses the astral plane.
    Aware,
}

impl MagicTradition {
    /// The aspected magician of this skill group.
    pub fn aspected(group: &str) -> Option<Self> {
        let all = [
            Self::AspectedSorcery,
            Self::AspectedConjuring,
            Self::AspectedEnchanting,
        ];
        all.into_iter().find(|t| t.aspect() == Some(group))
    }

    /// The one magical skill of an aspected magician, in SR5 the skill group.
    pub fn aspect(self) -> Option<&'static str> {
        match self {
            Self::AspectedSorcery => Some("Sorcery"),
            Self::AspectedConjuring => Some("Conjuring"),
            Self::AspectedEnchanting => Some("Enchanting"),
            Self::Magician
            | Self::Adept
            | Self::MysticAdept
            | Self::AlternateMystic
            | Self::Technomancer
            | Self::Apprentice
            | Self::Enchanter
            | Self::Explorer
            | Self::Aware => None,
        }
    }

    /// The talents that stand beside those of the core rulebook. The quality of the same name says
    /// what they can do, so whoever has the talent has that quality too.
    pub const LESSER: [Self; 4] = [
        Self::Apprentice,
        Self::Enchanter,
        Self::Explorer,
        Self::Aware,
    ];

    /// The quality that goes with one of [`Self::LESSER`].
    pub fn quality(self) -> Option<&'static str> {
        match self {
            Self::Apprentice => Some("Apprentice"),
            Self::Enchanter => Some("Enchanter"),
            Self::Explorer => Some("Explorer"),
            Self::Aware => Some("Aware"),
            _ => None,
        }
    }

    /// The one of [`Self::LESSER`] with this quality.
    pub fn of_quality(name: &str) -> Option<Self> {
        Self::LESSER.into_iter().find(|t| t.quality() == Some(name))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SpellCategory {
    #[default]
    Combat,
    Detection,
    Health,
    Illusion,
    Manipulation,
    /// SR5.
    Rituals,
    /// SR5.
    Enchantments,
    /// SR4.
    #[serde(rename = "Geomancy Ritual")]
    GeomancyRitual,
}

impl SpellCategory {
    pub const ALL: [Self; 8] = [
        Self::Combat,
        Self::Detection,
        Self::Health,
        Self::Illusion,
        Self::Manipulation,
        Self::Rituals,
        Self::Enchantments,
        Self::GeomancyRitual,
    ];

    /// As the game data has it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Combat => "Combat",
            Self::Detection => "Detection",
            Self::Health => "Health",
            Self::Illusion => "Illusion",
            Self::Manipulation => "Manipulation",
            Self::Rituals => "Rituals",
            Self::Enchantments => "Enchantments",
            Self::GeomancyRitual => "Geomancy Ritual",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SpellType {
    #[default]
    Physical,
    Mana,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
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
    /// Such as "Direct, Area".
    #[serde(default)]
    pub descriptors: String,
    /// Learned with a fetish or the like, for less drain.
    #[serde(default)]
    pub limited: bool,
    /// SR5: the extended version of a spell, for more drain.
    #[serde(default)]
    pub extended: bool,
    /// SR5: a preparation, made with Alchemy.
    #[serde(default)]
    pub alchemical: bool,
    /// SR5: cast by a barehanded adept.
    #[serde(default)]
    pub barehanded: bool,
    /// Came with something else, or with initiation. Costs nothing.
    #[serde(default)]
    pub free: bool,
    /// The catalogue entry. None: saved before this was kept.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<serde_json::Value>,
    /// What the player picked for it, such as an attribute.
    #[serde(default)]
    pub choice: String,
}

impl Spell {
    /// A spell from its catalogue entry.
    pub fn new(id: String, data: serde_json::Value) -> Result<Self, String> {
        let field = |name: &str| data[name].as_str().unwrap_or("").to_string();
        let (name, category) = (field("name"), field("category"));
        Ok(Self {
            id,
            category: SpellCategory::named(&category)
                .ok_or_else(|| format!("{name}: no such kind of spell as '{category}'"))?,
            spell_type: match data["type"].as_str() {
                Some("M") => SpellType::Mana,
                _ => SpellType::Physical,
            },
            range: field("range"),
            damage: field("damage"),
            duration: field("duration"),
            drain: field("dv"),
            source: field("source"),
            page: field("page"),
            descriptors: field("descriptor"),
            name,
            data: Some(data),
            ..Default::default()
        })
    }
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
    /// Came with something else, and no level of it was bought.
    #[serde(default)]
    pub granted: bool,
    /// Taken at the discount an adept's Way gives.
    #[serde(default)]
    pub way: bool,
    /// SR4: taken with a geas, at a discount.
    #[serde(default)]
    pub geas: bool,
}

impl AdeptPower {
    /// A power from its catalogue entry.
    pub fn new(id: String, data: serde_json::Value) -> Result<Self, String> {
        let field = |name: &str| data[name].as_str().unwrap_or("").to_string();
        let name = field("name");
        let hundredths = |field: String| match field.as_str() {
            "" => Ok(0),
            text => text
                .parse()
                .map(|v: f64| (v * 100.0).round() as i32)
                .map_err(|_| format!("{name}: it costs '{text}'")),
        };
        Ok(Self {
            id,
            cost: hundredths(field("points"))?,
            extra_cost: hundredths(field("extrapointcost"))?,
            // "yes"/"True", or the highest level.
            levels: !matches!(field("levels").as_str(), "" | "no" | "False"),
            source: field("source"),
            page: field("page"),
            rating: 1,
            name,
            data: Some(data),
            ..Default::default()
        })
    }

    pub fn bought(&self) -> i32 {
        match self.granted {
            true => 0,
            false => self.rating.max(1).into(),
        }
    }

    pub fn key(&self) -> String {
        power_key(&self.name, &self.choice)
    }

    /// The key, for a sentence that is translated.
    pub fn said(&self) -> Said {
        let own = name("powers/powers", &self.name);
        match self.choice.as_str() {
            "" => say!("{name}", name = own),
            choice => say!("{name} ({details})", name = own, details = name("", choice)),
        }
    }

    /// Text of a field of the catalogue entry; "" if it has none.
    pub fn field(&self, name: &str) -> &str {
        let field = self.data.as_ref().and_then(|d| d.get(name));
        field.and_then(serde_json::Value::as_str).unwrap_or("")
    }
}

/// Names one power among those that differ by what was picked: "Improved Ability (Pistols)".
pub fn power_key(name: &str, choice: &str) -> String {
    match choice {
        "" => name.to_string(),
        choice => format!("{name} ({choice})"),
    }
}

/// One step of initiation or submersion.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct GradeStep {
    /// Taken as a member of a group.
    pub group: bool,
    pub ordeal: bool,
    /// SR5: taught by someone, for nuyen.
    pub schooling: bool,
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
    /// The game data it was taken from.
    #[serde(default)]
    #[ts(type = "Record<string, unknown> | null")]
    pub data: Option<serde_json::Value>,
    /// What it was learned for, such as a Matrix attribute.
    #[serde(default)]
    pub choice: String,
    /// Came with submersion, and cost nothing.
    #[serde(default)]
    pub free: bool,
    /// SR4: options built into it.
    #[serde(default)]
    pub options: Vec<FormOption>,
}

/// An option of a complex form.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FormOption {
    pub name: String,
    /// 0: it has none.
    pub rating: u8,
    /// The highest rating it can have.
    pub most: u8,
    pub source: String,
    pub page: String,
}

impl ComplexForm {
    /// Made from its catalogue entry: a program in SR4, which starts at rating 1.
    pub fn new(id: String, data: serde_json::Value) -> Result<Self, String> {
        let text = |field: &str| data[field].as_str().unwrap_or_default().to_string();
        let name = text("name");
        if name.is_empty() {
            return Err("a complex form without a name".to_string());
        }
        Ok(ComplexForm {
            id,
            name,
            target: text("target"),
            duration: text("duration"),
            fading: text("fv"),
            source: text("source"),
            page: text("page"),
            rating: u8::from(data.get("fv").is_none()),
            category: text("category"),
            data: Some(data),
            ..Default::default()
        })
    }

    /// The same for SR6, whose forms have no rating. Its fade value is read from the data.
    pub fn sr6(id: String, data: serde_json::Value) -> Result<Self, String> {
        let form = Self::new(id, data)?;
        Ok(ComplexForm {
            rating: 0,
            category: String::new(),
            ..form
        })
    }

    pub fn field(&self, name: &str) -> &str {
        let value = self.data.as_ref().and_then(|d| d.get(name));
        value.and_then(|v| v.as_str()).unwrap_or("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InitiationGrade(pub u8);
