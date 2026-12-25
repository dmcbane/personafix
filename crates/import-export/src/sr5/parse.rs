use personafix_core::engine::expr;
use serde::Deserialize;

use crate::error::{ImportError, ImportResult};

/// Root element of a Chummer5a .chum5 character file.
#[derive(Debug, Default, Deserialize)]
#[serde(rename = "character", default)]
pub struct Chum5Character {
    /// The whole file. Items are read from here, since they nest and have many kinds of fields.
    #[serde(skip)]
    pub raw: serde_json::Value,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub metatype: String,
    #[serde(default)]
    pub metavariant: String,
    #[serde(default)]
    pub metatypecategory: String,
    /// The metatype's karma cost.
    #[serde(default)]
    pub metatypebp: String,
    #[serde(default)]
    pub buildmethod: String,
    #[serde(default)]
    pub sumtoten: String,
    #[serde(default)]
    pub buildkarma: String,
    /// Name of the priority table in files that don't have `prioritytable`.
    #[serde(default)]
    pub gameplayoption: String,
    #[serde(default)]
    pub prioritytable: String,
    #[serde(default)]
    pub contactmultiplier: String,
    #[serde(rename = "prioritymetatype", default)]
    pub priority_metatype: String,
    #[serde(rename = "priorityattributes", default)]
    pub priority_attributes: String,
    #[serde(rename = "priorityspecial", default)]
    pub priority_special: String,
    /// Chummer5a reuses this element name: the priority value ("B,3") and, later, the
    /// skills granted by the chosen magic talent. Read it via [`Self::priority_skills`].
    #[serde(rename = "priorityskills", default)]
    pub priority_skills_elements: Vec<Chum5PrioritySkills>,
    #[serde(rename = "priorityresources", default)]
    pub priority_resources: String,
    #[serde(default)]
    pub magenabled: String,
    #[serde(default)]
    pub resenabled: String,
    #[serde(default)]
    pub adept: String,
    #[serde(default)]
    pub magician: String,
    #[serde(default)]
    pub technomancer: String,
    #[serde(default)]
    pub nuyen: String,
    #[serde(default)]
    pub karma: String,
    #[serde(default)]
    pub totalkarma: String,
    #[serde(default)]
    pub attributes: Chum5Attributes,
    #[serde(default)]
    pub newskills: Chum5NewSkills,
    #[serde(default)]
    pub qualities: Chum5QualityList,
    #[serde(default)]
    pub cyberwares: Chum5CyberwareList,
    #[serde(default)]
    pub spells: Chum5SpellList,
    #[serde(default)]
    pub powers: Chum5PowerList,
    #[serde(default)]
    pub complexforms: Chum5ComplexFormList,
    #[serde(default)]
    pub contacts: Chum5ContactList,
    #[serde(default)]
    pub weapons: Chum5WeaponList,
    #[serde(default)]
    pub armors: Chum5ArmorList,
    #[serde(default)]
    pub gears: Chum5GearList,
    #[serde(default)]
    pub vehicles: Chum5VehicleList,
    #[serde(default)]
    pub improvements: Chum5ImprovementList,
    #[serde(default)]
    pub martialarts: Chum5MartialArtList,
    #[serde(default)]
    pub spirits: Chum5SpiritList,
    #[serde(default)]
    pub nuyenbp: String,
    #[serde(default)]
    pub spelllimit: String,
    #[serde(default)]
    pub cfplimit: String,
    #[serde(default)]
    pub magsplitadept: String,
}

