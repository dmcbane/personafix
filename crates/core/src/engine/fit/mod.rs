//! Whether what is fitted in an item has room there. Items that aren't fitted (a character's own
//! list) always have room.

pub mod capacity;
pub mod vehicles;
pub mod weapons;

use crate::model::said::Said;
use crate::model::{
    edition::Edition,
    items::OwnedItem,
    rule_table::{Rule, Rules},
};

/// What doesn't fit in these items or in anything within them, worded for display.
pub fn problems<'a>(items: &[OwnedItem], rules: impl Into<Rules<'a>>) -> Vec<Said> {
    let rules = rules.into();
    let edition = rules.edition;
    if edition == Edition::SR6 {
        let found = super::sr6_gear::fit::problems(items);
        return found.into_iter().map(Said::untranslated).collect();
    }
    if !rules.on(Rule::EnforceCapacity) {
        return vec![];
    }
    let mut out = vec![];
    for item in items {
        match item.kind.as_str() {
            "weapons/weapons" => out.extend(weapons::problems(item, edition)),
            "vehicles/vehicles" | "vehicles/weaponmounts" => {
                out.extend(vehicles::problems(item, edition));
            }
            _ => out.extend(capacity::problem(item, rules)),
        }
        out.extend(problems(&item.children, rules));
    }
    out
}
