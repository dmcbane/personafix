//! Belongings with everything fitted in them, for a Chummer5a file.

use std::collections::BTreeMap;

use personafix_core::engine::{
    magic::{SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
};
use personafix_core::model::{
    condition::Condition,
    details::Extras,
    edition::Edition,
    items::{MADE_UP, OwnedItem},
};
use serde_json::{Map, Value, json};

use super::magic::element;
use super::people::uuid_of;
use super::sr5::flag;
use super::{kept, sr4_things};
use crate::error::{ImportError, ImportResult};
use crate::items::{LISTS, OWN_NAMES, loaded};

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
const ELSEWHERE: [&str; 9] = [
    "martialarts",
    "martialartmaneuvers",
    "metamagics",
    "arts",
    "enhancements",
    "critterpowers",
    "aiprograms",
    "mentorspirits",
    "drugs",
];
/// Kinds those writers put in no list, or under another name.
const NOT_LISTED: [&str; 7] = [TRADITION, SPIRIT, STREAM, PARAGON, SPRITE, ECHO, MADE_UP];

/// What the entries need to know beside the items.
pub(super) struct Things<'a> {
    pub edition: Edition,
    pub damage: &'a Condition,
    pub extras: &'a Extras,
}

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
fn entry(item: &OwnedItem, things: &Things) -> ImportResult<Value> {
    let sr4 = things.edition == Edition::SR4;
    let mut out = match &item.data {
        Value::Object(data) => data.clone(),
        _ => Map::new(),
    };
    for (list, ..) in LISTS {
        out.remove(list);
    }
    // Entries of the catalogue have it by another name.
    let of_a_file = out.contains_key("guid");
    let id = if of_a_file { None } else { out.remove("id") };
    let id = id.and_then(|id| Some(id.as_str()?.to_string()));
    let id = id.unwrap_or_default();
    let mut set = |field: &str, value: &str| {
        out.insert(field.to_string(), json!(value));
    };
    let source = match item.catalog_id.as_str() {
        "" => &id,
        known => known,
    };
    set("sourceid", source);
    set("guid", &uuid_of(&item.id));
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
    let called = OWN_NAMES.iter().find(|(kind, _)| *kind == item.kind);
    if let Some((_, field)) = called.filter(|_| !item.by_hand.name.is_empty()) {
        set(field, &item.by_hand.name);
    }
    if let Some(price) = item.by_hand.price {
        set("cost", &price.to_string());
    }
    if item.kind != "lifestyles/lifestyles" || !item.by_hand.notes.is_empty() {
        out.insert("notes".to_string(), kept::note_of(things.extras, item));
    }
    let mut set = |field: &str, value: &str| {
        out.insert(field.to_string(), json!(value));
    };
    let hurt = [
        ("physicalcmfilled", &things.damage.vehicles),
        ("matrixcmfilled", &things.damage.matrix),
    ];
    for (field, boxes) in hurt {
        if let Some(boxes) = boxes.get(&item.id) {
            set(field, &boxes.to_string());
        }
    }
    // What the file said is in the condition since then.
    if out.contains_key("matrixcmfilled") && !things.damage.matrix.contains_key(&item.id) {
        out.insert("matrixcmfilled".to_string(), json!("0"));
    }
    // An imported weapon has its clips, with the shots left in them.
    if loaded(&item.data) != item.loaded {
        out.remove("clips");
        out.remove("ammoloaded");
        let id = uuid_of(&item.loaded);
        if sr4 && !item.loaded.is_empty() {
            out.insert("ammoloaded".to_string(), json!(id));
        } else if !item.loaded.is_empty() {
            out.insert("activeammoslot".to_string(), json!("1"));
            let clips = json!({"clip": {"id": id, "count": "0"}});
            out.insert("clips".to_string(), clips);
        }
    }
    if !item.included {
        out.remove("parentid");
    }
    if sr4 {
        sr4_things::settle(item, &mut out);
    }
    let inside = lists(&item.children, Some(item), things)?;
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
    things: &Things,
) -> ImportResult<BTreeMap<&'static str, Value>> {
    let mut out: BTreeMap<&str, BTreeMap<&str, Vec<Value>>> = BTreeMap::new();
    for item in items {
        if things.edition == Edition::SR4 && item.kind == "lifestyles/qualities" {
            continue; // Named in the lifestyle itself.
        }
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
        list.entry(one).or_default().push(entry(item, things)?);
    }
    let out = out.into_iter();
    Ok(out.map(|(list, all)| (list, json!(all))).collect())
}

/// `more` is what goes at the end of each list, from characters of older versions.
pub(super) fn xml(
    items: &[OwnedItem],
    things: &Things,
    more: &BTreeMap<&str, String>,
) -> ImportResult<String> {
    let mut all = lists(items, None, things)?;
    let sr4 = things.edition == Edition::SR4;
    let mut out = String::new();
    for list in LISTED {
        let entries = all.remove(list).unwrap_or_else(|| json!({}));
        let entries: ImportResult<String> = each(&entries)
            .map(|(name, one)| {
                let one = match sr4 {
                    true => &sr4_things::complete(name, one.clone())?,
                    false => one,
                };
                Ok(format!("    {}\n", element(name, one)?))
            })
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

/// Entries for a list of gear.
pub(super) fn gears(items: &[OwnedItem], things: &Things) -> ImportResult<Value> {
    let mut all = lists(items, None, things)?;
    let mut gears = all.remove("gears").unwrap_or_default();
    if things.edition == Edition::SR4 {
        for one in gears["gear"].as_array_mut().into_iter().flatten() {
            *one = sr4_things::complete("gear", one.take())?;
        }
    }
    Ok(gears)
}

fn each(entries: &Value) -> impl Iterator<Item = (&str, &Value)> {
    let fields = entries.as_object().into_iter().flatten();
    fields.flat_map(|(name, all)| {
        let all = all.as_array().into_iter().flatten();
        all.map(move |one| (name.as_str(), one))
    })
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
        let things = Things {
            edition: Edition::SR5,
            damage: &Condition::default(),
            extras: &Extras::default(),
        };
        let written = |gun: &OwnedItem| entry(gun, &things).unwrap();
        assert_eq!(written(&gun)["clips"], clips);
        gun.loaded = "4c33f53e-2357-4c55-a283-4a53a069e032".to_string();
        assert_eq!(loaded(&written(&gun)), gun.loaded);
        gun.loaded.clear();
        assert_eq!(loaded(&written(&gun)), "");
    }
}
