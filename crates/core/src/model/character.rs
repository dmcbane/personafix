use crate::model::said::Said;
use std::collections::HashMap;

use crate::engine::two_forms::AnimalForm;
use crate::engine::{
    actions::CombatAction, ai::Ai, arms::Arms, books::OtherBook, critter::CritterPowers,
    drugs::DrugSheet, learning::Learning, magic::Magic, matrix::Matrix, movement::Movement,
    people::People, pools::Pools, resonance::Resonance, sr6::Sr6Sheet, vehicles::VehicleSheet,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::{
    effects::{Effect, Limits, effective_limits},
    prices::{self, Modifiers},
    sheet,
    sr6_gear::{
        bonuses::Bonuses,
        price::{Buyer, Size},
    },
    sr6_traits,
};

use super::{
    attributes::{Attributes, Metatype, RacialLimits},
    augmentations::Augmentation,
    belongings::Belongings,
    build::{BuildSettings, Purchases},
    condition::Condition,
    contacts::Contact,
    critter::Owner,
    edition::Edition,
    gear::{Armor, GearItem, Vehicle, Weapon},
    improvements::Improvement,
    items::OwnedItem,
    magic::{AdeptPower, ComplexForm, MagicTradition, Spell},
    priority::PrioritySelection,
    qualities::Quality,
    rule_table::Rule,
    skills::{KnowledgeSkill, Skill, SkillGroup},
    validation::ValidationError,
};

/// A character in-progress during creation. Not yet validated or finalized.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterDraft {
    pub name: String,
    pub edition: Edition,
    pub metatype: Metatype,
    /// Limits from the game data. None: use the built-in ones for a core metatype.
    #[serde(default)]
    pub racial_limits: Option<RacialLimits>,
    /// How it was built. None: the edition's standard method.
    #[serde(default)]
    pub build: Option<BuildSettings>,
    #[serde(default)]
    pub purchases: Purchases,
    pub attributes: Attributes,
    pub skills: Vec<Skill>,
    pub skill_groups: Vec<SkillGroup>,
    #[serde(default)]
    pub knowledge_skills: Vec<KnowledgeSkill>,
    pub qualities: Vec<Quality>,
    pub augmentations: Vec<Augmentation>,
    pub spells: Vec<Spell>,
    pub adept_powers: Vec<AdeptPower>,
    pub complex_forms: Vec<ComplexForm>,
    pub contacts: Vec<Contact>,
    pub weapons: Vec<Weapon>,
    pub armor: Vec<Armor>,
    pub gear: Vec<GearItem>,
    pub vehicles: Vec<Vehicle>,
    /// Belongings with their parts. The lists above are from before this existed.
    #[serde(default)]
    pub items: Vec<OwnedItem>,
    /// SR5 only.
    pub priority_selection: Option<PrioritySelection>,
    /// SR5 only. Which awakened tradition the character follows.
    #[serde(default)]
    pub magic_tradition: Option<MagicTradition>,
    /// Magician sub-tradition (SR5): "Hermetic", "Shaman", "Other", etc.
    #[serde(default)]
    pub tradition_name: Option<String>,
    /// SR4: BP total. SR5: karma total.
    pub creation_points_spent: i32,
    /// Nuyen spent on anything that isn't one of the items above.
    pub nuyen_spent: i64,
}

/// What a character's belongings come to.
#[derive(Debug, Clone, Default)]
pub struct GearAccount {
    pub cost: i64,
    /// Nuyen to spend beyond what the build gives, such as from In Debt.
    pub extra_nuyen: i64,
    /// What qualities say about the most points or karma to turn into nuyen.
    pub nuyen_maximum: i32,
    /// What couldn't be priced.
    pub problems: Vec<String>,
}

