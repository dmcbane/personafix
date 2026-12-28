//! SR5 shapeshifters: Run Faster p. 102-103. They have eight attributes twice, for the animal and
//! for the metahuman. Points bought in creation count for both; in play each is raised by itself.
//! The other attributes, and everything a character has, are the same in both forms.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::arms::{self, WeaponStats};
use super::{movement, pools, sheet};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    items::OwnedItem,
    qualities::Quality,
};

/// The attributes there are two of, in the order the animal's are kept in.
pub const NAMES: [&str; 8] = [
    "body",
    "agility",
    "reaction",
    "strength",
    "willpower",
    "logic",
    "intuition",
    "charisma",
];

/// What the animal's are called where attributes are raised.
pub const ANIMAL: [&str; 8] = [
    "animal_body",
    "animal_agility",
    "animal_reaction",
    "animal_strength",
    "animal_willpower",
    "animal_logic",
    "animal_intuition",
    "animal_charisma",
];

/// The same for those who use codes, in the same order.
pub const CODES: [&str; 8] = ["BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA"];

/// The character in its animal form, where that differs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnimalForm {
    /// In the order of [`NAMES`], with augmentations and without.
    pub attributes: [u8; 8],
    pub natural: [u8; 8],
    pub limits: [(u8, u8); 8],
    pub physical_condition_monitor: u8,
    pub stun_condition_monitor: u8,
    pub initiative: i32,
    pub initiative_dice: u8,
    /// Physical, mental and social.
    pub physical_limit: i32,
    pub mental_limit: i32,
    pub social_limit: i32,
    /// What it fights with that is part of its body. Filled in by [`joined`].
    #[serde(default)]
    pub weapons: Vec<WeaponStats>,
}

pub fn eight(a: &Attributes) -> [u8; 8] {
    [
        a.body,
        a.agility,
        a.reaction,
        a.strength,
        a.willpower,
        a.logic,
        a.intuition,
        a.charisma,
    ]
}

pub fn ranges(l: &RacialLimits) -> [(u8, u8); 8] {
    [
        l.body,
        l.agility,
        l.reaction,
        l.strength,
        l.willpower,
        l.logic,
        l.intuition,
        l.charisma,
    ]
}

pub fn set_eight(a: &mut Attributes, all: [u8; 8]) {
    [
        a.body,
        a.agility,
        a.reaction,
        a.strength,
        a.willpower,
        a.logic,
        a.intuition,
        a.charisma,
    ] = all;
}

pub fn set_ranges(l: &mut RacialLimits, all: [(u8, u8); 8]) {
    [
        l.body,
        l.agility,
        l.reaction,
        l.strength,
        l.willpower,
        l.logic,
        l.intuition,
        l.charisma,
    ] = all;
}

/// The animal's attributes: its own once play began, before that as far above their least as the
/// metahuman's. None: it has one form.
pub fn animal(a: &Attributes, limits: Option<&RacialLimits>) -> Option<[u8; 8]> {
    let limits = limits?;
    let form = limits.animal.as_ref()?;
    let own = form.limits;
    Some(form.attributes.unwrap_or_else(|| {
        let (values, least) = (eight(a), ranges(limits));
        std::array::from_fn(|i| {
            own[i]
                .0
                .saturating_add(values[i].saturating_sub(least[i].0))
        })
    }))
}

/// The character with the animal's attributes and limits as its only ones.
pub fn as_animal(base: &CharacterBase) -> Option<CharacterBase> {
    let mut base = base.clone();
    become_animal(&mut base.attributes, &mut base.racial_limits)?;
    let (left, qualities) = std::mem::take(&mut base.qualities)
        .into_iter()
        .partition(|q| q.choice.contains(OF_METAHUMAN));
    base.qualities = qualities;
    let gone = only_from(&left, base.qualities.iter());
    base.items.retain(|i| !is_weapon_of(&gone, i));
    Some(base)
}

/// The same for one still being made.
pub fn made_as_animal(draft: &CharacterDraft) -> Option<CharacterDraft> {
    let mut draft = draft.clone();
    become_animal(&mut draft.attributes, &mut draft.racial_limits)?;
    Some(draft)
}

/// How the game data marks a quality that only one of the forms has.
const OF_ANIMAL: &str = "Shapeshifter Form Only";
const OF_METAHUMAN: &str = "Metahuman Form Only";

/// Whether this has two forms and is the metahuman now. [`as_animal`] leaves only the animal.
fn is_metahuman(base: &CharacterBase) -> bool {
    let limits = base.racial_limits.as_ref();
    limits.is_some_and(|l| l.animal.is_some())
}

/// Whether a quality does something in the form the character is in.
pub(super) fn counts(base: &CharacterBase, quality: &Quality) -> bool {
    !(is_metahuman(base) && quality.choice.contains(OF_ANIMAL))
}

/// Names of the weapons that these qualities bring and the others don't.
fn only_from<'a>(these: &[Quality], others: impl Iterator<Item = &'a Quality>) -> Vec<String> {
    let kept: Vec<String> = others.flat_map(sheet::weapon_names).collect();
    let mut names: Vec<String> = these.iter().flat_map(sheet::weapon_names).collect();
    names.retain(|name| !kept.contains(name));
    names
}

