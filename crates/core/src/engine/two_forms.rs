//! SR5 shapeshifters: Run Faster p. 102-103. They have eight attributes twice, for the animal and
//! for the metahuman. Points bought in creation count for both; in play each is raised by itself.
//! The other attributes, and everything a character has, are the same in both forms.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::pools;
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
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
    Some(base)
}

/// The same for one still being made.
pub fn made_as_animal(draft: &CharacterDraft) -> Option<CharacterDraft> {
    let mut draft = draft.clone();
    become_animal(&mut draft.attributes, &mut draft.racial_limits)?;
    Some(draft)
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
