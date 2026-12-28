//! What the game data says about an SR6 item. Its numbers are numbers or formulas, unlike those of
//! the other editions. What can't be read is an error, not 0.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::model::said::{self, Said};
use crate::say;
use crate::{
    engine::expr,
    model::items::{MADE_UP, OwnedItem},
};

/// More of one thing than this is a mistake in the character file.
const MOST: f64 = 1_000_000.0;

/// The value of a field. Explosives have a list of some fields for ranges of ratings.
fn value<'a>(item: &'a OwnedItem, field: &str) -> Option<&'a Value> {
    let by_rating = item.data.get("byRating").and_then(Value::as_array);
    let bounds = |part: &Value, name: &str| part[name].as_i64();
    let part = by_rating.and_then(|all| {
        let rating = i64::from(item.rating);
        all.iter().find(|p| {
            bounds(p, "minRating").is_some_and(|least| least <= rating)
                && bounds(p, "maxRating").is_some_and(|most| most >= rating)
        })
    });
    part.and_then(|p| p.get(field))
        .or_else(|| item.data.get(field))
}

/// A number or formula. None: the data has no such field.
pub fn number(item: &OwnedItem, field: &str) -> Result<Option<f64>, Said> {
    match value(item, field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => read(item, value).map(Some),
    }
}

pub(super) fn read(item: &OwnedItem, value: &Value) -> Result<f64, Said> {
    let vars = [("Rating", f64::from(item.rating))];
    match value {
        Value::Number(n) => n.as_f64().ok_or_else(|| {
            say!(
                "{name}: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = n.to_string()
            )
        }),
        Value::String(text) => match expr::cost(text, &vars) {
            Ok(expr::Cost::Fixed(value) | expr::Cost::Variable { min: value, .. }) => Ok(value),
            Ok(_) => Err(say!(
                "{name}: '{text}' isn't a number",
                name = said::name(&item.kind, &item.name),
                text
            )),
            Err(e) => Err(say!(
                "{name}: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = e.to_string()
            )),
        },
        other => Err(say!(
            "{name}: {other} isn't a number",
            name = said::name(&item.kind, &item.name),
            other = other.to_string()
        )),
    }
}

/// How many there are, if that can be.
pub fn quantity(item: &OwnedItem) -> Result<f64, Said> {
    let quantity = item.quantity;
    match quantity.is_finite() && (0.0..=MOST).contains(&quantity) {
        true => Ok(quantity),
        false => Err(say!(
            "{name}: there can't be {quantity}",
            name = said::name(&item.kind, &item.name),
            quantity
        )),
    }
}

pub fn text<'a>(item: &'a OwnedItem, field: &str) -> &'a str {
    value(item, field)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// What an item is sold with.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Included {
    pub kind: String,
    pub name: String,
    pub rating: i32,
}

/// What the player picks for it: entries of a kind, in one category if that is given, or a skill.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Picked {
    /// Entries of this kind.
    pub kind: String,
    pub category: String,
    /// One of these.
    pub options: Vec<String>,
    /// Skills with one of these attributes.
    pub skills_of: Vec<String>,
    /// Anything can be written.
    pub open: bool,
    /// Of a part of a weapon: how it is set now, which can change in play.
    pub setting: bool,
    /// Of a quality: what the player is asked for.
    pub what: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrongDamage {
    /// From this Strength on.
    pub strength: u8,
    pub damage: u8,
}