/// Files of Chummer list the weapons a body has with those that were bought.
fn is_weapon_of(names: &[String], item: &OwnedItem) -> bool {
    item.kind == "weapons/weapons" && names.contains(&item.name)
}

/// Whether a weapon among its things is part of the animal's body, while it is the metahuman.
pub(super) fn only_animal_has(base: &CharacterBase) -> impl Fn(&OwnedItem) -> bool + use<> {
    let mut names = vec![];
    if is_metahuman(base) {
        let (animal, others): (Vec<_>, Vec<_>) = base
            .qualities
            .iter()
            .cloned()
            .partition(|q| q.choice.contains(OF_ANIMAL));
        names = only_from(&animal, others.iter());
        let race = base.racial_limits.as_ref().and_then(|l| l.bonus.as_ref());
        let race = sheet::natural_weapon_names(race.and_then(|b| b.get("naturalweapon")));
        names.extend(race.into_iter().filter(|name| name.starts_with(BITE)));
    }
    move |item| is_weapon_of(&names, item)
}

/// Puts the two forms together once everything about both is known. Each has its own ways to move
/// in the game data, and the numbers of the other can't be used for them.
pub fn joined(mut c: ComputedCharacter, animal: Option<ComputedCharacter>) -> ComputedCharacter {
    let Some(mut animal) = animal else {
        return c;
    };
    animal.movement.retain(|m| m.form != movement::METAHUMAN);
    c.movement.retain(|m| m.form != movement::ANIMAL);
    let own = animal.movement.iter().filter(|m| !m.form.is_empty());
    c.movement.splice(0..0, own.cloned().collect::<Vec<_>>());
    if let Some(form) = &mut c.animal {
        form.weapons = natural_weapons(&animal);
    }
    c.as_animal = Some(Box::new(animal));
    c
}

/// Weapons of its body, which files of Chummer have among its things.
fn natural_weapons(c: &ComputedCharacter) -> Vec<WeaponStats> {
    let names = arms::bodily(&c.base);
    let all = c.arms.weapons.iter();
    let own = all.filter(|w| names.iter().any(|name| plain(name) == plain(&w.name)));
    own.cloned().collect()
}

/// "Talons (Falconine Form)" are the metahuman's "Talons".
pub(super) fn plain(name: &str) -> &str {
    let form = name.strip_suffix(" Form)").and_then(|n| n.split_once(" ("));
    form.map_or(name, |(plain, _)| plain)
}

/// All weapons of both forms, for files that have one list. What both have is the metahuman's.
pub fn every_weapon(c: &ComputedCharacter) -> Vec<WeaponStats> {
    let mut all = c.arms.weapons.clone();
    for one in c.animal.iter().flat_map(|animal| &animal.weapons) {
        if !all.iter().any(|w| plain(&w.name) == plain(&one.name)) {
            all.push(one.clone());
        }
    }
    all
}

const BITE: &str = "Bite";

/// A natural weapon of the race in this form. The bite stays with the animal, and claws turn into
/// hard nails (p. 102).
pub(super) fn weapon(base: &CharacterBase, mut weapon: Value) -> Option<Value> {
    if !is_metahuman(base) {
        return Some(weapon);
    }
    let name = weapon["name"].as_str().unwrap_or_default();
    if name.starts_with(BITE) {
        return None;
    }
    weapon["name"] = plain(name).into();
    Some(weapon)
}

fn become_animal(attributes: &mut Attributes, limits: &mut Option<RacialLimits>) -> Option<()> {
    let values = animal(attributes, limits.as_ref())?;
    let limits = limits.as_mut()?;
    let own = limits.animal.take()?.limits;
    set_ranges(limits, own);
    set_eight(attributes, values);
    Some(())
}

/// `now`: the character as the animal, computed.
pub fn summary(now: &ComputedCharacter) -> Option<AnimalForm> {
    let limits = pools::limits(now);
    let limit = |name: &str| {
        limits
            .iter()
            .find(|l| l.name == name)
            .map_or(0, |l| l.value)
    };
    Some(AnimalForm {
        attributes: eight(&now.computed_attributes),
        natural: eight(&now.base.attributes),
        limits: ranges(now.base.racial_limits.as_ref()?),
        physical_condition_monitor: now.physical_condition_monitor,
        stun_condition_monitor: now.stun_condition_monitor,
        initiative: now.initiative,
        initiative_dice: now.initiative_dice,
        physical_limit: limit("Physical"),
        mental_limit: limit("Mental"),
        social_limit: limit("Social"),
        weapons: vec![],
    })
}

/// Writes down what the animal's attributes are, so that raising the metahuman's doesn't move them.
pub fn part(base: &mut CharacterBase) {
    let now = animal(&base.attributes, base.racial_limits.as_ref());
    let form = base.racial_limits.as_mut().and_then(|l| l.animal.as_mut());
    if let Some(form) = form {
        form.attributes = now;
    }
}

/// Raises one of the animal's. False: that isn't one, or there is no animal.
pub fn raise(base: &mut CharacterBase, attribute: &str, to: u8) -> bool {
    let Some(at) = ANIMAL.iter().position(|name| *name == attribute) else {
        return false;
    };
    part(base);
    let form = base.racial_limits.as_mut().and_then(|l| l.animal.as_mut());
    let Some(values) = form.and_then(|f| f.attributes.as_mut()) else {
        return false;
    };
    values[at] = to;
    true
}
