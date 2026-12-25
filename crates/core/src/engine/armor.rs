//! Worn armor: which pieces count together, and how much is too much. Only for items; characters
//! from before those have a plain list of ratings.

use super::effects::{Effect, EffectKind};
use crate::model::{character::CharacterBase, edition::Edition, items::OwnedItem};

/// Armor worn by a character, before bonuses from anything else.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Worn {
    /// Ballistic in SR4.
    pub rating: i32,
    /// SR4 only.
    pub impact: i32,
    /// What Agility and Reaction lose, as a negative number.
    pub penalty: i32,
}

struct Piece<'a> {
    item: &'a OwnedItem,
    /// Written `+2`: worn with other armor.
    adds: bool,
    value: i32,
}

/// `field` is "armor" in SR5, "b" or "i" in SR4. What is fitted to a piece adds to it.
fn pieces<'a>(base: &'a CharacterBase, field: &str) -> Vec<Piece<'a>> {
    let number = |item: &OwnedItem| {
        item.field(field)
            .trim_start_matches('+')
            .parse()
            .unwrap_or(0)
    };
    let worn = base.items.iter();
    let worn = worn.filter(|i| i.kind == "armor/armors" && i.equipped);
    worn.map(|item| {
        let mods = item.children.iter();
        let mods = mods.filter(|m| m.kind == "armor/mods" && m.equipped);
        Piece {
            item,
            adds: item.field(field).starts_with('+'),
            value: number(item) + mods.map(number).sum::<i32>(),
        }
    })
    .collect()
}

/// `eased` is what mods such as Mobility Upgrade take off the penalty.
pub fn worn(base: &CharacterBase, body: i32, strength: i32, eased: i32) -> Worn {
    if base.edition == Edition::SR4 {
        let (rating, ballistic) = sr4(&pieces(base, "b"), body);
        let (impact, other) = sr4(&pieces(base, "i"), body);
        return Worn {
            rating,
            impact,
            penalty: (ballistic + eased).min(0) + (other + eased).min(0),
        };
    }
    let pieces = pieces(base, "armor");
    let best = pieces.iter().filter(|p| !p.adds).map(|p| p.value).max();
    let extra = pieces
        .iter()
        .filter(|p| p.adds)
        .map(|p| p.value)
        .sum::<i32>();
    let encumbering = pieces
        .iter()
        .filter(|p| p.adds && p.item.field("encumbrance") != "False");
    let load = encumbering.map(|p| p.value).sum::<i32>();
    Worn {
        rating: best.unwrap_or(0) + extra.min(strength),
        impact: 0,
        penalty: if load > strength + 1 {
            (strength - load) / 2
        } else {
            0
        },
    }
}

/// Rating of the best combination, and what wearing it all takes off Agility and Reaction.
fn sr4(pieces: &[Piece], body: i32) -> (i32, i32) {
    let form_fitting = |p: &Piece| p.item.name.starts_with("Form-Fitting");
    let clothing = |p: &Piece| p.item.field("category") == "Clothing";
    let best = pieces.iter().filter(|p| !p.adds && !form_fitting(p));
    let best = best.map(|p| p.value).max().unwrap_or(0);
    let clothes = pieces.iter().filter(|p| p.adds && clothing(p));
    let clothes = clothes.map(|p| p.value).sum::<i32>();
    let extra = pieces.iter().filter(|p| p.adds && !clothing(p));
    let rating = best.max(clothes) + extra.map(|p| p.value).sum::<i32>();

    let load = pieces.iter().map(|p| match form_fitting(p) {
        true => p.value / 2,
        false => p.value,
    });
    let load = load.sum::<i32>();
    let military = |p: &Piece| p.item.field("category") == "Military Grade Armor";
    let limit = body * if pieces.iter().any(military) { 3 } else { 2 };
    // Each point over, or two, costs one.
    (rating, -((load - limit).max(0) + 1) / 2)
}

/// The penalty, as effects on the attributes.
pub fn encumbrance(worn: Worn) -> Vec<Effect> {
    let penalized = ["AGI", "REA"].into_iter().filter(|_| worn.penalty != 0);
    penalized
        .map(|code| Effect::new(EffectKind::Attribute, code, f64::from(worn.penalty)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use serde_json::json;

    fn piece(name: &str, category: &str, rating: &str) -> OwnedItem {
        OwnedItem {
            kind: "armor/armors".to_string(),
            name: name.to_string(),
            data: json!({"category": category, "armor": rating, "b": rating, "i": "0"}),
            ..Default::default()
        }
    }

    fn wearing(edition: Edition, items: Vec<OwnedItem>) -> CharacterBase {
        CharacterBase {
            items,
            ..base(edition)
        }
    }

    #[test]
    fn sr5_takes_the_best_piece_and_accessories_up_to_strength() {
        let jacket = piece("Jacket", "Armor", "12");
        let vest = piece("Vest", "Armor", "9");
        let shield = piece("Shield", "Armor", "+6");
        let mut character = wearing(Edition::SR5, vec![jacket, vest, shield]);
        let w = worn(&character, 3, 6, 0);
        assert_eq!((w.rating, w.penalty), (18, 0));
        // Strength 3 holds 3 of the shield's 6, and one point more before it slows you down.
        let w = worn(&character, 3, 3, 0);
        assert_eq!((w.rating, w.penalty), (15, -1));
        character.items[0].equipped = false;
        assert_eq!(worn(&character, 3, 6, 0).rating, 15);
    }

    #[test]
    fn sr4_wearing_too_much_costs_agility_and_reaction() {
        let jacket = piece("Jacket", "Armor", "8");
        let helmet = piece("Helmet", "Helmets and Shields", "+1");
        let under = piece("Form-Fitting Body Armor", "Armor", "+6");
        let character = wearing(Edition::SR4, vec![jacket, helmet, under]);
        // 8 + 1 + half of 6 is 12, against twice Body.
        let w = worn(&character, 6, 1, 0);
        assert_eq!((w.rating, w.penalty), (15, 0));
        assert_eq!(worn(&character, 4, 1, 0).penalty, -2);
        assert_eq!(worn(&character, 4, 1, 1).penalty, -1);
        assert_eq!(worn(&character, 4, 1, 5).penalty, 0); // never a bonus
    }
}
