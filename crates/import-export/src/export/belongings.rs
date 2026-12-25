//! Belongings with everything fitted in them, for a Chummer5a file.

use std::collections::BTreeMap;

use personafix_core::engine::{
    effects::CUSTOM,
    magic::{SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
};
use personafix_core::model::{condition::Condition, items::OwnedItem};
use serde_json::{Map, Value, json};

use super::magic::element;
use super::sr5::flag;
use crate::error::{ImportError, ImportResult};
use crate::items::{LISTS, loaded};

/// Lists of the character itself. The other kinds of item are written elsewhere.
const LISTED: [&str; 6] = [
    "cyberwares",
    "gears",
    "armors",
    "weapons",
    "vehicles",
    "lifestyles",
];

/// Lists the other writers of this folder fill.
const ELSEWHERE: [&str; 7] = [
    "martialarts",
    "metamagics",
    "arts",
    "enhancements",
    "critterpowers",
    "mentorspirits",
    "drugs",
];
/// Kinds those writers put in no list, or under another name.
const NOT_LISTED: [&str; 7] = [
    TRADITION,
    SPIRIT,
    STREAM,
    PARAGON,
    SPRITE,
    ECHO,
    "custom/bonuses",
];

/// Where a thing goes: the list and the element. `inside` is the kind of what it is fitted in.
fn place(kind: &str, inside: Option<&str>) -> Option<(&'static str, &'static str)> {
    let same = inside == Some(kind);
    match kind {
        "bioware/biowares" => return place("cyberware/cyberwares", inside.map(|_| kind)),
        "weapons/weapons" if same => return Some(("underbarrel", "weapon")),
        "vehicles/weaponmounts" if same => {
            return Some(("weaponmountoptions", "weaponmountoption"));
        }
        _ => {}
    }
    let fitted_ware = matches!(inside, Some("cyberware/cyberwares" | "bioware/biowares"));
    let nested = same || (kind == "cyberware/cyberwares" && fitted_ware);
    let mut lists = LISTS.iter().filter(|(.., of)| *of == kind);
    let found = lists.find(|(list, ..)| (*list == "children") == nested);
    found.map(|(list, element, _)| (*list, *element))
}

/// An item's entry: its game data, with what the character did with it.
fn entry(item: &OwnedItem, damage: &Condition) -> ImportResult<Value> {
    let mut out = match &item.data {
        Value::Object(data) => data.clone(),
        _ => Map::new(),
    };
    for (list, ..) in LISTS {
        out.remove(list);
    }
    // Entries of the catalogue have it by another name.
    let id = out.remove("id");
    let id = id
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let mut set = |field: &str, value: &str| {
        out.insert(field.to_string(), json!(value));
    };
    let source = match item.catalog_id.as_str() {
        "" => &id,
        known => known,
    };
    set("sourceid", source);
    set("guid", &item.id);
    set("name", &item.name);
    set("rating", &item.rating.to_string());
    set("qty", &item.quantity.to_string());
    set("extra", &item.choice);
    set("included", flag(item.included));
    set("includedinparent", flag(item.included));
    set("equipped", flag(item.equipped));
    set("installed", flag(item.equipped));
    set("wirelesson", flag(item.wireless));
    set("bonded", flag(item.bonded));
    set("active", flag(item.active));
    set("discountedcost", flag(item.discounted));
    let overclocked = match item.overclocked.as_str() {
        "" => "None",
        attribute => attribute,
    };
    set("overclocked", overclocked);
    if let Some(prototype) = item.prototype {
        set("prototypetranshuman", flag(prototype));
    }
    if item.is_ware() {
        set("grade", item.grade.as_ref().map_or("None", |g| &g.name));
        let kind = match item.kind.as_str() {
            "bioware/biowares" => "Bioware",
            _ => "Cyberware",
        };
        set("improvementsource", kind);
    }
    let hurt = [
        ("physicalcmfilled", &damage.vehicles),
        ("matrixcmfilled", &damage.matrix),
    ];
    for (field, boxes) in hurt {
        if let Some(boxes) = boxes.get(&item.id) {
            set(field, &boxes.to_string());
        }
    }
    // An imported weapon has its clips, with the shots left in them.
    if loaded(&item.data) != item.loaded {
        out.remove("clips");
        out.remove("ammoloaded");
        if !item.loaded.is_empty() {
            out.insert("activeammoslot".to_string(), json!("1"));
            let clips = json!({"clip": {"id": item.loaded, "count": "0"}});
            out.insert("clips".to_string(), clips);
        }
    }
    if !item.included {
        out.remove("parentid");
    }
    let inside = lists(&item.children, Some(item), damage)?;
    out.extend(
        inside
            .into_iter()
            .map(|(list, all)| (list.to_string(), all)),
    );
    Ok(Value::Object(out))
}

fn lists(
    items: &[OwnedItem],
    inside: Option<&OwnedItem>,
    damage: &Condition,
) -> ImportResult<BTreeMap<&'static str, Value>> {
    let mut out: BTreeMap<&str, BTreeMap<&str, Vec<Value>>> = BTreeMap::new();
    for item in items {
        let Some((list, one)) = place(&item.kind, inside.map(|i| i.kind.as_str())) else {
            if inside.is_none() && NOT_LISTED.contains(&item.kind.as_str()) {
                continue;
            }
            let place = inside.map_or("a Chummer file", |i| &i.name);
            return Err(ImportError::Invalid(format!(
                "{} ({}) has no place in {place}",
                item.name, item.kind
            )));
        };
        if inside.is_none() && ELSEWHERE.contains(&list) {
            continue;
        }
        let list = out.entry(list).or_default();
        list.entry(one).or_default().push(entry(item, damage)?);
    }
    let out = out.into_iter();
    Ok(out.map(|(list, all)| (list, json!(all))).collect())
}

