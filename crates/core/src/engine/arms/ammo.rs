//! Ammunition: how much a weapon holds, and what can be put in it.

use serde_json::Value;

use super::{Ammunition, Facts};
use crate::model::{edition::Edition, items::OwnedItem};

/// Changes every number of rounds in a text such as `2x50(d) or belt`.
pub fn scale(text: &str, change: impl Fn(i32) -> i32) -> String {
    let word = |word: &str| {
        let (count, how) = word.split_at(word.find('(').unwrap_or(word.len()));
        let (times, count) = match count.split_once('x') {
            Some((times, count)) => (format!("{times}x"), count),
            None => (String::new(), count),
        };
        match count.parse() {
            Ok(rounds) => format!("{times}{}{how}", change(rounds)),
            Err(_) => word.to_string(),
        }
    };
    let part = |part: &str| part.split('/').map(word).collect::<Vec<_>>().join("/");
    text.split(' ').map(part).collect::<Vec<_>>().join(" ")
}

/// Kinds of launcher in SR4, and what their ammunition is called.
const LAUNCHED: [(&str, &[&str]); 3] = [
    ("Grenade Launchers", &["Minigrenade:"]),
    ("Missile Launchers", &["Missile:", "Rocket:"]),
    ("Mortar Launchers", &["Mortar Round:"]),
];

/// The weapon category its ammunition is sold for.
fn category(weapon: &OwnedItem) -> &str {
    match weapon.field("ammocategory") {
        "" => weapon.field("category"),
        category => category,
    }
}

fn flechette(weapon: &OwnedItem) -> bool {
    weapon.field("damage").contains("(f)")
}

fn fits(gear: &OwnedItem, weapon: &OwnedItem, edition: Edition, facts: &Facts) -> bool {
    let category = category(weapon);
    // Without a choice it's for any weapon.
    let sold_for = gear.choice == category || gear.choice.is_empty();
    if edition == Edition::SR4 {
        if let Some((_, names)) = LAUNCHED.iter().find(|(c, _)| *c == category) {
            return names.iter().any(|n| gear.name.starts_with(n));
        }
        // Grenades and spare clips are in the same category.
        let rounds = gear.name.starts_with("Ammo:") || !gear.choice.is_empty();
        return gear.field("category") == "Ammunition" && rounds && sold_for;
    }
    let needs = match weapon.field("requireammo") {
        "" | "True" | "true" => match weapon.field("weapontype") {
            "" => facts
                .weapon_types
                .get(weapon.field("category"))
                .map_or("", String::as_str),
            needs => needs,
        },
        needs => needs,
    };
    let takes = gear.field("ammoforweapontype").split(',').map(str::trim);
    let has_bonus = |field: &str| gear.data.get(field).is_some_and(Value::is_object);
    !needs.is_empty()
        && takes.into_iter().any(|t| t == needs)
        && (sold_for || gear.data["ammoforweapontype"].get("@noextra").is_some())
        && (!flechette(weapon) || has_bonus("flechetteweaponbonus") || !has_bonus("weaponbonus"))
}

/// Everything carried, outside vehicles.
fn carried<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items
        .iter()
        .filter(|i| i.file() != "vehicles" && i.stored.is_empty())
    {
        if item.kind == "gear/gears" {
            out.push(item);
        }
        carried(&item.children, out);
    }
}

pub fn loadable<'a>(
    items: &'a [OwnedItem],
    weapon: &OwnedItem,
    edition: Edition,
    facts: &Facts,
) -> Vec<&'a OwnedItem> {
    let none = matches!(weapon.field("ammo"), "" | "0" | "-");
    if none || matches!(weapon.field("requireammo"), "False" | "false") {
        return vec![];
    }
    let mut all = vec![];
    carried(items, &mut all);
    all.retain(|gear| fits(gear, weapon, edition, facts));
    all
}

pub fn listed(gear: &OwnedItem) -> Ammunition {
    Ammunition {
        id: gear.id.clone(),
        label: gear.label(),
    }
}

/// What loaded ammunition does to the weapon, with that of anything fitted to it.
pub fn bonuses<'a>(
    loaded: &'a OwnedItem,
    weapon: &OwnedItem,
    edition: Edition,
) -> Vec<(&'a Value, f64)> {
    let mut out = vec![];
    for part in std::iter::once(loaded).chain(&loaded.children) {
        let special = part.data.get("flechetteweaponbonus");
        let field = match flechette(weapon) && special.is_some_and(Value::is_object) {
            true => "flechetteweaponbonus",
            false => "weaponbonus",
        };
        let Some(bonus) = part.data.get(field).filter(|b| b.is_object()) else {
            continue;
        };
        // SR4 lists weapons that fire flechettes with their bonus counted.
        let kind = bonus["damagetype"].as_str().unwrap_or_default();
        if edition == Edition::SR4 && flechette(weapon) && kind.contains("(f)") {
            continue;
        }
        out.push((bonus, f64::from(part.rating)));
    }
    out
}