impl CharacterDraft {
    /// The character as it would be saved.
    pub fn as_base(&self) -> CharacterBase {
        let mut base = CharacterBase {
            id: String::new(),
            campaign_id: String::new(),
            name: self.name.clone(),
            edition: self.edition,
            metatype: self.metatype.clone(),
            racial_limits: self.racial_limits.clone(),
            build: self.build.clone(),
            purchases: self.purchases.clone(),
            attributes: self.attributes.clone(),
            skills: self.skills.clone(),
            skill_groups: self.skill_groups.clone(),
            knowledge_skills: self.knowledge_skills.clone(),
            qualities: self.qualities.clone(),
            augmentations: self.augmentations.clone(),
            spells: self.spells.clone(),
            adept_powers: self.adept_powers.clone(),
            complex_forms: self.complex_forms.clone(),
            contacts: self.contacts.clone(),
            weapons: self.weapons.clone(),
            armor: self.armor.clone(),
            gear: self.gear.clone(),
            vehicles: self.vehicles.clone(),
            items: self.items.clone(),
            priority_selection: self.priority_selection.clone(),
            magic_tradition: self.magic_tradition,
            tradition_name: self.tradition_name.clone(),
            notes: String::new(),
            essence_hole: 0,
        };
        crate::engine::changed::mutate(&mut base);
        base
    }

    pub fn gear_account(&self) -> GearAccount {
        let weapons = self.weapons.iter().map(|i| i.cost);
        let armor = self.armor.iter().map(|i| i.cost);
        let gear = self.gear.iter().map(|i| i.cost);
        let vehicles = self.vehicles.iter().map(|i| i.cost);
        let augmentations = self.augmentations.iter().map(|i| i.cost);
        let old = weapons.chain(armor).chain(gear).chain(vehicles);
        let old = old.chain(augmentations).sum::<i64>() + self.nuyen_spent;
        let grades = &self.purchases;
        let grades = grades.initiations.iter().chain(&grades.submersions);
        let taught = grades.filter(|g| g.schooling);
        let old = old + crate::engine::magic::SCHOOLING * taught.count() as i64;

        let modifiers = self.price_modifiers();
        let (items, problems) = prices::all(&self.items, &modifiers, self.edition);
        GearAccount {
            // Part of a nuyen still has to be paid.
            cost: old + (items - 1e-6).ceil() as i64,
            extra_nuyen: modifiers.extra_nuyen as i64,
            nuyen_maximum: modifiers.nuyen_maximum as i32,
            problems,
        }
    }

    /// What the character does to prices.
    pub fn price_modifiers(&self) -> Modifiers {
        let limits = self.racial_limits.as_ref();
        if self.edition == Edition::SR6 {
            let extras = sr6_traits::extras(&self.as_base());
            let (armor, lifestyle) = Bonuses::of(&self.items).with(&extras).prices();
            return Modifiers {
                buyer: Buyer {
                    size: Size::of(&self.metatype),
                    armor,
                    lifestyle,
                    monthly: crate::engine::sr6_arts::monthly(&self.qualities),
                },
                ..Default::default()
            };
        }
        let effects = sheet::compute(&self.as_base(), limits).effects;
        let mut modifiers = Modifiers::from_effects(&effects, self.edition);
        let rules = self.rules();
        let illegal = [Rule::RestrictedPrice, Rule::ForbiddenPrice].map(|r| rules.get(r));
        modifiers.overmodified = rules.on(Rule::Overmodify);
        modifiers.illegal = (illegal != [100, 100]).then_some(illegal.into());
        modifiers.limb_max = limits.map(|l| {
            let highest = |code, (min, max): (u8, u8)| {
                let (min, max) = (f64::from(min), f64::from(max));
                effective_limits(&effects, code, Limits { min, max, aug: max }).max
            };
            (highest("AGI", l.agility), highest("STR", l.strength))
        });
        modifiers
    }

    /// What all its items cost, and what couldn't be priced.
    pub fn items_price(&self) -> (f64, Vec<String>) {
        prices::all(&self.items, &self.price_modifiers(), self.edition)
    }

