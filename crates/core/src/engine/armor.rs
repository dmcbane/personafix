//! Worn armor: which pieces count together, and how much is too much. Only for items; characters
//! from before those have a plain list of ratings.

use super::effects::{Context, Effect, EffectKind, compile, total};
use super::expr;
use crate::model::said::{Said, name};
use crate::model::{
    character::CharacterBase, edition::Edition, items::OwnedItem, rule_table::Rule,
};
use crate::say;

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

/// SR4: how much of its rating a piece has lost, for each of them.
const DAMAGE: [(&str, &str); 2] = [("b", "bdamage"), ("i", "idamage")];

/// The number in a field, such as `+2` or `Rating`.
fn read(item: &OwnedItem, field: &str) -> Result<i32, Said> {
    let lost = DAMAGE.iter().find(|(f, _)| *f == field).map_or("", |d| d.1);
    let number = |field: &str| match item.field(field).trim_start_matches('+') {
        "" => Ok(0),
        text => expr::evaluate(text, &[("Rating", f64::from(item.rating))])
            .map(|v| v as i32)
            .map_err(|problem| {
                say!(
                    "{name}: {problem}",
                    name = name(&item.kind, &item.name),
                    problem
                )
            }),
    };
    Ok(number(field)? - number(lost)?)
}

/// A piece of armor and what is fitted to it.
fn with_mods(item: &OwnedItem) -> impl Iterator<Item = &OwnedItem> {
    let mods = item.children.iter();
    let mods = mods.filter(|m| m.kind == "armor/mods" && m.equipped);
    std::iter::once(item).chain(mods)
}

fn pieces_worn(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    let worn = base.items.iter();
    worn.filter(|i| i.kind == "armor/armors" && i.in_use())
}

/// Ratings that can't be read, which count as 0.
pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let fields = match base.edition {
        Edition::SR4 => ["b", "i"].as_slice(),
        _ if base.rules().on(Rule::ArmorWears) => &["armor", "armoroverride", "damage"],
        _ => ["armor", "armoroverride"].as_slice(),
    };
    let parts = pieces_worn(base).flat_map(with_mods);
    let read = parts.flat_map(|part| fields.iter().map(|field| read(part, field)));
    read.filter_map(Result::err).collect()
}

/// SR5: what a piece has lost of its rating, if the table has armor wear out.
fn lost(base: &CharacterBase, item: &OwnedItem) -> i32 {
    match base.rules().on(Rule::ArmorWears) {
        true => read(item, "damage").unwrap_or(0).max(0),
        false => 0,
    }
}

/// `field` is "armor" in SR5, "b" or "i" in SR4. What is fitted to a piece adds to it.
fn pieces<'a>(base: &'a CharacterBase, field: &str) -> Vec<Piece<'a>> {
    let number = |item: &OwnedItem| read(item, field).unwrap_or(0);
    let sr5 = field == "armor";
    let pieces = pieces_worn(base).map(|item| {
        let whole: i32 = with_mods(item).map(number).sum();
        Piece {
            item,
            adds: item.field(field).starts_with('+'),
            value: if sr5 { whole - lost(base, item) } else { whole }.max(0),
        }
    });
    pieces.collect()
}

/// SR4: ballistic and impact rating of one piece with what is fitted to it.
pub fn with_parts(item: &OwnedItem) -> (i32, i32) {
    let whole = |field: &str| -> i32 {
        let parts = with_mods(item).map(|part| read(part, field).unwrap_or(0));
        parts.sum::<i32>().max(0)
    };
    (whole("b"), whole("i"))
}

/// What bonuses other than worn armor give, ballistic and impact in SR4.
pub fn bonus(effects: &[Effect], edition: Edition) -> (i32, i32) {
    let impact = effects.iter().filter(|e| e.kind == EffectKind::Armor);
    let impact = impact.map(|e| e.aug as i32).sum();
    let rating = total(effects, EffectKind::Armor, edition) as i32;
    (rating, impact)
}

/// What is worn, for someone with these attributes and bonuses.
pub fn worn_by(base: &CharacterBase, body: i32, strength: i32, effects: &[Effect]) -> Worn {
    let eased = -total(effects, EffectKind::ArmorEncumbrance, base.edition) as i32;
    let soft = effects.iter().any(|e| e.kind == EffectKind::SoftWeave);
    let soft = soft.then(|| bonus(effects, base.edition));
    worn(base, body, strength, eased, soft)
}