impl Chum5Character {
    /// The skills priority value (e.g. "B" or "B,3"); empty when none was saved.
    pub fn priority_skills(&self) -> &str {
        self.priority_skills_elements
            .iter()
            .map(|e| e.value.trim())
            .find(|v| !v.is_empty())
            .unwrap_or("")
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5PrioritySkills {
    #[serde(rename = "$text", default)]
    pub value: String,
}

// -- Attributes --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Attributes {
    #[serde(rename = "attribute", default)]
    pub items: Vec<Chum5Attribute>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Attribute {
    #[serde(default)]
    pub name: String,
    /// `base` and `karma` are points bought on top of this racial minimum.
    #[serde(default)]
    pub metatypemin: String,
    #[serde(default)]
    pub metatypemax: String,
    /// Only written by older versions (seen in 5.183, gone by 5.202), which include the minimum in `base`.
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub karma: String,
}

impl Chum5Attribute {
    pub fn total(&self) -> i32 {
        let minimum = if self.value.is_some() {
            0
        } else {
            parse_int(&self.metatypemin)
        };
        minimum + parse_int(&self.base) + parse_int(&self.karma)
    }
}

// -- Skills --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5NewSkills {
    #[serde(default)]
    pub skills: Chum5SkillList,
    #[serde(default)]
    pub groups: Chum5SkillGroupList,
    #[serde(default)]
    pub knoskills: Chum5KnoSkillList,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SkillList {
    #[serde(rename = "skill", default)]
    pub items: Vec<Chum5Skill>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Skill {
    #[serde(default)]
    pub suid: String,
    #[serde(default)]
    pub buywithkarma: String,
    #[serde(default)]
    pub skillcategory: String,
    /// What an exotic skill covers.
    #[serde(default)]
    pub specific: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub karma: String,
    /// Single specialization (legacy format).
    #[serde(default)]
    pub spec: String,
    /// Multiple specializations (newer format).
    #[serde(default)]
    pub specs: Chum5SpecList,
}

impl Chum5Skill {
    pub fn spec_names(&self) -> Vec<String> {
        let mut specs: Vec<String> = self
            .specs
            .items
            .iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| s.name.clone())
            .collect();
        if specs.is_empty() && !self.spec.is_empty() {
            specs.push(self.spec.clone());
        }
        specs
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SpecList {
    #[serde(rename = "spec", default)]
    pub items: Vec<Chum5Spec>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Spec {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub free: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5KnoSkillList {
    #[serde(rename = "skill", default)]
    pub items: Vec<Chum5KnoSkill>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5KnoSkill {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub karma: String,
    #[serde(default)]
    pub buywithkarma: String,
    #[serde(default)]
    pub specs: Chum5SpecList,
    #[serde(rename = "type", alias = "category", default)]
    pub category: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SkillGroupList {
    #[serde(rename = "group", default)]
    pub items: Vec<Chum5SkillGroup>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SkillGroup {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub karma: String,
}

// -- Improvements --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5ImprovementList {
    #[serde(rename = "improvement", default)]
    pub items: Vec<Chum5Improvement>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Improvement {
    /// Spelled with three t's in the files.
    #[serde(rename = "improvementttype", default)]
    pub kind: String,
    #[serde(default)]
    pub improvedname: String,
    #[serde(default)]
    pub val: String,
    #[serde(default)]
    pub enabled: String,
}

impl Chum5Character {
    /// The sum of the enabled improvements of a kind, for one thing or for everything.
    pub fn improved(&self, kind: &str, name: Option<&str>) -> ImportResult<i32> {
        let mut total = 0.0;
        for i in &self.improvements.items {
            let named = name.is_none_or(|n| n == i.improvedname);
            if i.kind == kind && named && i.enabled != "False" {
                total += number(&i.val, 0)?;
            }
        }
        Ok(total as i32)
    }
}

// -- Martial arts and spirits --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5MartialArtList {
    #[serde(rename = "martialart", default)]
    pub items: Vec<Chum5MartialArt>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5MartialArt {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub cost: String,
    #[serde(default)]
    pub isquality: String,
    #[serde(default)]
    pub martialarttechniques: Chum5TechniqueList,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5TechniqueList {
    #[serde(rename = "martialarttechnique", default)]
    pub items: Vec<Chum5Technique>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Technique {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SpiritList {
    #[serde(rename = "spirit", default)]
    pub items: Vec<Chum5Spirit>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Spirit {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub services: String,
    #[serde(default)]
    pub force: String,
    #[serde(default)]
    pub fettered: String,
    /// "Spirit" or "Sprite".
    #[serde(rename = "type", default)]
    pub kind: String,
}

// -- Qualities --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5QualityList {
    #[serde(rename = "quality", default)]
    pub items: Vec<Chum5Quality>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Quality {
    #[serde(default)]
    pub name: String,
    /// "Positive" or "Negative"
    #[serde(rename = "qualitytype", alias = "type", default)]
    pub quality_type: String,
    #[serde(default)]
    pub qualitysource: String,
    #[serde(default)]
    pub contributetolimit: String,
    #[serde(default)]
    pub canbuywithspellpoints: String,
    #[serde(default)]
    pub metagenetic: String,
    #[serde(default)]
    pub bp: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Cyberware/Bioware --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5CyberwareList {
    #[serde(rename = "cyberware", default)]
    pub items: Vec<Chum5Cyberware>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Cyberware {
    #[serde(default)]
    pub name: String,
    /// "Cyberware" or "Bioware"; missing in older files.
    #[serde(default)]
    pub improvementsource: String,
    #[serde(default)]
    pub rating: String,
    /// The section of the catalogue, e.g. "Bodyware".
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub prototypetranshuman: String,
    /// Essence, as a number or a formula ("Rating * 0.2").
    #[serde(default)]
    pub ess: String,
    #[serde(default)]
    pub cost: String,
    #[serde(rename = "avail", default)]
    pub availability: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Spells --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5SpellList {
    #[serde(rename = "spell", default)]
    pub items: Vec<Chum5Spell>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Spell {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub category: String,
    /// "P" = Physical, "M" = Mana
    #[serde(rename = "type", default)]
    pub spell_type: String,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub damage: String,
    #[serde(default)]
    pub duration: String,
    #[serde(rename = "dv", alias = "drain", default)]
    pub drain: String,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub freebonus: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Adept Powers --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5PowerList {
    #[serde(rename = "power", default)]
    pub items: Vec<Chum5Power>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Power {
    #[serde(default)]
    pub name: String,
    /// PP cost per level as decimal string (e.g. "0.25").
    #[serde(default)]
    pub pointsperlevel: String,
    #[serde(default)]
    pub levels: String,
    #[serde(default)]
    pub extrapointcost: String,
    #[serde(default)]
    pub rating: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Complex Forms --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5ComplexFormList {
    #[serde(rename = "complexform", default)]
    pub items: Vec<Chum5ComplexForm>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5ComplexForm {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub duration: String,
    /// Fading value (field name is "fv" in .chum5).
    #[serde(default)]
    pub fv: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Contacts --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5ContactList {
    #[serde(rename = "contact", default)]
    pub items: Vec<Chum5Contact>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Contact {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub guid: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub connection: String,
    #[serde(default)]
    pub loyalty: String,
    #[serde(default)]
    pub free: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub blackmail: String,
    #[serde(default)]
    pub group: String,
}

// -- Weapons --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5WeaponList {
    #[serde(rename = "weapon", default)]
    pub items: Vec<Chum5Weapon>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Weapon {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub damage: String,
    #[serde(default)]
    pub ap: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub ammo: String,
    #[serde(default)]
    pub cost: String,
    #[serde(rename = "avail", default)]
    pub availability: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Armor --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5ArmorList {
    #[serde(rename = "armor", default)]
    pub items: Vec<Chum5Armor>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Armor {
    #[serde(default)]
    pub name: String,
    /// Armor value (field name matches element name "armor").
    #[serde(rename = "armor", default)]
    pub armor_value: String,
    #[serde(default)]
    pub cost: String,
    #[serde(rename = "avail", default)]
    pub availability: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Gear --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5GearList {
    #[serde(rename = "gear", default)]
    pub items: Vec<Chum5Gear>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Gear {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub rating: String,
    #[serde(default)]
    pub cost: String,
    #[serde(default)]
    pub qty: String,
    /// How many the price is for, e.g. 10 rounds.
    #[serde(default)]
    pub costfor: String,
    #[serde(default)]
    pub bonded: String,
    #[serde(default)]
    pub extra: String,
    #[serde(rename = "avail", default)]
    pub availability: String,
    #[serde(default)]
    pub children: Chum5GearList,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Vehicles --

#[derive(Debug, Default, Deserialize)]
pub struct Chum5VehicleList {
    #[serde(rename = "vehicle", default)]
    pub items: Vec<Chum5Vehicle>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Chum5Vehicle {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub handling: String,
    #[serde(default)]
    pub speed: String,
    #[serde(rename = "accel", alias = "acceleration", default)]
    pub acceleration: String,
    #[serde(default)]
    pub armor: String,
    #[serde(default)]
    pub cost: String,
    #[serde(rename = "avail", default)]
    pub availability: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub pilot: String,
    #[serde(default)]
    pub sensor: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub page: String,
}

// -- Helpers --

pub fn parse_int(s: &str) -> i32 {
    s.trim().parse().unwrap_or(0)
}

/// A number, or a formula that may use the item's rating. Blank is 0.
pub fn number(text: &str, rating: i32) -> ImportResult<f64> {
    let text = text.trim().trim_start_matches('+');
    if text.is_empty() {
        return Ok(0.0);
    }
    expr::evaluate(text, &[("Rating", f64::from(rating))])
        .map_err(|e| ImportError::Invalid(e.to_string()))
}

pub fn parse_bool(s: &str) -> bool {
    matches!(s.trim().to_lowercase().as_str(), "true" | "1" | "yes")
}