/// `more` is what goes at the end of each list, from characters of older versions.
pub(super) fn xml(
    items: &[OwnedItem],
    damage: &Condition,
    more: &BTreeMap<&str, String>,
) -> ImportResult<String> {
    let mut all = lists(items, None, damage)?;
    let mut out = String::new();
    for list in LISTED {
        let entries = all.remove(list).unwrap_or_else(|| json!({}));
        let entries: ImportResult<String> = each(&entries)
            .map(|(name, one)| Ok(format!("    {}\n", element(name, one)?)))
            .collect();
        let more = more.get(list).map_or("", String::as_str);
        out += &format!("  <{list}>\n{}{more}  </{list}>\n", entries?);
    }
    if let Some(list) = all.keys().next() {
        let message = format!("a character has no {list} of its own in a Chummer file");
        return Err(ImportError::Invalid(message));
    }
    Ok(out)
}

fn each(entries: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let fields = entries.as_object().into_iter().flatten();
    fields.flat_map(|(name, all)| {
        let all = all.as_array().into_iter().flatten();
        all.map(move |one| (name.as_str(), one))
    })
}

/// Bonuses the player made up.
pub(super) fn custom(items: &[OwnedItem]) -> ImportResult<String> {
    let made_up = |i: &&OwnedItem| i.data["bonus"]["@unique"] == CUSTOM;
    let one = |i: &OwnedItem| {
        let bonus = &i.data["bonus"]["specificattribute"];
        element(
            "improvement",
            &json!({
                "improvedname": bonus["name"], "aug": bonus["val"], "min": bonus["min"],
                "max": bonus["max"], "augmax": bonus["aug"], "val": "0", "rating": "1",
                "improvementttype": "Attribute", "improvementsource": "Custom",
                "custom": "True", "customname": i.name, "enabled": flag(i.equipped),
            }),
        )
    };
    items.iter().filter(made_up).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_are_kept_until_something_else_is_loaded() {
        let clips = json!({"clip": {"id": "apds", "count": "7"}});
        let mut gun = OwnedItem {
            kind: "weapons/weapons".to_string(),
            loaded: "apds".to_string(),
            data: json!({"clips": clips, "activeammoslot": "1"}),
            ..Default::default()
        };
        let written = |gun: &OwnedItem| entry(gun, &Condition::default()).unwrap();
        assert_eq!(written(&gun)["clips"], clips);
        gun.loaded = "gel".to_string();
        assert_eq!(loaded(&written(&gun)), "gel");
        gun.loaded.clear();
        assert_eq!(loaded(&written(&gun)), "");
    }
}
