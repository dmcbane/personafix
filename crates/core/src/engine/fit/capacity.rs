//! Capacity, for everything but weapons and vehicles.

use crate::engine::expr::{self, CapacityUse, ExprError};
use crate::model::said::{Said, name};
use crate::model::{
    edition::Edition,
    items::OwnedItem,
    rule_table::{Rule, Rules},
};
use crate::say;

/// How much capacity an item has, and how much of it is taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub total: f64,
    pub used: f64,
}

fn read(item: &OwnedItem, field: &str, total: f64) -> Result<expr::Capacity, ExprError> {
    match item.field(field) {
        "" => Ok(expr::Capacity::default()),
        text => {
            // Some parts take a share of what they are fitted in.
            let vars = [("Rating", f64::from(item.rating)), ("Capacity", total)];
            expr::capacity(text, &vars)
        }
    }
}

/// SR4: room in armor that doesn't say how much it has, where each part takes its rating.
fn by_rating(armor: &OwnedItem) -> Room {
    let rating = |field| expr::evaluate(armor.field(field), &[]).unwrap_or(0.0);
    let best = rating("b").max(rating("i"));
    let parts = armor.children.iter().filter(|p| !p.included);
    Room {
        total: (best * 1.5).ceil().max(6.0),
        used: parts.map(|p| f64::from(p.rating.max(1))).sum(),
    }
}

/// None: it holds any amount, because no limit is given for it.
pub fn room<'a>(item: &OwnedItem, rules: impl Into<Rules<'a>>) -> Result<Option<Room>, ExprError> {
    let rules = rules.into();
    let armor = item.kind == "armor/armors";
    if armor && rules.edition == Edition::SR4 {
        let suit = !matches!(item.field("armorcapacity"), "" | "0");
        if !suit {
            return Ok(rules.on(Rule::ArmorRoom).then(|| by_rating(item)));
        } else if !rules.on(Rule::SuitRoom) {
            return Ok(None);
        }
    }
    let field = match item.file() {
        "armor" if !armor => "gearcapacity",
        "armor" => "armorcapacity",
        _ => "capacity",
    };
    let total = read(item, field, 0.0)?.provides;
    // "[2]" only says what it takes up itself.
    let given = item.field(field);
    if given.is_empty() || given.starts_with('[') || (armor && total == 0.0) {
        return Ok(None);
    }
    let mut used = 0.0;
    // What an item comes with has a place of its own.
    for part in item.children.iter().filter(|p| !p.included) {
        let field = if armor { "armorcapacity" } else { "capacity" };
        if let CapacityUse::Fixed(each) = read(part, field, total)?.uses {
            used += each * part.quantity;
        }
    }
    Ok(Some(Room { total, used }))
}

pub fn problem<'a>(item: &OwnedItem, rules: impl Into<Rules<'a>>) -> Option<Said> {
    if item.children.is_empty() {
        return None;
    }
    match room(item, rules) {
        Ok(Some(room)) if room.used > room.total + 1e-6 => Some(say!(
            "{name} has capacity {total}, but its parts take {used}",
            name = name(&item.kind, &item.name),
            total = room.total.to_string(),
            used = room.used.to_string()
        )),
        Ok(_) => None,
        Err(e) => Some(say!(
            "can't work out the capacity of {name}: {problem}",
            name = name(&item.kind, &item.name),
            problem = e.to_string()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(kind: &str, data: serde_json::Value, rating: i32) -> OwnedItem {
        OwnedItem {
            name: "it".to_string(),
            kind: kind.to_string(),
            rating,
            data,
            ..Default::default()
        }
    }

    #[test]
    fn parts_take_the_capacity_of_what_holds_them() {
        let mut arm = item("cyberware/cyberwares", json!({"capacity": "15"}), 0);
        let part = item(
            "cyberware/cyberwares",
            json!({"capacity": "[Rating * 2]"}),
            3,
        );
        arm.children = vec![part.clone(), part.clone()];
        let room = |i: &OwnedItem| room(i, Edition::SR5).unwrap().unwrap();
        assert_eq!(
            room(&arm),
            Room {
                total: 15.0,
                used: 12.0
            }
        );
        assert_eq!(problem(&arm, Edition::SR5), None);
        arm.children.push(part);
        assert!(problem(&arm, Edition::SR5).unwrap().contains("take 18"));
        arm.children[0].included = true;
        assert_eq!(problem(&arm, Edition::SR5), None);
        // Bulk modification makes room.
        let bulk = item("cyberware/cyberwares", json!({"capacity": "[-Rating]"}), 2);
        arm.children.push(bulk);
        assert_eq!(room(&arm).used, 10.0);
    }

    #[test]
    fn armor_counts_its_own_way() {
        let mut coat = item("armor/armors", json!({"armorcapacity": "12"}), 0);
        let gear = json!({"capacity": "4/[2]", "armorcapacity": "[13]"});
        coat.children = vec![item("gear/gears", gear, 0)];
        assert!(problem(&coat, Edition::SR5).is_some());
        assert_eq!(problem(&coat, Edition::SR4), None);
        coat.data = json!({"armorcapacity": "0"});
        assert_eq!(problem(&coat, Edition::SR5), None);
    }
}
