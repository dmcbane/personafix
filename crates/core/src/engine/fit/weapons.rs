//! Room on weapons: accessory mounts, and SR4 modification slots.

use crate::model::said::{Arg, Joint, Said, list, name, word};
use crate::say;
use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::engine::{
    expr,
    requirements::{Facts, Owned, check, details_match},
};
use crate::model::{
    edition::Edition,
    items::OwnedItem,
    rule_table::{Rule, Rules},
};

/// Modification slots of every SR4 weapon, and what a weapon fitted below it takes.
const SLOTS: f64 = 6.0;
const UNDERBARREL_SLOTS: f64 = 3.0;

fn no(item: &OwnedItem, field: &str) -> bool {
    item.field(field).eq_ignore_ascii_case("false")
}

/// Mounts a part can go on, from "Top/Under". None: it takes none.
fn choices(part: &OwnedItem, field: &str) -> Option<Vec<String>> {
    let all: Vec<_> = part.field(field).split('/').map(str::trim).collect();
    let free = all.iter().any(|m| matches!(*m, "" | "None" | "Internal"));
    (!free).then(|| all.into_iter().map(str::to_string).collect())
}

/// Mounts of the weapon, with those its accessories add.
fn mounts(weapon: &OwnedItem) -> Vec<&str> {
    let listed = match weapon.data.pointer("/accessorymounts/mount") {
        Some(Value::Array(all)) => all.iter().filter_map(Value::as_str).collect(),
        Some(one) => one.as_str().into_iter().collect(),
        None => vec![],
    };
    let parts = weapon.children.iter().filter(|p| p.equipped);
    let added = parts.map(|p| p.field("addmount"));
    let all = listed.into_iter().chain(added);
    all.filter(|m| !m.is_empty()).collect()
}

/// A part that needs a mount, or one of its two.
struct Need<'a> {
    part: &'a OwnedItem,
    choices: Vec<String>,
}

fn needs(weapon: &OwnedItem) -> Vec<Need<'_>> {
    let fitted = |p: &&OwnedItem| {
        p.equipped
            && match p.kind.as_str() {
                "weapons/accessories" => true,
                "weapons/weapons" => !p.included,
                _ => false,
            }
    };
    let parts = weapon.children.iter().filter(fitted);
    let mut out: Vec<_> = parts
        .flat_map(|part| ["mount", "extramount"].map(|field| (part, choices(part, field))))
        .filter_map(|(part, choices)| choices.map(|choices| Need { part, choices }))
        .collect();
    // What it was made with has its place already.
    out.sort_by_key(|n| !n.part.included);
    out
}

/// Finds a mount for this need, moving others to another of theirs if that helps.
fn place(
    at: usize,
    needs: &[Need],
    mounts: &[&str],
    taken: &mut [Option<usize>],
    tried: &mut [bool],
) -> bool {
    for (i, mount) in mounts.iter().enumerate() {
        if tried[i] || !needs[at].choices.iter().any(|c| c == mount) {
            continue;
        }
        tried[i] = true;
        let free = match taken[i] {
            None => true,
            Some(other) => place(other, needs, mounts, taken, tried),
        };
        if free {
            taken[i] = Some(at);
            return true;
        }
    }
    false
}

/// The mounts each part can still go on, for choosing one: those that leave room for the rest.
pub fn open_mounts(weapon: &OwnedItem, part: &OwnedItem) -> Vec<String> {
    let Some(all) = choices(part, "mount") else {
        return vec![];
    };
    let mut with = weapon.clone();
    with.children.push(part.clone());
    let before = unplaced(weapon).len();
    let mut open = all;
    open.retain(|mount| {
        if let Some(Value::Object(data)) = with.children.last_mut().map(|p| &mut p.data) {
            data.insert("mount".to_string(), mount.clone().into());
        }
        unplaced(&with).len() <= before
    });
    open
}

fn of(item: &OwnedItem) -> Arg {
    name(&item.kind, &item.name)
}

/// Parts there is no mount for, with the mounts they could go on.
fn unplaced(weapon: &OwnedItem) -> Vec<(Arg, Arg)> {
    let (mounts, needs) = (mounts(weapon), needs(weapon));
    let mut taken = vec![None; mounts.len()];
    let mut out = vec![];
    for (at, need) in needs.iter().enumerate() {
        let mut tried = vec![false; mounts.len()];
        if !place(at, &needs, &mounts, &mut taken, &mut tried) && !need.part.included {
            out.push((
                of(need.part),
                list(need.choices.iter().map(word), Joint::Or),
            ));
        }
    }
    out
}

