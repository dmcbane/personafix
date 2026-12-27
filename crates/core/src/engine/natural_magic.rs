//! Magic that comes with what a character is, such as a shapeshifter or one of the Infected. Those
//! are Awakened but not magicians: Run Faster p. 102 and 141, Runner's Companion (SR4) p. 75-87,
//! Street Magic (SR4) p. 24-26.

use std::borrow::Cow;

use super::changed;
use super::critter::POWER;
use super::sheet;
use crate::model::said::Said;
use crate::model::{character::CharacterBase, edition::Edition};
use crate::say;

/// What the character's nature gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaturalMagic {
    pub start: u8,
    pub max: u8,
    /// Essence that went with what brought it, in hundredths. The start has that taken off already.
    pub essence: u16,
    /// It is a talent, or comes from one.
    pub talent: bool,
    /// It serves the character's own powers and nothing else.
    pub powers_only: bool,
}

/// None: it has none, or its Magic comes with its critter's numbers.
pub fn of(base: &CharacterBase) -> Option<NaturalMagic> {
    let critter = base.racial_limits.as_ref().and_then(|l| l.critter.as_ref());
    if base.edition == Edition::SR6 || critter.is_some() || changed::is_zombie(base) {
        return None;
    }
    let mut found: Option<NaturalMagic> = None;
    for one in sheet::magic_sources(base) {
        found = Some(match found {
            None => one,
            Some(f) => NaturalMagic {
                start: f.start.max(one.start),
                max: f.max.max(one.max),
                essence: f.essence.saturating_add(one.essence),
                talent: f.talent || one.talent,
                powers_only: f.powers_only && one.powers_only,
            },
        });
    }
    // The disease lowers the most there can be along with Essence.
    found.map(|f| NaturalMagic {
        max: f
            .max
            .saturating_sub(f.essence.div_ceil(100) as u8)
            .max(f.start),
        ..f
    })
}

/// Its Magic, if that is all it has: it is no magician, adept or the like.
pub fn dormant(base: &CharacterBase) -> Option<NaturalMagic> {
    match base.magic_tradition {
        Some(_) => None,
        None => of(base).filter(|n| !n.talent),
    }
}

/// The character with its Magic written down, if nothing was chosen yet.
pub fn filled(base: &CharacterBase) -> Cow<'_, CharacterBase> {
    let a = &base.attributes;
    if a.magic.is_some() || a.resonance.is_some() || base.magic_tradition.is_some() {
        return Cow::Borrowed(base);
    }
    match of(base) {
        None => Cow::Borrowed(base),
        Some(natural) => {
            let mut base = base.clone();
            base.attributes.magic = Some(natural.start);
            Cow::Owned(base)
        }
    }
}

/// SR4's game data doesn't say which magical skills go with what. SR5's does.
pub(super) fn sr4_skill(base: &CharacterBase, name: &str, group: &str) -> bool {
    let has = |power: &str| {
        let mut items = base.items.iter();
        items.any(|i| i.kind == POWER && i.name == power)
    };
    let quality = |wanted: &str| base.qualities.iter().any(|q| q.name == wanted);
    match name {
        "Assensing" | "Astral Combat" => {
            has("Dual Natured") || has("Shift (Drake)") || quality("Astral Sight")
        }
        "Counterspelling" if has("Magical Guard") => true,
        _ => {
            (group == "Sorcery" && quality("Spell Knack"))
                || (group == "Conjuring" && quality("Spirit Knack"))
        }
    }
}

/// What a new character's Magic can't be.
pub fn rating_problem(base: &CharacterBase) -> Option<Said> {
    let (natural, value) = (dormant(base)?, base.attributes.magic?);
    let grades = base.purchases.initiations.len() as u8;
    let (least, most) = (natural.start, natural.max.saturating_add(grades));
    (value < least || value > most).then(|| {
        say!(
            "Magic {value} is outside its natural range, {least} to {most}",
            value,
            least,
            most
        )
    })
}

/// Why it can't initiate, or bond foci. None: it can.
pub fn not_active(base: &CharacterBase) -> Option<Said> {
    dormant(base)
        .filter(|n| n.powers_only)
        .map(|_| say!("The character has Magic only by nature, and isn't magically active"))
}