/// What the book's text says about how an item is used: its data's `rules`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ItemRules {
    /// Kinds, categories or ids of what goes in it.
    pub holds: Vec<String>,
    /// Kinds, categories or ids of the only things it goes in.
    pub fits: Vec<String>,
    /// Of a weapon: places for accessories.
    pub mounts: Option<Vec<String>>,
    /// Ids of accessories that can't go on it.
    pub refuses: Vec<String>,
    /// Of a weapon: how many slots it has for modifications. None: the book doesn't say.
    pub mod_slots: Option<i32>,
    /// Of what goes on a weapon: how many of those it takes. None: one for a modification.
    pub slots: Option<i32>,
    /// Kinds, categories or ids of weapons on which it takes none.
    pub free_on: Vec<String>,
    /// Of what goes on a weapon: places for accessories that it adds.
    pub adds_mounts: Vec<String>,
    /// Of what goes on a weapon: kinds, categories or ids of which one has to be on it too.
    pub needs_part: Vec<String>,
    /// And of those that can't be.
    pub not_with: Vec<String>,
    /// A weapon has one such part, unless it was sold with another.
    pub one_of: String,
    /// Of a part: the price of what it is in is multiplied by this.
    pub holder_price: Option<f64>,
    /// And the price of that one together with everything in it by this.
    pub whole_price: Option<f64>,
    /// Of a part: the availability of what it is in.
    pub holder_availability: Option<i32>,
    /// Of what goes on a weapon: its rating counts instead of the weapon's, up to twice that.
    pub sets_rating: bool,
    pub includes: Vec<Included>,
    /// Armor of one place doesn't add up. "": the body.
    pub worn_on: String,
    pub skill: String,
    pub specialization: String,
    /// Categories, classes or ids of what a weapon is loaded with.
    pub ammunition: Vec<String>,
    /// It is thrown, so the thrower's strength and speed count.
    pub thrown: bool,
    /// Attribute added to a melee weapon's attack rating, or more than one, with "+" between.
    pub attack_attribute: String,
    /// Weapon mounts it takes up in a vehicle.
    pub mount_slots: i32,
    /// Of a vehicle: added to its Body when mounts are counted.
    pub mount_body: i32,
    /// The only type of ammunition it takes, by name. Its own numbers count that in.
    pub rounds: String,
    /// What it holds only takes these accessories, by id.
    pub held_take: Vec<String>,
    /// Its rating can't be above that of what it goes in.
    pub within_rating: bool,
    /// A limb with an Agility and a Strength of its own.
    pub limb: bool,
    /// Lowest Strength to use it: a formula.
    pub least_strength: String,
    /// Of an accessory: how much less Strength the weapon takes.
    pub eases_strength: u8,
    /// Of a part: the weapon takes no more Strength than this.
    pub strength_at_most: Option<u8>,
    /// Of a quality: how much less karma each martial art and technique costs.
    pub art_karma_less: i32,
    /// Of a magazine: rounds it holds more than the weapon's own, for each point of its rating
    /// if it has one, and how many times as many.
    pub magazine_adds: i32,
    pub magazine_times: Option<i32>,
    /// It only goes on weapons that are loaded in one of these ways, such as "c" for a clip.
    pub needs_load: Vec<String>,
    /// Of a weapon: what it does more in strong hands.
    pub strong_damage: Option<StrongDamage>,
    pub pick: Option<Picked>,
    /// Of a quality: how many times it can be had, each for something else.
    pub times: Option<usize>,
    /// Of a quality: the brackets in its name say which kind it is. They ask nothing.
    pub variant: bool,
    pub highest_rating: Option<u8>,
    /// Of a lifestyle: dice for natural healing, by an optional rule (Companion p. 145).
    pub healing_dice: Option<i32>,
    /// Nothing in its text changes a number of the character.
    pub plain: bool,
    /// Its effects are only part of what the text says.
    pub partly: bool,
}

pub fn rules(item: &OwnedItem) -> Result<ItemRules, Said> {
    rules_of(&item.data, &item.name)
}

pub fn rules_of(data: &Value, name: &str) -> Result<ItemRules, Said> {
    match data.get("rules") {
        None => Ok(ItemRules::default()),
        Some(rules) => ItemRules::deserialize(rules).map_err(|e| {
            say!(
                "{name}: its rules can't be read: {problem}",
                name = said::name("", name),
                problem = e.to_string()
            )
        }),
    }
}

