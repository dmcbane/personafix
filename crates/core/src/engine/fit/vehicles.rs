//! Room in vehicles: modification slots and weapon mounts.

use crate::model::said::{Said, name, word};
use crate::say;
use serde_json::Value;

use crate::engine::vehicles::{MOUNT, VEHICLE, slots};
use crate::model::{
    items::OwnedItem,
    rule_table::{Rule, Rules},
};

/// What a mount or mod says about the weapons it takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Takes {
    /// Categories of weapons; empty: any.
    pub categories: Vec<String>,
    /// Weapons it takes whatever their category.
    pub names: Vec<String>,
    /// Melee weapons only if they have no reach.
    pub short: bool,
}

/// A mount is its size, with a part for each of its other options.
pub fn is_mount_option(item: &OwnedItem) -> bool {
    let category = item.field("category");
    item.kind == MOUNT && !matches!(category, "" | "Size")
}

/// None: weapons can't be fitted in it.
pub fn takes(holder: &OwnedItem) -> Option<Takes> {
    let list = |field: &str| -> Vec<String> {
        let parts = holder.field(field).split(',').map(str::trim);
        let parts = parts.filter(|p| !p.is_empty());
        parts.map(str::to_string).collect()
    };
    // The game data and saved files have different names for the same list.
    let mut categories = list("weaponmountcategories");
    if categories.is_empty() {
        categories = list("weaponcategories");
    }
    let mount = holder.kind == MOUNT && !is_mount_option(holder);
    let mod_mount = ["Weapon Mount", "Mechanical Arm"]
        .iter()
        .any(|n| holder.name.starts_with(n));
    let mod_mount = holder.kind == "vehicles/mods" && (mod_mount || !categories.is_empty());
    (mount || mod_mount).then(|| Takes {
        categories,
        names: list("allowedweapons"),
        short: holder.field("weaponfilter").contains("reach"),
    })
}

impl Takes {
    /// `weapon` is a catalogue entry.
    pub fn allows(&self, weapon: &Value) -> bool {
        let field = |name: &str| weapon.get(name).and_then(Value::as_str).unwrap_or("");
        let size = match field("sizecategory") {
            "" => field("category"),
            size => size,
        };
        let any = self.categories.is_empty() && self.names.is_empty();
        let named = self.names.iter().any(|n| n == field("name"));
        let fits = self.categories.iter().any(|c| c == size);
        let long = self.short && field("type") == "Melee" && field("reach") != "0";
        named || ((any || fits) && !long)
    }
}

fn weapons(holder: &OwnedItem, out: &mut Vec<Said>) {
    let Some(takes) = takes(holder) else { return };
    let mounted = holder
        .children
        .iter()
        .filter(|c| c.kind == "weapons/weapons");
    let mounted: Vec<_> = mounted.collect();
    if mounted.len() > 1 {
        out.push(say!(
            "{name} holds one weapon, not {number}",
            name = name(&holder.kind, &holder.name),
            number = mounted.len()
        ));
    }
    // What it was sold with is right by definition.
    for w in mounted
        .iter()
        .filter(|w| !w.included && !takes.allows(&w.data))
    {
        out.push(say!(
            "{weapon} doesn't fit in {holder}",
            weapon = name(&w.kind, &w.name),
            holder = name(&holder.kind, &holder.name)
        ));
    }
}

pub fn problems<'a>(item: &OwnedItem, rules: impl Into<Rules<'a>>) -> Vec<Said> {
    let rules = rules.into();
    let edition = rules.edition;
    let mut out = vec![];
    if item.kind != VEHICLE {
        weapons(item, &mut out);
        return out;
    }
    for m in item.children.iter().filter(|c| c.kind == "vehicles/mods") {
        weapons(m, &mut out);
    }
    match slots(item, edition) {
        Err(problem) => out.push(say!(
            "can't work out the slots of {name}: {problem}",
            name = name(&item.kind, &item.name),
            problem
        )),
        Ok(all) => out.extend(
            all.iter()
                .filter(|s| s.used > s.total && !rules.on(Rule::Overmodify))
                .map(|s| {
                    let (name, used) = (name(&item.kind, &item.name), s.used.to_string());
                    let total = s.total.to_string();
                    match s.name.as_str() {
                        "" => say!(
                            "{name} has {total} slots, but its mods take {used}",
                            name,
                            total,
                            used
                        ),
                        kind => say!(
                            "{name} has {total} {kind} slots, but its mods take {used}",
                            name,
                            total,
                            kind = word(kind),
                            used
                        ),
                    }
                }),
        ),
    }
    out
}
