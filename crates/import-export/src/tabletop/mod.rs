//! Characters for virtual tabletops, as their importers read them. What each of them reads is in
//! `docs/parity/virtual-tabletops.md`.
//!
//! These files hold what a character has and rolls, in finished numbers. The app puts
//! no text of a book into them. The notes of a character go along as they are.

mod sr5;

use personafix_core::engine::arms::WeaponStats;
use personafix_core::model::{
    character::ComputedCharacter, details::Extras, edition::Edition, said::Said,
};
use personafix_core::say;
use serde_json::{Map, Value};

/// A file, and what it leaves out.
#[derive(Debug)]
pub struct Made {
    pub text: String,
    pub notes: Vec<Said>,
}

/// `character` has its pools, weapons and devices already. `unloaded` are its weapons without any
/// ammunition in them.
pub fn file(
    character: &ComputedCharacter,
    unloaded: &[WeaponStats],
    extras: &Extras,
) -> Result<Made, Said> {
    match character.base.edition {
        Edition::SR5 => sr5::file(character, unloaded, extras),
        Edition::SR4 | Edition::SR6 => Err(say!(
            "Files for virtual tabletops can only be made of SR5 characters so far"
        )),
    }
}

/// An entry of a list in the file. Every value in it is a text, a list or nothing.
#[derive(Default)]
struct Entry(Map<String, Value>);

impl Entry {
    /// Nothing if it is empty: the importers show an empty text as it is.
    fn set(&mut self, field: &str, value: impl ToString) -> &mut Self {
        let text = value.to_string();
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
        self.0
            .insert(field.to_string(), Value::String(value.to_string()));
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