/// Whether an accessory is made for this weapon and goes with its others. Also gives the
/// conditions that depend on something else.
pub fn suited(weapon: &OwnedItem, part: &OwnedItem) -> (Vec<Said>, BTreeSet<String>) {
    let mut out = vec![];
    let mut rules = json!({});
    for (list, wanted) in [("required", true), ("forbidden", false)] {
        let Some(Value::Object(conditions)) = part.data.get(list) else {
            continue;
        };
        let mut others = conditions.clone();
        if let Some(filter) = others.remove("weapondetails") {
            // Its id is with the item, not always in the data.
            let mut data = weapon.data.clone();
            if let (Value::Object(data), true) = (&mut data, !weapon.catalog_id.is_empty()) {
                data.insert("id".to_string(), json!(weapon.catalog_id));
            }
            if details_match(&filter, Some(&data)) != wanted {
                out.push(say!(
                    "{part} isn't made for the {weapon}",
                    part = of(part),
                    weapon = of(weapon)
                ));
            }
        }
        rules[list] = Value::Object(others);
    }
    let others = weapon
        .children
        .iter()
        .filter(|p| p.id != part.id || p.name != part.name);
    let others = others.filter(|p| p.kind == "weapons/accessories" && p.equipped);
    let facts = Facts {
        owned: [("accessory", others.map(|p| Owned::named(&p.name)).collect())].into(),
        ..Default::default()
    };
    let found = check(&rules, "", &facts);
    let about = |reason: Said| {
        say!(
            "{part} on the {weapon}: {reason}",
            part = of(part),
            weapon = of(weapon),
            reason
        )
    };
    out.extend(found.blocked.into_iter().map(about));
    (out, found.unknown)
}

pub fn problems<'a>(weapon: &OwnedItem, rules: impl Into<Rules<'a>>) -> Vec<Said> {
    let rules = rules.into();
    let edition = rules.edition;
    let name = of(weapon);
    let mut out = vec![];
    let added = weapon.children.iter().filter(|p| !p.included && p.equipped);
    for part in added {
        let refused = match part.kind.as_str() {
            "weapons/accessories" => no(weapon, "allowaccessory"),
            "weapons/mods" => no(weapon, "allowmod"),
            _ => false,
        };
        if refused {
            out.push(say!(
                "{name} can't be fitted with {part}",
                name,
                part = of(part)
            ));
        }
    }
    let added = weapon.children.iter().filter(|p| !p.included && p.equipped);
    out.extend(added.flat_map(|part| suited(weapon, part).0));
    if out.is_empty() {
        let unplaced = unplaced(weapon).into_iter();
        out.extend(unplaced.map(|(part, choices)| {
            say!(
                "{name} has no free mount for {part}, which goes on {choices}",
                name,
                part,
                choices
            )
        }));
    }
    if edition == Edition::SR4 && !rules.on(Rule::Overmodify) {
        out.extend(slots(weapon));
    }
    out
}

/// SR4: what each part takes of the modification slots.
fn taken(weapon: &OwnedItem) -> Result<Vec<(&OwnedItem, f64)>, Said> {
    let mut out = vec![];
    for part in weapon.children.iter().filter(|p| !p.included && p.equipped) {
        let slots = match (part.kind.as_str(), part.field("slots")) {
            ("weapons/mods", "") => 0.0,
            ("weapons/mods", slots) => {
                match expr::evaluate(slots, &[("Rating", f64::from(part.rating))]) {
                    Ok(slots) => slots,
                    Err(e) => {
                        return Err(say!(
                            "{name}: {problem}",
                            name = of(part),
                            problem = e.to_string()
                        ));
                    }
                }
            }
            ("weapons/weapons", _) if part.field("cost") != "0" => UNDERBARREL_SLOTS,
            _ => 0.0,
        };
        out.push((part, slots));
    }
    Ok(out)
}

/// SR4: the mods that were put in after the slots were full, which cost twice as much (Arsenal
/// p. 129).
pub fn beyond(weapon: &OwnedItem) -> Result<Vec<&OwnedItem>, Said> {
    Ok(past(taken(weapon)?, SLOTS))
}

/// Those that end past the `most` there is, in the order they were put in.
pub fn past(parts: Vec<(&OwnedItem, f64)>, most: f64) -> Vec<&OwnedItem> {
    let mut used = 0.0;
    let late = parts.into_iter().filter(|(_, slots)| {
        used += slots.max(0.0);
        *slots > 0.0 && used > most
    });
    late.map(|(part, _)| part).collect()
}