    /// The price of each item, by its id. Leaves out any without one: `gear_account` names them.
    pub fn item_costs(&self) -> HashMap<String, f64> {
        let modifiers = prices::prepare(&self.items, &self.price_modifiers());
        let cost = |item: &OwnedItem| {
            let cost = prices::total(item, &modifiers, self.edition).ok()?;
            Some((item.id.clone(), cost))
        };
        self.items.iter().filter_map(cost).collect()
    }

    /// What all the character's belongings cost.
    pub fn gear_cost(&self) -> i64 {
        self.gear_account().cost
    }
}

/// The persisted base state of a finalized character.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterBase {
    pub id: String,
    pub campaign_id: String,
    pub name: String,
    pub edition: Edition,
    pub metatype: Metatype,
    /// Limits from the game data. None: use the built-in ones for a core metatype.
    #[serde(default)]
    pub racial_limits: Option<RacialLimits>,
    /// How it was built. None: the edition's standard method.
    #[serde(default)]
    pub build: Option<BuildSettings>,
    #[serde(default)]
    pub purchases: Purchases,
    pub attributes: Attributes,
    pub skills: Vec<Skill>,
    pub skill_groups: Vec<SkillGroup>,
    #[serde(default)]
    pub knowledge_skills: Vec<KnowledgeSkill>,
    pub qualities: Vec<Quality>,
    pub augmentations: Vec<Augmentation>,
    pub spells: Vec<Spell>,
    pub adept_powers: Vec<AdeptPower>,
    pub complex_forms: Vec<ComplexForm>,
    pub contacts: Vec<Contact>,
    pub weapons: Vec<Weapon>,
    pub armor: Vec<Armor>,
    pub gear: Vec<GearItem>,
    pub vehicles: Vec<Vehicle>,
    /// Belongings with their parts. The lists above are from before this existed.
    #[serde(default)]
    pub items: Vec<OwnedItem>,
    pub priority_selection: Option<PrioritySelection>,
    #[serde(default)]
    pub magic_tradition: Option<MagicTradition>,
    /// Magician sub-tradition: "Hermetic", "Shaman", "Other", etc.
    /// SR4 uses totem/tradition qualities instead; leave null for SR4.
    #[serde(default)]
    pub tradition_name: Option<String>,
    #[serde(default)]
    pub notes: String,
    /// Essence lost to augmentations that are gone, in hundredths. New ones use it up first.
    /// Worked out from the history, so it isn't stored with the character.
    #[serde(default)]
    pub essence_hole: i32,
}

impl CharacterBase {
    /// The character as the builder would have it, to check choices against.
    pub fn as_draft(&self) -> CharacterDraft {
        let base = self.clone();
        CharacterDraft {
            name: base.name,
            edition: base.edition,
            metatype: base.metatype,
            racial_limits: base.racial_limits,
            build: base.build,
            purchases: base.purchases,
            attributes: base.attributes,
            skills: base.skills,
            skill_groups: base.skill_groups,
            knowledge_skills: base.knowledge_skills,
            qualities: base.qualities,
            augmentations: base.augmentations,
            spells: base.spells,
            adept_powers: base.adept_powers,
            complex_forms: base.complex_forms,
            contacts: base.contacts,
            weapons: base.weapons,
            armor: base.armor,
            gear: base.gear,
            vehicles: base.vehicles,
            items: base.items,
            priority_selection: base.priority_selection,
            magic_tradition: base.magic_tradition,
            tradition_name: base.tradition_name,
            creation_points_spent: 0,
            nuyen_spent: 0,
        }
    }
}

