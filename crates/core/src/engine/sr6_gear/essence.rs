//! What augmentations take of an SR6 character's Essence, in hundredths.

use super::data::number;
use crate::engine::{essence::Left, sr6::Traits, sr6_arts::infected, sr6_change};
use crate::model::said::{self, Said};
use crate::model::{augmentations::Essence, character::CharacterBase, items::OwnedItem};
use crate::say;

/// An augmentation's own Essence. What goes in another one's capacity takes none (p. 283).
pub fn cost(item: &OwnedItem) -> Result<i32, Said> {
    let essence = number(item, "ess")?;
    let essence = essence.ok_or_else(|| {
        say!(
            "{name}: it can't be implanted alone",
            name = said::name(&item.kind, &item.name)
        )
    })?;
    let grade = item.grade.as_ref().map_or(1.0, |g| g.essence);
    // Rounding down would let someone fit in more than there is.
    Ok((essence * grade * 100.0 - 1e-6).ceil().clamp(0.0, 1e6) as i32)
}

pub fn problems(items: &[OwnedItem]) -> Vec<Said> {
    let ware = items.iter().filter(|i| i.is_ware());
    ware.filter_map(|i| cost(i).err()).collect()
}

/// What augmentations and the like have taken. What can't be read takes none, and is among the
/// [`problems`].
pub fn lost(base: &CharacterBase) -> i32 {
    let ware = base.items.iter().filter(|i| i.is_ware());
    let used: i32 = ware.map(|i| cost(i).unwrap_or(0)).sum();
    let old: i32 = base.augmentations.iter().map(|a| a.essence_cost).sum();
    let full = infected::full_essence(base).unwrap_or(base.attributes.essence);
    let traits = Traits::of(&base.qualities);
    let gone = traits.essence_loss(full, used.saturating_add(old));
    // It can be less than nothing until the hole is counted.
    gone + base.essence_hole - sr6_change::room(base)
}

pub fn of(base: &CharacterBase) -> Left {
    let gone = lost(base);
    let (full, left) = match infected::store(base, gone) {
        // Magic follows what is there now.
        Some((now, _)) => (now, now),
        None => {
            let full = infected::full_essence(base).unwrap_or(base.attributes.essence);
            (full, full - gone)
        }
    };
    // A point for each whole number that it goes below (p. 38).
    let lost = ((full - left).max(0) + 99) / 100;
    let lost = lost.min(255) as u8;
    let spared = base.purchases.sr6.spared;
    Left {
        essence: Essence(left),
        magic_loss: lost
            .max(infected::magic_out_of_reach(base, left))
            .saturating_sub(spared),
        resonance_loss: lost.saturating_sub(spared),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{edition::Edition, items::Grade};
    use serde_json::json;

    fn ware(essence: serde_json::Value, grade: f64) -> OwnedItem {
        OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            name: "Tin leg".to_string(),
            rating: 3,
            grade: Some(Grade {
                essence: grade,
                ..Default::default()
            }),
            data: json!({"ess": essence}),
            ..Default::default()
        }
    }

    #[test]
    fn parts_take_no_essence_of_their_own() {
        let mut leg = ware(json!("Rating * 0.3"), 1.0);
        leg.children = vec![ware(json!(2), 1.0)];
        assert_eq!(cost(&leg), Ok(90));
        assert_eq!(cost(&ware(json!(0.25), 0.7)), Ok(18));
        assert!(cost(&ware(json!(null), 1.0)).is_err());
    }

    #[test]
    fn magic_goes_with_each_whole_point_and_a_hole_is_filled_first() {
        let mut c = base(Edition::SR6);
        c.attributes.essence = 600;
        assert_eq!((of(&c).essence.0, of(&c).magic_loss), (600, 0));
        c.items = vec![ware(json!("0.1"), 1.0)];
        assert_eq!((of(&c).essence.0, of(&c).magic_loss), (590, 1));
        c.items = vec![ware(json!(1), 1.0)];
        assert_eq!((of(&c).essence.0, of(&c).resonance_loss), (500, 1));
        c.essence_hole = 1;
        assert_eq!((of(&c).essence.0, of(&c).magic_loss), (499, 2));
    }
}