fn slots(weapon: &OwnedItem) -> Option<Said> {
    let used: f64 = match taken(weapon) {
        Ok(parts) => parts.iter().map(|(_, slots)| slots).sum(),
        Err(problem) => return Some(problem),
    };
    (used > SLOTS).then(|| {
        say!(
            "{name} has {slots} modification slots, but its mods take {used}",
            name = of(weapon),
            slots = SLOTS.to_string(),
            used = used.to_string()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::build::BuildSettings;
    use serde_json::json;

    fn part(name: &str, mount: &str) -> OwnedItem {
        OwnedItem {
            name: name.to_string(),
            kind: "weapons/accessories".to_string(),
            data: json!({ "mount": mount }),
            ..Default::default()
        }
    }

    fn gun(mounts: &[&str], children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            name: "Gun".to_string(),
            kind: "weapons/weapons".to_string(),
            data: json!({"accessorymounts": {"mount": mounts}}),
            children,
            ..Default::default()
        }
    }

    #[test]
    fn each_mount_holds_one_accessory() {
        let scope = part("Scope", "Top");
        let light = part("Light", "Top/Under");
        let both = vec![light.clone(), scope.clone()];
        // The light makes way for the scope.
        assert!(problems(&gun(&["Top", "Under"], both.clone()), Edition::SR5).is_empty());
        let crowded = problems(&gun(&["Top"], both), Edition::SR5);
        assert_eq!(
            crowded,
            ["Gun has no free mount for Scope, which goes on Top"]
        );
        let free = vec![part("Internal", ""), part("Choice", "Side/Internal")];
        assert!(problems(&gun(&[], free), Edition::SR5).is_empty());
        let open = open_mounts(&gun(&["Top", "Under", "Side"], vec![scope]), &light);
        assert_eq!(open, ["Under"]);
    }

    #[test]
    fn some_take_two_mounts_and_some_add_one() {
        let mut big = part("Drum", "Under");
        big.data["extramount"] = json!("Side/Barrel");
        assert!(problems(&gun(&["Under", "Barrel"], vec![big.clone()]), Edition::SR5).is_empty());
        assert_eq!(
            problems(&gun(&["Under"], vec![big.clone()]), Edition::SR5).len(),
            1
        );
        let mut rail = part("Rail", "");
        rail.data["addmount"] = json!("Barrel");
        assert!(problems(&gun(&["Under"], vec![big, rail]), Edition::SR5).is_empty());
    }

    #[test]
    fn accessories_have_to_suit_the_weapon() {
        let mut clip = part("Clip", "");
        clip.data["required"] = json!({
            "weapondetails": {"ammo": {"$text": "(c)", "@operation": "contains"}},
            "oneof": {"accessory": "Smartgun"},
        });
        clip.data["forbidden"] = json!({"oneof": {"accessory": "Vintage"}});
        let mut weapon = gun(&[], vec![clip, part("Smartgun", "")]);
        weapon.data["ammo"] = json!("10(c)");
        assert!(problems(&weapon, Edition::SR5).is_empty());
        weapon.children[1].name = "Vintage".to_string();
        let said = problems(&weapon, Edition::SR5);
        assert_eq!(
            said,
            [
                "Clip on the Gun: Not allowed with Vintage",
                "Clip on the Gun: Needs Smartgun"
            ]
        );
        weapon.data["ammo"] = json!("6(cy)");
        weapon.children.pop();
        assert_eq!(
            problems(&weapon, Edition::SR5)[0],
            "Clip isn't made for the Gun"
        );
    }

    #[test]
    fn what_a_weapon_comes_with_is_never_refused() {
        let mut built_in = part("Scope", "Top");
        built_in.included = true;
        let mut closed = gun(&["Top"], vec![built_in.clone()]);
        closed.data["allowaccessory"] = json!("False");
        assert!(problems(&closed, Edition::SR5).is_empty());
        closed.children.push(part("Sling", ""));
        assert_eq!(
            problems(&closed, Edition::SR5),
            ["Gun can't be fitted with Sling"]
        );
        // It keeps its mount from others.
        let taken = gun(&["Top"], vec![part("Light", "Top"), built_in]);
        assert_eq!(problems(&taken, Edition::SR5).len(), 1);
    }

    #[test]
    fn sr4_weapons_have_six_modification_slots() {
        let of = |kind: &str, data: Value| OwnedItem {
            name: "Mod".to_string(),
            kind: kind.to_string(),
            data,
            ..Default::default()
        };
        let modding = of("weapons/mods", json!({"slots": "2"}));
        let below = of("weapons/weapons", json!({"cost": "500"}));
        let mut full = gun(&[], vec![modding.clone(), below]);
        assert!(problems(&full, Edition::SR4).is_empty());
        full.children.push(modding);
        let said = problems(&full, Edition::SR4);
        assert_eq!(said, ["Gun has 6 modification slots, but its mods take 7"]);
        assert!(problems(&full, Edition::SR5).is_empty());

        // Arsenal p. 129: with the gamemaster's leave, at twice the price.
        let mut build = BuildSettings::sr4_karma();
        build.house.rules.insert(Rule::Overmodify, 1);
        let lax = Rules::new(Edition::SR4, Some(&build));
        assert!(problems(&full, lax).is_empty());
        let late = beyond(&full).unwrap();
        assert!(late.len() == 1 && std::ptr::eq(late[0], &full.children[2]));
        full.children[0].included = true;
        assert!(problems(&full, Edition::SR4).is_empty());
    }
}