/// Weapons, armor and vehicles from game data that was made without the corrections for gear:
/// they lack what the sheet needs, such as a weapon's skill.
pub fn without_rules(items: &[OwnedItem]) -> Vec<Said> {
    let mut out = vec![];
    for item in items {
        let kind = item.kind.as_str();
        let needs = ["weapons/weapons", "armor/armors", "vehicles/vehicles"].contains(&kind);
        if needs && item.data.get("rules").is_none() {
            out.push(say!(
                "{name}: the game data doesn't say how it is used, so the sheet can be wrong. \
                 Build the data again and buy it anew",
                name = said::name(&item.kind, &item.name)
            ));
        }
        out.extend(without_rules(&item.children));
    }
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum When {
    #[default]
    Always,
    Wireless,
    /// Switched on, or taken.
    Active,
}

/// Something an item does. Its numbers are for each point of rating if `per_rating` is set.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Effect {
    pub when: When,
    pub per_rating: bool,
    /// Effects of one group don't add up: the best one counts.
    pub group: String,
    /// It doesn't add up with anything else that changes the same.
    pub alone: bool,
    /// It does with others of which this is said, if they are wireless too.
    pub adds_when_wireless: bool,
    /// Weapons that are sold with it count it in their attack ratings.
    pub included_in_rating: bool,
    pub attributes: BTreeMap<String, i32>,
    pub initiative_dice: i32,
    pub initiative: i32,
    /// Added to the price of armor and clothing, and of lifestyles.
    pub armor_percent: i32,
    pub lifestyle_percent: i32,
    pub defense_rating: i32,
    /// On the astral plane (p. 157).
    pub astral_defense_rating: i32,
    pub physical_boxes: i32,
    /// Dice for tests other than those of skills, by name.
    pub tests: BTreeMap<String, i32>,
    pub skills: BTreeMap<String, i32>,
    /// The tests and skills only count then.
    pub situation: String,
    /// Added to the rank of the skill picked for it.
    pub chosen_skill: i32,
    /// Added to the attribute picked for it.
    pub chosen_attribute: i32,
    /// What is added to those two can't be more than half of what the character has.
    pub half_again: bool,
    /// By an optional rule it adds to everything else (Companion p. 149).
    pub stacks_by_rule: bool,
    /// Boxes on each monitor before damage takes dice.
    pub wound_offset: i32,
    /// Added to the damage of attacks in close combat.
    pub melee_damage: i32,
    /// Only of those without a weapon.
    pub unarmed_damage: i32,
    /// Weapons of the kind picked for it do one more damage in close combat for each so many
    /// points of Strength, rounded up.
    pub chosen_kind_strength: i32,
    /// Added to the attack ratings of any weapon in the hands of the character.
    pub wielded_attack_rating: i32,
    /// Dice for attacks with the weapon picked for it, by name.
    pub chosen_weapon: i32,
    /// Added to the damage of that weapon, and to its attack rating at the `ranges`.
    pub chosen_weapon_damage: i32,
    pub chosen_weapon_rating: i32,
    /// Added to the attack rating of attacks without a weapon.
    pub unarmed_attack_rating: i32,
    pub stun_boxes: i32,
    /// Boxes beyond the physical monitor before death.
    pub overflow: i32,
    pub minor_actions: i32,
    /// Damage takes this many dice fewer.
    pub wound_less: i32,
    /// Boxes that take no dice, shared between the monitors.
    pub wound_boxes: i32,
    /// Damage takes twice as many dice.
    pub double_wounds: bool,
    pub ignores_wounds: bool,
    /// What weapons can use, such as "smartlink".
    pub gives: Vec<String>,
    // -- On a weapon, or for all of someone's weapons --
    /// Only for weapons that take ammunition.
    pub attack_rating: i32,
    /// Which ranges that counts for, from close to extreme. Empty: all.
    pub ranges: Vec<bool>,
    pub dice: i32,
    /// It only works with this.
    pub needs: String,
    /// It only counts while the part is set to this.
    pub setting: String,
    /// It only counts on these weapons, by category or id.
    pub on: Vec<String>,
    /// It only counts on weapons with one of these parts, by category or id, that is wireless.
    pub on_part: Vec<String>,
    /// Added to the weapon's damage.
    pub damage: i32,
    /// Instead of what the weapon does.
    pub damage_type: String,
    pub damage_element: String,
    /// The weapon reaches one range further, with an attack rating of 0 there.
    pub adds_range: bool,
    /// Or one less.
    pub drops_range: bool,
    /// By how much it lowers what a firing mode takes off the attack rating.
    pub recoil: BTreeMap<String, i32>,
    /// What it can't take that below.
    pub least_recoil: BTreeMap<String, i32>,
}

