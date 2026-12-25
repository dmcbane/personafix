//! Whether what is fitted in an item has room there. Items that aren't fitted (a character's own
//! list) always have room.

pub mod capacity;
pub mod vehicles;
pub mod weapons;

use crate::model::{edition::Edition, items::OwnedItem};

/// What doesn't fit in these items or in anything within them, worded for display.
pub fn problems(items: &[OwnedItem], edition: Edition) -> Vec<String> {
    if edition == Edition::SR6 {
        return super::sr6_gear::fit::problems(items);
    }
    let mut out = vec![];
    for item in items {
        match item.kind.as_str() {
            "weapons/weapons" => out.extend(weapons::problems(item, edition)),
            "vehicles/vehicles" | "vehicles/weaponmounts" => {
                out.extend(vehicles::problems(item, edition));
            }
            _ => out.extend(capacity::problem(item, edition)),
        }
        out.extend(problems(&item.children, edition));
    }
    out
}
