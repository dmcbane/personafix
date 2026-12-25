//! Augmentations that do more in pairs, and modular ones that need something to plug into.

use std::collections::{BTreeSet, HashSet};

use serde_json::Value;

use crate::model::items::OwnedItem;

/// The bonus of a pair, taken from one of the two.
pub struct Pair<'a> {
    pub item: &'a OwnedItem,
    pub bonus: &'a Value,
}

/// Modular limbs and tools do nothing until they are plugged in.
pub fn unplugged(item: &OwnedItem) -> bool {
    !item.field("mountsto").is_empty()
}

fn installed<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items.iter().filter(|i| i.in_use() && i.is_ware()) {
        out.push(item);
        installed(&item.children, out);
    }
}

/// Everything installed that works, at any depth.
pub fn wares(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut out = vec![];
    for item in items.iter().filter(|i| !unplugged(i)) {
        installed(std::slice::from_ref(item), &mut out);
    }
    out
}

/// Names that go with an item, its own included unless the data says otherwise.
fn partners<'a>(item: &'a OwnedItem, list: &str) -> BTreeSet<&'a str> {
    let list = &item.data[list];
    let mut names: BTreeSet<&str> = match &list["name"] {
        Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
        one => one.as_str().into_iter().collect(),
    };
    if list["@includeself"] != "False" {
        names.insert(&item.name);
    }
    names
}

fn side(item: &OwnedItem) -> Option<bool> {
    match item.choice.as_str() {
        "Left" => Some(true),
        "Right" => Some(false),
        _ => None,
    }
}

/// One bonus for each pair. What is on a side needs one on the other side.
pub fn pairs<'a>(wares: &[&'a OwnedItem]) -> Vec<Pair<'a>> {
    let mut seen: HashSet<(BTreeSet<&str>, &str)> = HashSet::new();
    let mut out = vec![];
    for &item in wares {
        let Some(bonus @ Value::Object(_)) = item.data.get("pairbonus") else {
            continue;
        };
        let names = partners(item, "pairinclude");
        // Those made for something, such as a skill, pair up with others for the same.
        let choice = side(item).map_or(item.choice.as_str(), |_| "");
        if !seen.insert((names.clone(), choice)) {
            continue;
        }
        let fits = |other: &&&OwnedItem| {
            let own = side(other).map_or(other.choice.as_str(), |_| "");
            names.contains(other.name.as_str()) && own == choice
        };
        let group: Vec<_> = wares.iter().filter(fits).collect();
        let count = |which| group.iter().filter(|i| side(i) == which).count();
        let number = count(Some(true)).min(count(Some(false))) + count(None) / 2;
        out.extend((0..number).map(|_| Pair { item, bonus }));
    }
    out
}

/// What an item does instead of its usual bonuses while it talks to its partner.
pub fn linked<'a>(item: &'a OwnedItem, wares: &[&OwnedItem]) -> Option<&'a Value> {
    let bonus = item
        .data
        .get("wirelesspairbonus")
        .filter(|b| b.is_object())?;
    let names = partners(item, "wirelesspairinclude");
    let mut others = wares.iter().filter(|o| o.id != item.id && o.wireless);
    let with = others.any(|o| names.contains(o.name.as_str()));
    (item.wireless && with).then_some(bonus)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ware(id: &str, name: &str, choice: &str, data: Value) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: "cyberware/cyberwares".to_string(),
            name: name.to_string(),
            choice: choice.to_string(),
            data,
            ..Default::default()
        }
    }

    #[test]
    fn sides_must_match_up() {
        let arm = |id: &str, side: &str| {
            let data = json!({"pairbonus": {"x": "1"}, "pairinclude": {"name": ["Leg"]}});
            ware(id, "Arm", side, data)
        };
        let leg = |id: &str, side: &str| {
            let data = json!({"pairbonus": {"x": "1"}, "pairinclude": {"name": "Arm"}});
            ware(id, "Leg", side, data)
        };
        let count = |items: &[OwnedItem]| pairs(&wares(items)).len();
        assert_eq!(count(&[arm("a", "Left")]), 0);
        assert_eq!(count(&[arm("a", "Left"), arm("b", "Left")]), 0);
        assert_eq!(count(&[arm("a", "Left"), leg("b", "Right")]), 1);
        let four = [
            arm("a", "Left"),
            arm("b", "Right"),
            leg("c", "Left"),
            leg("d", "Right"),
        ];
        assert_eq!(count(&four), 2);
        let chip =
            |id: &str, skill: &str| ware(id, "Chip", skill, json!({"pairbonus": {"x": "1"}}));
        assert_eq!(count(&[chip("a", "Pistols"), chip("b", "Blades")]), 0);
        assert_eq!(count(&[chip("a", "Pistols"), chip("b", "Pistols")]), 1);
        let mut away = arm("b", "Right");
        away.stored = "At home".to_string();
        assert_eq!(count(&[arm("a", "Left"), away]), 0);
        let mut loose = arm("b", "Right");
        loose.data["mountsto"] = json!("elbow");
        assert_eq!(count(&[arm("a", "Left"), loose]), 0);
    }

    #[test]
    fn linked_implants_need_their_wireless() {
        let data = |other: &str| {
            json!({"wirelesspairbonus": {"@mode": "replace"},
                   "wirelesspairinclude": {"@includeself": "False", "name": other}})
        };
        let mut a = ware("a", "Wires", "", data("Enhancers"));
        let mut b = ware("b", "Enhancers", "", data("Wires"));
        assert!(linked(&a, &[&a, &b]).is_none());
        (a.wireless, b.wireless) = (true, true);
        assert!(linked(&a, &[&a, &b]).is_some());
        assert!(linked(&a, &[&a, &a.clone()]).is_none());
    }
}
