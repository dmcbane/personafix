//! Owned items: anything from the game data that a character has, with whatever is fitted in it.
//!
//! An item carries its own copy of the catalogue entry, so a character file works without the game
//! data and doesn't change when the data does.

use crate::model::said::{IntoArg, Joint, Said, list, name};
use crate::say;
use std::borrow::Cow;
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
    /// SR6: rounds of that in the magazine.
    #[serde(default)]
    pub rounds: i32,
    /// In effect now: a drug that was taken, or the device the Matrix is used with.
    #[serde(default)]
    pub active: bool,
    /// Where it was left behind. "": the character has it along. What isn't there does nothing.
    #[serde(default)]
    pub stored: String,
    /// SR5 cyberdecks: which value of the attribute array goes to Attack, Sleaze, Data Processing
    /// and Firewall, counted from 0. Empty: in the order listed.
    #[serde(default)]
    pub array: Vec<usize>,
    /// SR5: the Matrix attribute an Overclocker pushed, such as "Attack".
    #[serde(default)]
    pub overclocked: String,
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
    #[serde(default, skip_serializing_if = "ByHand::is_empty")]
    #[ts(optional, as = "Option<ByHand>")]
    pub by_hand: ByHand,
}

/// What the player wrote about this one thing, whatever the game data says.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ByHand {
    /// "": it has none of its own.
    pub name: String,
    pub notes: String,
    /// Instead of the game data's, before its grade and parts are counted. None: as there.
    pub price: Option<u32>,
    /// What it does besides: a `bonus` as in the game data, or `effects` for SR6.
    #[ts(type = "unknown")]
    pub bonus: Value,
}

impl ByHand {
    pub fn is_empty(&self) -> bool {
        *self == ByHand::default()
    }
}

/// The kind of bonuses that a player gives a character by hand, which aren't a thing at all.
pub const MADE_UP: &str = "custom/bonuses";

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
            rounds: 0,
            active: false,
            stored: String::new(),
            array: vec![],
            overclocked: String::new(),
            prototype: None,
            discounted: false,
            data: Value::Null,
            children: vec![],
            by_hand: ByHand::default(),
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

/// The same, to look at.
pub fn find<'a>(items: &'a [OwnedItem], id: &str) -> Option<&'a OwnedItem> {
    let within = |item: &'a OwnedItem| match item.id == id {
        true => Some(item),
        false => find(&item.children, id),
    };
    items.iter().find_map(within)
}

/// Takes the item with this id out, from any depth.
pub fn take(items: &mut Vec<OwnedItem>, id: &str) -> Option<OwnedItem> {
    if let Some(at) = items.iter().position(|i| i.id == id) {
        return Some(items.remove(at));
    }
    items.iter_mut().find_map(|i| take(&mut i.children, id))
}

/// Puts an item in another one, or on its own. If it can't be, it stays where it is.
pub fn move_to(items: &mut Vec<OwnedItem>, id: &str, parent: &Option<String>) -> Result<(), Said> {
    let gone = || say!("isn't there");
    let item = find_mut(items, id).ok_or_else(gone)?;
    if let Some(parent) = parent {
        if item.id == *parent || find_mut(&mut item.children, parent).is_some() {
            return Err(say!("can't go in itself"));
        }
        find_mut(items, parent).ok_or_else(|| say!("where it would go isn't there"))?;
    }
    let item = take(items, id).ok_or_else(gone)?;
    match parent.as_ref().and_then(|p| find_mut(items, p)) {
        Some(parent) => parent.children.push(item),
        None => items.push(item),
    }
    Ok(())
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

    /// What the player calls it.
    pub fn called(&self) -> &str {
        match self.by_hand.name.as_str() {
            "" => &self.name,
            own => own,
        }
    }

    /// With what the rules call it.
    pub fn title(&self) -> String {
        match self.by_hand.name.as_str() {
            "" => self.name.clone(),
            own => format!("{own} ({})", self.name),
        }
    }

    /// The price as written, which can be a formula.
    pub fn cost(&self) -> Cow<'_, str> {
        match self.by_hand.price {
            Some(price) => Cow::Owned(price.to_string()),
            None => Cow::Borrowed(self.field("cost")),
        }
    }

    /// The data file it comes from: "gear", "cyberware"…
    pub fn file(&self) -> &str {
        self.kind.split('/').next().unwrap_or("")
    }

    /// Along with the character and in use.
    pub fn in_use(&self) -> bool {
        self.equipped && self.stored.is_empty()
    }

    pub fn is_ware(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "cyberware/cyberwares" | "bioware/biowares"
        )
    }

    /// Name for lists: with its rating, choice and quantity.
    pub fn label(&self) -> String {
        let mut out = self.title();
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

    /// The label, for a sentence that is translated.
    pub fn said(&self) -> Said {
        let mut parts = vec![name(&self.kind, &self.name)];
        if !self.by_hand.name.is_empty() {
            parts = vec![self.title().into_arg()];
        }
        if self.rating > 0 {
            parts.push(self.rating.into_arg());
        }
        if !self.choice.is_empty() {
            parts.push(format!("({})", self.choice).into_arg());
        }
        if self.quantity != 1.0 {
            parts.push(format!("×{}", self.quantity).into_arg());
        }
        say!("{label}", label = list(parts, Joint::Space))
    }
}

/// A grade of augmentation, with the figures it had in the game data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Grade {
    pub name: String,
    /// Multiplies the price.
    pub cost: f64,
    /// Multiplies the Essence cost.
    pub essence: f64,
    /// Added to the availability.
    #[serde(default)]
    pub avail: i32,
    /// What it does to whoever has something of it, as in the game data.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    #[ts(type = "unknown")]
    pub bonus: Value,
}

/// Grades by data file ("cyberware" or "bioware") and name.
pub type Grades = BTreeMap<(String, String), Grade>;