/// The data has one effect, or a list of them.
pub fn effects(item: &OwnedItem) -> Result<Vec<Effect>, Said> {
    let read = |effects: &Value| -> Result<Vec<Effect>, Said> {
        let wrong = |e: serde_json::Error| {
            say!(
                "{name}: its effects can't be read: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = e.to_string()
            )
        };
        match effects {
            Value::Null => Ok(vec![]),
            Value::Array(_) => Vec::deserialize(effects).map_err(wrong),
            one => Ok(vec![Effect::deserialize(one).map_err(wrong)?]),
        }
    };
    let mut all = read(&item.data["effects"])?;
    let mut by_hand = read(&item.by_hand.bonus)?;
    // What a player adds is on top of the rest, also of another with the same name.
    let made_up = if item.kind == MADE_UP {
        &mut all[..]
    } else {
        &mut []
    };
    for e in made_up.iter_mut().chain(&mut by_hand) {
        if e.group.is_empty() {
            e.group = format!("by hand {}", item.id);
        }
    }
    all.extend(by_hand);
    // No rating in the books is near this.
    let rating = item.rating.clamp(0, 100);
    for e in all.iter_mut().filter(|e| e.per_rating) {
        for value in [
            &mut e.initiative_dice,
            &mut e.initiative,
            &mut e.armor_percent,
            &mut e.lifestyle_percent,
            &mut e.defense_rating,
            &mut e.astral_defense_rating,
            &mut e.physical_boxes,
            &mut e.chosen_skill,
            &mut e.chosen_attribute,
            &mut e.wound_offset,
            &mut e.melee_damage,
            &mut e.unarmed_damage,
            &mut e.stun_boxes,
            &mut e.overflow,
            &mut e.minor_actions,
            &mut e.wound_less,
            &mut e.wound_boxes,
            &mut e.wielded_attack_rating,
            &mut e.chosen_weapon,
            &mut e.chosen_weapon_damage,
            &mut e.chosen_weapon_rating,
            &mut e.unarmed_attack_rating,
            &mut e.attack_rating,
            &mut e.damage,
            &mut e.dice,
        ] {
            *value = value.saturating_mul(rating);
        }
        for map in [
            &mut e.attributes,
            &mut e.tests,
            &mut e.skills,
            &mut e.recoil,
        ] {
            for value in map.values_mut() {
                *value = value.saturating_mul(rating);
            }
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(rating: i32, data: Value) -> OwnedItem {
        OwnedItem {
            name: "Spanner".to_string(),
            rating,
            data,
            ..Default::default()
        }
    }

    #[test]
    fn numbers_can_be_numbers_formulas_or_missing() {
        let it = item(
            3,
            json!({"a": 7, "b": "Rating * 11", "c": "about", "d": [1]}),
        );
        assert_eq!(number(&it, "a"), Ok(Some(7.0)));
        assert_eq!(number(&it, "b"), Ok(Some(33.0)));
        assert_eq!(number(&it, "z"), Ok(None));
        assert!(number(&it, "c").is_err());
        assert!(number(&it, "d").is_err());
    }

    #[test]
    fn some_fields_depend_on_a_range_of_ratings() {
        let data = json!({"cost": 1, "byRating": [
            {"minRating": 1, "maxRating": 2, "cost": 13},
            {"minRating": 3, "maxRating": 4, "cost": "Rating * 17"},
        ]});
        assert_eq!(number(&item(2, data.clone()), "cost"), Ok(Some(13.0)));
        assert_eq!(number(&item(4, data.clone()), "cost"), Ok(Some(68.0)));
        assert_eq!(number(&item(9, data), "cost"), Ok(Some(1.0)));
    }

    #[test]
    fn effects_can_count_for_each_rating() {
        let all = json!([
            {"perRating": true, "attributes": {"agility": 2}, "group": "legs"},
            {"defenseRating": 5},
        ]);
        let all = effects(&item(3, json!({"effects": all}))).unwrap();
        assert_eq!(all[0].attributes["agility"], 6);
        assert_eq!(all[1].defense_rating, 5);
    }

    #[test]
    fn what_the_app_does_not_know_is_an_error() {
        assert!(effects(&item(1, json!({"effects": {"flight": 1}}))).is_err());
        assert!(effects(&item(1, json!({"effects": [{"flight": 1}]}))).is_err());
        assert!(rules(&item(1, json!({"rules": {"flight": 1}}))).is_err());
        assert_eq!(rules(&item(1, json!({}))), Ok(ItemRules::default()));
    }

    #[test]
    fn a_character_file_can_not_have_endless_things() {
        for quantity in [f64::NAN, f64::INFINITY, -1.0, 1e9] {
            let it = OwnedItem {
                quantity,
                ..item(1, json!({}))
            };
            assert!(super::quantity(&it).is_err());
        }
    }
}
