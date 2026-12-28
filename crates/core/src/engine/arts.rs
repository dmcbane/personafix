//! SR5: the arts that initiates learn (Street Grimoire p. 139). Whoever enters one learns one of its
//! rituals, enchantments or metamagics along with it. More of its rituals and enchantments cost
//! karma like others, and each further metamagic takes a grade.
//!
//! What came with an art is marked as such: a metamagic is `included`, a spell is `free`. What
//! characters learned before, or in Chummer, has no mark and stays as it was paid for.

use serde_json::Value;

use super::magic;
use crate::model::{
    character::CharacterBase,
    edition::Edition,
    items::OwnedItem,
    magic::Spell,
    qualities::GRANTED,
    rule_table::Rule,
    said::{Said, name},
};
use crate::say;

pub const ART: &str = "metamagic/arts";
pub const METAMAGIC: &str = "metamagic/metamagics";
pub const SPELL: &str = "spells/spells";

/// The arts a lesson belongs to: those it needs, or could be learned with.
pub fn arts_of(data: &Value) -> Vec<&str> {
    fn look<'a>(node: &'a Value, out: &mut Vec<&'a str>) {
        match node {
            Value::Array(all) => all.iter().for_each(|one| look(one, out)),
            Value::Object(all) => {
                for (tag, node) in all {
                    match tag.as_str() {
                        "art" | "metamagicart" => names(node, out),
                        _ => look(node, out),
                    }
                }
            }
            _ => {}
        }
    }
    fn names<'a>(node: &'a Value, out: &mut Vec<&'a str>) {
        match node {
            Value::Array(all) => all.iter().for_each(|one| names(one, out)),
            Value::String(name) => out.push(name),
            _ => {}
        }
    }
    let mut out = vec![];
    look(&data["required"], &mut out);
    out
}

fn own(id: &str) -> bool {
    !id.starts_with(GRANTED)
}

/// Whether it came with an art, and not with something else.
pub fn came_along(item: &OwnedItem) -> bool {
    item.kind == METAMAGIC && item.included && own(&item.id)
}

fn spell_came_along(spell: &Spell) -> bool {
    spell.free && own(&spell.id) && !spell_arts(spell).is_empty()
}

fn spell_arts(spell: &Spell) -> Vec<&str> {
    spell.data.as_ref().map(arts_of).unwrap_or_default()
}

/// Files of Chummer don't say which art a lesson belongs to.
fn from_file(data: &Value) -> bool {
    data.get("guid").is_some()
}

/// A lesson that came along: its kind, its name and its arts.
type Lesson<'a> = (&'static str, &'a str, Vec<&'a str>);

/// Gives each lesson that came along an art of its own. What is left: arts that brought nothing
/// yet, and lessons that no art brought.
fn matched(base: &CharacterBase) -> (Vec<&OwnedItem>, Vec<Lesson<'_>>) {
    let mut arts: Vec<&OwnedItem> = magic::lessons(base, ART).collect();
    let metamagics = base.items.iter().filter(|i| came_along(i));
    let metamagics = metamagics.filter(|i| !from_file(&i.data));
    let spells = base.spells.iter().filter(|s| spell_came_along(s));
    let mut lessons: Vec<Lesson> = metamagics
        .map(|i| (METAMAGIC, i.name.as_str(), arts_of(&i.data)))
        .collect();
    lessons.extend(spells.map(|s| (SPELL, s.name.as_str(), spell_arts(s))));
    // Those that fit only one go first.
    lessons.sort_by_key(|(_, _, of)| of.len());
    lessons.retain(|(_, _, of)| {
        let at = arts.iter().position(|art| of.contains(&art.name.as_str()));
        at.map(|at| arts.remove(at)).is_none()
    });
    (arts, lessons)
}

/// The arts that still bring a lesson along.
pub fn open(base: &CharacterBase) -> Vec<String> {
    if base.edition != Edition::SR5 || base.rules().on(Rule::IgnoreArts) {
        return vec![];
    }
    // One that was paid for since says that the art was entered without that.
    let paid = |art: &OwnedItem| {
        let of = |arts: Vec<&str>| arts.contains(&art.name.as_str());
        magic::lessons(base, METAMAGIC).any(|i| i.rating >= art.rating && of(arts_of(&i.data)))
            || base.spells.iter().any(|s| !s.free && of(spell_arts(s)))
    };
    let left = matched(base).0.into_iter();
    // In Chummer the lesson of an art was paid for, or left out.
    let left = left.filter(|art| !from_file(&art.data) && !paid(art));
    left.map(|art| art.name.clone()).collect()
}

/// Whether a lesson with this entry can come with an art now.
pub fn brings(base: &CharacterBase, data: &Value) -> bool {
    let of = arts_of(data);
    open(base).iter().any(|art| of.contains(&art.as_str()))
}

fn unmatched(kind: &str, called: &str) -> Said {
    say!(
        "{lesson} comes with none of the arts this character entered",
        lesson = name(kind, called)
    )
}

/// Refuses a lesson that is marked but that no art brings.
pub(super) fn check(
    base: &CharacterBase,
    kind: &str,
    called: &str,
    data: &Value,
) -> Result<(), Said> {
    match brings(base, data) {
        true => Ok(()),
        false => Err(unmatched(kind, called)),
    }
}

/// Lessons that are marked but have no art of their own.
pub fn problems(base: &CharacterBase) -> Vec<Said> {
    if base.edition != Edition::SR5 {
        return vec![];
    }
    let lost = matched(base).1.into_iter();
    lost.map(|(kind, called, _)| unmatched(kind, called))
        .collect()
}