/// Fully computed character state — the projection of base + all ledger events.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ComputedCharacter {
    pub base: CharacterBase,
    /// SR5 shapeshifters: what is different as the animal. The rest of the sheet is about the
    /// metahuman.
    #[serde(default)]
    pub animal: Option<AnimalForm>,
    /// All of it as the animal, for when it is in that form.
    #[serde(default)]
    pub as_animal: Option<Box<ComputedCharacter>>,
    /// What it owns, as lists.
    pub belongings: Belongings,
    /// Bonuses from what it has.
    pub effects: Vec<Effect>,
    /// Bonuses that aren't applied yet, worded for display.
    pub unapplied: Vec<Said>,
    /// What it rolls. Filled in by whoever has the game's list of skills.
    #[serde(default)]
    pub pools: Pools,
    /// What it can do with magic. Filled in with `pools`.
    #[serde(default)]
    pub magic: Magic,
    /// What it can do with Resonance, and its living persona. Filled in with `pools`.
    #[serde(default)]
    pub resonance: Resonance,
    /// Its weapons. Filled in with the pools, which they need.
    #[serde(default)]
    pub arms: Arms,
    /// Its vehicles and drones with their mods. Filled in after `pools`.
    #[serde(default)]
    pub vehicles: Vec<VehicleSheet>,
    /// Commlinks and decks, and what they're used for. Filled in after `pools`.
    #[serde(default)]
    pub matrix: Matrix,
    /// SR5: what it can do in a fight. Filled in after `matrix`.
    #[serde(default)]
    pub actions: Vec<CombatAction>,
    /// Only for characters that are programs. Filled in with `matrix`.
    #[serde(default)]
    pub ai: Option<Ai>,
    /// Drugs it has or took. Filled in with `matrix`.
    #[serde(default)]
    pub drugs: Vec<DrugSheet>,
    #[serde(default)]
    pub critter: CritterPowers,
    /// Damage and spent Edge.
    #[serde(default)]
    pub condition: Condition,
    /// How fast it is on foot, in water and in the air. Filled in with `matrix`.
    #[serde(default)]
    pub movement: Vec<Movement>,
    /// What karma can raise. Filled in after `pools`.
    #[serde(default)]
    pub learning: Learning,
    /// What others think of it, and its calendar.
    #[serde(default)]
    pub people: People,
    /// SR6: numbers the other editions don't have.
    #[serde(default)]
    pub sr6: Option<Sr6Sheet>,
    /// What it has from books that aren't in use.
    #[serde(default)]
    pub other_books: Vec<OtherBook>,
    /// All resolved improvements (from qualities, augmentations, gear, etc.).
    pub active_improvements: Vec<Improvement>,
    /// Final computed attributes after all improvements.
    pub computed_attributes: Attributes,
    /// Validation errors/warnings for the current state.
    pub validation_errors: Vec<ValidationError>,
    /// Total karma earned across all runs.
    pub total_karma_earned: i32,
    /// Total karma spent on improvements.
    pub total_karma_spent: i32,
    /// Current nuyen balance.
    pub nuyen: i64,
    /// Physical condition monitor boxes.
    pub physical_condition_monitor: u8,
    /// Stun condition monitor boxes.
    pub stun_condition_monitor: u8,
    /// Initiative score.
    pub initiative: i32,
    /// Initiative dice.
    pub initiative_dice: u8,
    /// Current initiation grade (Awakened characters). 0 = not initiated.
    pub initiation_grade: u8,
    /// Current submersion grade (Emerged characters). 0 = not submerged.
    pub submersion_grade: u8,
    /// Effective armor rating after edition-specific stacking rules.
    pub effective_armor: u32,
    /// Impact armor. SR4 only.
    #[serde(default)]
    pub impact_armor: Option<u32>,
}

/// Lightweight summary for list views.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CharacterSummary {
    pub id: String,
    pub name: String,
    pub edition: Edition,
    pub metatype: Metatype,
    #[serde(default)]
    pub metavariant: Option<String>,
    /// A critter's owner, by id.
    #[serde(default)]
    pub owner: Option<Owner>,
    /// The players don't know of it, or of its owner.
    #[serde(default)]
    pub gm_only: bool,
    pub total_karma: i32,
}
