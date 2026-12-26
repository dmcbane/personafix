//! What a table decides for itself. Saved with the character, so it means the same on another
//! computer. Only what differs from the rulebook is written down.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::rule_table::Rule;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HouseRules {
    /// Of the set they were taken from. "": none.
    #[serde(default)]
    pub name: String,
    /// Codes of the books in use. None: all of them.
    #[serde(default)]
    pub books: Option<Vec<String>>,
    /// Numbers and yes-or-no rules that differ from the rulebook.
    #[serde(default)]
    pub rules: BTreeMap<Rule, i32>,
    /// Custom data in use, in the order in which it is applied.
    #[serde(default)]
    pub data: Vec<CustomRef>,
}

/// A folder of custom data as it was when it was chosen. Where it is differs between computers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CustomRef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// The same for the same content.
    #[serde(default)]
    pub print: String,
}

impl HouseRules {
    /// Whether the game data is another with these rules.
    pub fn changes_data(&self) -> bool {
        self.books.is_some() || !self.data.is_empty()
    }

    pub fn same_data(&self, other: &HouseRules) -> bool {
        self.books == other.books && self.data == other.data
    }

    pub fn uses_book(&self, code: &str) -> bool {
        code.is_empty()
            || self
                .books
                .as_ref()
                .is_none_or(|b| b.iter().any(|b| b == code))
    }
}
