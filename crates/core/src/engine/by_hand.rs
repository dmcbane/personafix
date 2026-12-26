//! What a player writes about one thing they own.

use serde_json::json;

use super::{sheet, sr6_gear::bonuses::Bonuses};
use crate::model::{
    character::CharacterBase,
    edition::Edition,
    items::{OwnedItem, find_mut},
};

/// Whether a bonus written on this thing does something for the character while it is used.
pub fn bonus_counts(base: &CharacterBase, id: &str) -> bool {
    let mut base = base.clone();
    base.items.iter_mut().for_each(take_up);
    let Some(item) = find_mut(&mut base.items, id) else {
        return false;
    };
    item.by_hand.bonus = json!({});
    match base.edition {
        Edition::SR6 => Bonuses::of(&base.items).uses(id),
        _ => sheet::counts_by_hand(&base, id),
    }
}

fn take_up(item: &mut OwnedItem) {
    (item.equipped, item.active, item.bonded) = (true, true, true);
    item.stored.clear();
    item.children.iter_mut().for_each(take_up);
}
