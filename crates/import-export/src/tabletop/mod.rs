//! Characters for virtual tabletops, as their importers read them. What each of them reads is in
//! `docs/parity/virtual-tabletops.md`.
//!
//! These files hold what a character has and rolls, in finished numbers. The app puts
//! no text of a book into them. The notes of a character go along as they are.

mod eden;
mod genesis;
mod sr4;
mod sr5;

use personafix_core::engine::arms::WeaponStats;
use personafix_core::model::{
    character::ComputedCharacter, details::Extras, edition::Edition, said::Said,
};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A file, and what it leaves out.
#[derive(Debug)]
pub struct Made {
    pub text: String,
    pub notes: Vec<Said>,
}

/// What the file is for. Each edition has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// FoundryVTT's module `sr4-chummer-import`, for its system `shadowrun4e`.
    Sr4,
    /// Three importers for SR5 read the same file.
    Sr5,
    /// Roll20's sheet "Shadowrun Sixth World".
    SixthWorld,
    /// Roll20's sheet "Shadowrun6th-German".
    SixthGerman,
    /// FoundryVTT's system `shadowrun6-eden`.
    SixthFoundry,
}

/// `character` has its pools, weapons and devices already. `unloaded` are its weapons without any
/// ammunition in them.
pub fn file(
    character: &ComputedCharacter,
    unloaded: &[WeaponStats],
    extras: &Extras,
    target: Target,
) -> Result<Made, Said> {
    match (character.base.edition, target) {
        (Edition::SR4, Target::Sr4) => sr4::file(character, unloaded, extras),
        (Edition::SR5, Target::Sr5) => sr5::file(character, unloaded, extras),
        (Edition::SR6, Target::SixthWorld) => genesis::file(character, extras, false),
        (Edition::SR6, Target::SixthFoundry) => eden::file(character, extras),
        (Edition::SR6, Target::SixthGerman) => genesis::file(character, extras, true),
        _ => Err(say!(
            "This virtual tabletop has no import for characters of this edition"
        )),
    }
}

/// "Fire resistance" -> "Fire Resistance".
fn title_case(text: &str) -> String {
    let words = text.split(' ').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().map(|c| c.to_uppercase().to_string());
        first.unwrap_or_default() + letters.as_str()
    });
    words.collect::<Vec<_>>().join(" ")
}

/// A text that begins no tag. The importers put many of them into pages as they are, and a file
/// may be someone else's. Others show them as plain text, so entities would be seen there.
fn harmless(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        out.push(c);
        let tag = |next: &char| next.is_alphabetic() || matches!(next, '/' | '!' | '?');
        if c == '<' && letters.peek().is_some_and(tag) {
            out.push(' ');
        }
    }
    out
}

/// The same for all texts within.
fn disarm(value: &mut Value) {
    match value {
        Value::String(text) => *text = harmless(text),
        Value::Array(all) => all.iter_mut().for_each(disarm),
        Value::Object(all) => all.values_mut().for_each(disarm),
        _ => {}
    }
}

/// An entry of a list in the file. Every value in it is a text, a list or nothing.
#[derive(Default)]
struct Entry(Map<String, Value>);

impl Entry {
    /// Nothing if it is empty: the importers show an empty text as it is.
    fn set(&mut self, field: &str, value: impl ToString) -> &mut Self {
        let text = harmless(&value.to_string());
        let value = if text.is_empty() {
            Value::Null
        } else {
            Value::String(text)
        };
        self.0.insert(field.to_string(), value);
        self
    }

    /// A text that has to be there.
    fn text(&mut self, field: &str, value: impl ToString) -> &mut Self {
        let text = harmless(&value.to_string());
        self.0.insert(field.to_string(), Value::String(text));
        self
    }

    fn flag(&mut self, field: &str, value: bool) -> &mut Self {
        self.text(field, if value { "True" } else { "False" })
    }

    /// In the language of the program and in English, which are the same here.
    fn both(&mut self, field: &str, value: impl ToString) -> &mut Self {
        let value = value.to_string();
        self.set(field, &value)
            .set(&format!("{field}_english"), value)
    }

    fn list(&mut self, field: &str, one: &str, entries: Vec<Entry>) -> &mut Self {
        self.0.insert(field.to_string(), list(one, entries));
        self
    }

    fn done(self) -> Value {
        Value::Object(self.0)
    }
}

/// A list the way it looks after XML was made into JSON: nothing, one entry, or many.
fn list(one: &str, entries: Vec<Entry>) -> Value {
    let mut entries: Vec<Value> = entries.into_iter().map(Entry::done).collect();
    let entries = match entries.len() {
        0 => return Value::Null,
        1 => entries.remove(0),
        _ => Value::Array(entries),
    };
    Value::Object(Map::from_iter([(one.to_string(), entries)]))
}