/// `eased` is what mods such as Mobility Upgrade take off the penalty. `soft` is the other bonuses
/// to armor, if any of it is the kind that weighs less for the strong.
pub fn worn(
    base: &CharacterBase,
    body: i32,
    strength: i32,
    eased: i32,
    soft: Option<(i32, i32)>,
) -> Worn {
    let rules = base.rules();
    let slows = rules.on(Rule::Encumbrance);
    if base.edition == Edition::SR4 {
        let helps = rules.on(Rule::StrengthCarriesArmor);
        let carries = Carries {
            body,
            strength: helps.then_some(strength),
        };
        let mut ballistic = sr4(&pieces(base, "b"), carries);
        let mut impact = sr4(&pieces(base, "i"), carries);
        if let Some(bonus) = soft {
            let (b, i) = (ballistic.rating + bonus.0, impact.rating + bonus.1);
            // As Chummer has it, the ballistic rating decides for both.
            let strong = b <= strength;
            ballistic.load -= if strong { b } else { strength };
            impact.load -= if strong { i } else { strength };
        }
        let slows = slows && (rules.on(Rule::SingleEncumbrance) || !is_one_piece(base));
        return Worn {
            rating: ballistic.rating,
            impact: impact.rating,
            penalty: if !slows {
                0
            } else {
                (ballistic.penalty() + eased).min(0) + (impact.penalty() + eased).min(0)
            },
        };
    }
    let pieces = pieces(base, "armor");
    let accessories = pieces.iter().filter(|p| p.adds);
    let encumbering = accessories.filter(|p| p.item.field("encumbrance") != "False");
    let load = encumbering.map(|p| p.value).sum::<i32>();
    let over = most_over(base, strength);
    Worn {
        rating: sr5(&pieces, over, |_| 0),
        impact: 0,
        penalty: if slows && load > strength + 1 {
            (strength - load) / 2
        } else {
            0
        },
    }
}

/// How much of what is worn over other armor counts.
fn most_over(base: &CharacterBase, strength: i32) -> i32 {
    match base.rules().on(Rule::AddedPastStrength) {
        true => i32::MAX,
        false => strength,
    }
}

/// Rating of the best piece with what is worn over it, up to `most` of that. `more` is what else a piece adds.
fn sr5(pieces: &[Piece], most: i32, more: impl Fn(&OwnedItem) -> i32) -> i32 {
    // Some coats add to the suit they were made for, and are armor of their own otherwise.
    let over = |suit: Option<&OwnedItem>| {
        let added = pieces.iter().map(|p| {
            let fitted = with_mods(p.item).find(|m| m.name == "Custom Fit (Stack)");
            let fits = fitted.zip(suit).is_some_and(|(m, s)| m.choice == s.name);
            match (fits, p.adds) {
                (true, false) => {
                    let mods = with_mods(p.item).skip(1);
                    let mods = mods.map(|m| read(m, "armor").unwrap_or(0)).sum::<i32>();
                    match read(p.item, "armoroverride") {
                        Ok(over) if over != 0 => over + mods,
                        _ => 0,
                    }
                }
                (false, true) => p.value,
                _ => 0,
            }
        });
        added.sum::<i32>().min(most)
    };
    let suits = pieces.iter().filter(|p| !p.adds);
    let suits = suits.map(|p| p.value + over(Some(p.item)) + more(p.item));
    suits.max().unwrap_or_else(|| over(None))
}

/// SR5: what pieces add against particular kinds of damage: the piece's id, the kind, how much.
pub fn linings(base: &CharacterBase) -> Vec<(&str, String, i32)> {
    let mut found = vec![];
    for piece in pieces_worn(base) {
        for part in with_mods(piece) {
            for (field, on) in [("bonus", true), ("wirelessbonus", part.wireless)] {
                let Some(bonus) = part.data.get(field).filter(|b| on && b.is_object()) else {
                    continue;
                };
                let context = Context {
                    edition: base.edition,
                    vars: &[("Rating", f64::from(part.rating.max(1)))],
                    choice: Some(&part.choice),
                };
                // The rest of the bonus, and what is wrong with it, is dealt with for all items.
                let effects = compile(bonus, &context).effects.into_iter();
                let mine = effects.filter(|e| e.kind == EffectKind::SpecialArmor);
                found.extend(mine.map(|e| (piece.id.as_str(), e.name, e.value as i32)));
            }
        }
    }
    found
}

/// SR5: ratings against the kinds of damage that a piece has something against.
pub fn special(base: &CharacterBase, strength: i32) -> Vec<(String, i32)> {
    let found = linings(base);
    let pieces = pieces(base, "armor");
    let mut kinds: Vec<&String> = found.iter().map(|f| &f.1).collect();
    kinds.sort();
    kinds.dedup();
    let over = most_over(base, strength);
    let rating = |kind: &String| {
        let more = |item: &OwnedItem| {
            let mine = found.iter().filter(|f| f.0 == item.id && f.1 == *kind);
            mine.map(|f| f.2).sum()
        };
        (kind.clone(), sr5(&pieces, over, more))
    };
    kinds.into_iter().map(rating).collect()
}

struct Load {
    rating: i32,
    load: i32,
    limit: i32,
}

impl Load {
    /// What wearing it takes off Agility and Reaction: one for every two points over, or part of
    /// two.
    fn penalty(&self) -> i32 {
        -((self.load - self.limit).max(0) + 1) / 2
    }
}

