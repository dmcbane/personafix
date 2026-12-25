//! Owned items: anything from the game data that a character has, with whatever is fitted in it.
//!
//! An item carries its own copy of the catalogue entry, so a character file works without the game
//! data and doesn't change when the data does.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OwnedItem {
    /// This item's own id, not its catalogue entry's.
    pub id: String,
    /// Catalogue kind, such as "gear/gears" or "armor/mods".
    pub kind: String,
    /// Id of the catalogue entry. Empty if it isn't known.
    #[serde(default)]
    pub catalog_id: String,
    pub name: String,
    /// 0: it has no rating.
    #[serde(default)]
    pub rating: i32,
    /// Augmentations only. None: genetic work and the like, which has no grade.
    #[serde(default)]
    pub grade: Option<Grade>,
    #[serde(default = "one")]
    pub quantity: f64,
    /// What the player picked for it, such as an attribute.
    #[serde(default)]
    pub choice: String,
    /// Came with the item it is in, or with another one. Costs nothing.
    #[serde(default)]
    pub included: bool,
    #[serde(default = "yes")]
    pub equipped: bool,
    #[serde(default)]
    pub wireless: bool,
    /// Foci only work once bonded.
    #[serde(default)]
    pub bonded: bool,
    /// Weapons only: id of the ammunition in it, which is an item of its own. "": plain rounds.
    #[serde(default)]
    pub loaded: String,
    /// SR5: whether Prototype Transhuman's free Essence covers it. None: if there is any left.
    #[serde(default)]
    pub prototype: Option<bool>,
    /// Bought at 10% off.
    #[serde(default)]
    pub discounted: bool,
    /// The catalogue entry, as in `catalog.data_json`.
    #[ts(type = "Record<string, unknown>")]
    pub data: Value,
    /// What is fitted or carried in it.
    #[serde(default)]
    pub children: Vec<OwnedItem>,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

impl Default for OwnedItem {
    fn default() -> Self {
        OwnedItem {
            id: String::new(),
            kind: String::new(),
            catalog_id: String::new(),
            name: String::new(),
            rating: 0,
            grade: None,
            quantity: 1.0,
            choice: String::new(),
            included: false,
            equipped: true,
            wireless: false,
            bonded: false,
            loaded: String::new(),
            prototype: None,
            discounted: false,
            data: Value::Null,
            children: vec![],
        }
    }
}

/// The item with this id, at any depth.
pub fn find_mut<'a>(items: &'a mut [OwnedItem], id: &str) -> Option<&'a mut OwnedItem> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let Some(found) = find_mut(&mut item.children, id) {
            return Some(found);
        }
    }
    None
}

/// Takes the item with this id out, from any depth.
pub fn take(items: &mut Vec<OwnedItem>, id: &str) -> Option<OwnedItem> {
    if let Some(at) = items.iter().position(|i| i.id == id) {
        return Some(items.remove(at));
    }
    items.iter_mut().find_map(|i| take(&mut i.children, id))
}

impl OwnedItem {
    /// Text of a field of the catalogue entry; "" if it has none.
    pub fn field(&self, name: &str) -> &str {
        match self.data.get(name) {
            Some(Value::String(s)) => s.trim(),
            Some(node) => node.get("$text").and_then(Value::as_str).unwrap_or(""),
            None => "",
        }
    }

    /// The data file it comes from: "gear", "cyberware"…
    pub fn file(&self) -> &str {
        self.kind.split('/').next().unwrap_or("")
    }

    pub fn is_ware(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "cyberware/cyberwares" | "bioware/biowares"
        )
    }

    /// Name for lists: with its rating, choice and quantity.
    pub fn label(&self) -> String {
        let mut out = self.name.clone();
        if self.rating > 0 {
            out.push_str(&format!(" {}", self.rating));
        }
        if !self.choice.is_empty() {
            out.push_str(&format!(" ({})", self.choice));
        }
        if self.quantity != 1.0 {
            out.push_str(&format!(" ×{}", self.quantity));
        }
        out
    }
}

/// A grade of augmentation, with the figures it had in the game data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Grade {
    pub name: String,
    /// Multiplies the price.
    pub cost: f64,
    /// Multiplies the Essence cost.
    pub essence: f64,
}

/// Grades by data file ("cyberware" or "bioware") and name.
pub type Grades = BTreeMap<(String, String), Grade>;
