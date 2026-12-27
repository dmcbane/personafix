//! What armor adds to the Defense Rating. p. 265-267.

use std::collections::BTreeMap;

use super::{
    bonuses::{ARMOR, Bonuses},
    data::{number, rules},
};
use crate::model::said::Said;

/// Of armor worn in the same place, only the best counts; helmets and shields add to it.
pub fn rating(bonuses: &Bonuses, notes: &mut Vec<Said>) -> i32 {
    let mut places: BTreeMap<String, i32> = BTreeMap::new();
    for item in bonuses.used.iter().filter(|i| i.kind == ARMOR) {
        let (own, rules) = match (number(item, "defenseRating"), rules(item)) {
            (Ok(own), Ok(rules)) => (own.unwrap_or(0.0).clamp(0.0, 1e3) as i32, rules),
            // What can't be read is noted with the bonuses.
            (Err(e), _) => {
                notes.push(e);
                continue;
            }
            (_, Err(_)) => continue,
        };
        let best = places.entry(rules.worn_on).or_default();
        *best = (own + bonuses.of_armor(item)).max(*best);
    }
    places.into_values().fold(0, i32::saturating_add)
}

/// What everything worn adds to Charisma when impressions are compared (Firing Squad p. 50).
pub fn social_rating(bonuses: &Bonuses, notes: &mut Vec<Said>) -> Option<i32> {
    let mut total: Option<i32> = None;
    for item in bonuses.used.iter().filter(|i| i.kind == ARMOR) {
        match number(item, "socialRating") {
            Ok(Some(own)) => {
                total = Some(total.unwrap_or(0) + own.clamp(-1e3, 1e3) as i32);
            }
            Ok(None) => {}
            Err(e) => notes.push(e),
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::items::OwnedItem;
    use serde_json::{Value, json};

    fn wear(rating: i32, place: &str, more: Value) -> OwnedItem {
        let mut data = json!({"defenseRating": rating, "rules": {"wornOn": place}});
        let more = more.as_object().unwrap().clone();
        data.as_object_mut().unwrap().extend(more);
        OwnedItem {
            id: format!("{rating}{place}"),
            kind: ARMOR.to_string(),
            name: "Cardboard".to_string(),
            wireless: true,
            data,
            ..Default::default()
        }
    }

    fn total(items: &[OwnedItem]) -> i32 {
        let mut notes = vec![];
        let total = rating(&Bonuses::of(items), &mut notes);
        assert!(notes.is_empty(), "{notes:?}");
        total
    }

    #[test]
    fn only_the_best_in_each_place_counts() {
        let mut box_ = wear(9, "", json!({}));
        let bag = wear(7, "", json!({}));
        let hat = wear(2, "head", json!({}));
        assert_eq!(total(&[box_.clone(), bag.clone()]), 9);
        assert_eq!(total(&[box_.clone(), bag.clone(), hat.clone()]), 11);
        // Even one that is part of the rest.
        box_.children = vec![hat];
        assert_eq!(total(&[box_.clone(), bag.clone()]), 11);
        box_.equipped = false;
        assert_eq!(total(&[box_, bag]), 7);
    }

    #[test]
    fn some_do_more_with_wireless() {
        let glow = json!({"effects": [{"defenseRating": 4, "when": "wireless"}]});
        let mut glow = wear(5, "", glow);
        let plain = wear(6, "", json!({}));
        assert_eq!(total(&[glow.clone(), plain.clone()]), 9);
        glow.wireless = false;
        assert_eq!(total(&[glow, plain]), 6);
    }

    #[test]
    fn a_rating_that_cannot_be_read_is_noted() {
        let odd = wear(1, "", json!({"defenseRating": "much"}));
        let mut notes = vec![];
        assert_eq!(rating(&Bonuses::of(&[odd]), &mut notes), 0);
        assert_eq!(notes.len(), 1);
    }
}