/// What decides how much armor someone can carry.
#[derive(Clone, Copy)]
struct Carries {
    body: i32,
    /// None: it doesn't count.
    strength: Option<i32>,
}

/// Helmets, shields and separate plates don't make it more than one piece.
fn is_one_piece(base: &CharacterBase) -> bool {
    const BESIDES: [&str; 2] = ["Helmets and Shields", "SecureTech PPP System"];
    let worn = pieces_worn(base).filter(|i| !BESIDES.contains(&i.field("category")));
    worn.count() == 1
}

/// Rating of the best combination, and what it all weighs.
fn sr4(pieces: &[Piece], carries: Carries) -> Load {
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
    let times = if pieces.iter().any(military) { 3 } else { 2 };
    let limit = match carries.strength {
        Some(strength) => carries.body * (times - 1) + strength,
        None => carries.body * times,
    };
    Load {
        rating,
        load,
        limit,
    }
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
        let w = worn(&character, 3, 6, 0, None);
        assert_eq!((w.rating, w.penalty), (18, 0));
        // Strength 3 holds 3 of the shield's 6, and one point more before it slows you down.
        let w = worn(&character, 3, 3, 0, None);
        assert_eq!((w.rating, w.penalty), (15, -1));
        character.items[0].equipped = false;
        assert_eq!(worn(&character, 3, 6, 0, None).rating, 15);
    }

    #[test]
    fn sr4_wearing_too_much_costs_agility_and_reaction() {
        let jacket = piece("Jacket", "Armor", "8");
        let helmet = piece("Helmet", "Helmets and Shields", "+1");
        let under = piece("Form-Fitting Body Armor", "Armor", "+6");
        let character = wearing(Edition::SR4, vec![jacket, helmet, under]);
        // 8 + 1 + half of 6 is 12, against twice Body.
        let w = worn(&character, 6, 1, 0, None);
        assert_eq!((w.rating, w.penalty), (15, 0));
        assert_eq!(worn(&character, 4, 1, 0, None).penalty, -2);
        assert_eq!(worn(&character, 4, 1, 1, None).penalty, -1);
        assert_eq!(worn(&character, 4, 1, 5, None).penalty, 0); // never a bonus
    }

    #[test]
    fn sr4_soft_armor_weighs_less_for_the_strong() {
        let character = wearing(Edition::SR4, vec![piece("Jacket", "Armor", "12")]);
        assert_eq!(worn(&character, 3, 4, 0, None).penalty, -3);
        assert_eq!(worn(&character, 3, 4, 0, Some((0, 0))).penalty, -1);
    }

    #[test]
    fn a_coat_made_for_a_suit_adds_to_it() {
        let suit = piece("Suit", "Armor", "9");
        let mut coat = piece("Coat", "Armor", "10");
        coat.data["armoroverride"] = json!("+3");
        coat.children = vec![OwnedItem {
            kind: "armor/mods".to_string(),
            name: "Custom Fit (Stack)".to_string(),
            choice: "Suit".to_string(),
            data: json!({"armor": "0"}),
            ..Default::default()
        }];
        let mut character = wearing(Edition::SR5, vec![suit, coat]);
        assert_eq!(worn(&character, 3, 3, 0, None).rating, 12);
        assert_eq!(worn(&character, 3, 2, 0, None).rating, 11);
        character.items[0].name = "Another".to_string();
        assert_eq!(worn(&character, 3, 3, 0, None).rating, 10);
    }

    #[test]
    fn protection_against_one_kind_of_damage_counts_with_its_piece() {
        let mut jacket = piece("Jacket", "Armor", "12");
        jacket.id = "j".to_string();
        let mut vest = piece("Vest", "Armor", "9");
        vest.id = "v".to_string();
        let lining = |tag: &str, rating| OwnedItem {
            kind: "armor/mods".to_string(),
            rating,
            data: json!({"armor": "0", "bonus": {tag: "Rating"}}),
            ..Default::default()
        };
        vest.children = vec![lining("firearmor", 5), lining("coldarmor", 2)];
        let character = wearing(Edition::SR5, vec![jacket, vest]);
        let expected = [("Cold", 12), ("Fire", 14)];
        let expected = expected.map(|(k, v)| (k.to_string(), v));
        assert_eq!(special(&character, 3), expected);
    }

    #[test]
    fn damaged_and_unreadable_ratings() {
        let mut jacket = piece("Jacket", "Armor", "8");
        jacket.data["bdamage"] = json!("2");
        let mut character = wearing(Edition::SR4, vec![jacket]);
        assert_eq!(worn(&character, 6, 3, 0, None).rating, 6);
        assert!(problems(&character).is_empty());
        character.items[0].data["b"] = json!("thick");
        assert!(problems(&character)[0].starts_with("Jacket"));
    }
}
