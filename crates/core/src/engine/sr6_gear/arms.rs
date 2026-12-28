//! Weapons: what they roll, their attack ratings at each range, damage, firing modes and
//! ammunition. p. 107-116, 245-265.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    bonuses::Bonuses,
    data::{Effect, ItemRules, When, effects, number, quantity, read, rules, text},
    fit::{MODS, listed},
};
use crate::engine::{
    expr,
    pools::Pools,
    sr6::attribute,
    sr6_traits::{
        data::play,
        statuses::{BOW, MELEE, SHOT, THROWN},
        weapon_notes,
    },
};
use crate::model::rule_table::Rule;
use crate::model::said::{self, Said, k};
use crate::model::{attributes::Attributes, items::OwnedItem};
use crate::say;

pub const RANGES: usize = 5;
/// What lets someone choose between Stun and Physical damage without a weapon.
const LETHAL_HANDS: &str = "lethal hands";
/// What makes it always Physical.
const HARD_HANDS: &str = "hard hands";

/// None: it can't be used that far away.
pub type AttackRatings = [Option<i32>; RANGES];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Weapon {
    /// The item; empty for bare hands.
    pub id: String,
    pub name: String,
    /// What it is part of, if anything.
    pub holder: String,
    pub skill: String,
    pub specialization: String,
    /// "Melee", "Bow", "Shot" or "Thrown": what a status can be about.
    pub way: String,
    /// None: the character can't use it.
    pub pool: Option<i32>,
    /// From close to extreme range.
    pub attack_ratings: AttackRatings,
    pub damage: String,
    /// Other ways to shoot it than one round at a time.
    pub modes: Vec<Sr6Mode>,
    /// 0: it needs no ammunition.
    pub magazine: i32,
    /// How it is loaded, such as "15(c)".
    pub magazines: Vec<String>,
    /// Rounds in it now.
    pub rounds: i32,
    /// The ammunition in it.
    pub loaded: String,
    /// What it can be loaded with.
    pub ammunition: Vec<Sr6Ammunition>,
    /// It is gone when it is used: how many there are.
    pub thrown: Option<i32>,
    pub parts: Vec<String>,
    /// One of the dice is a wild die (p. 48).
    #[serde(default)]
    pub wild: bool,
    /// Whether it is in the worse hand. None: no hand is worse for it.
    #[serde(default)]
    pub off_hand: Option<bool>,
    /// Parts of it that can be set or switched in play.
    pub settings: Vec<Sr6Setting>,
    /// An optional rule: how it goes with Strength instead of Agility, held in both hands.
    #[serde(default)]
    pub strong: Option<Sr6Strong>,
    pub notes: Vec<Said>,
}

/// Companion p. 150
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Strong {
    pub pool: i32,
    /// At close range.
    pub attack_rating: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Setting {
    /// The part's own id, name and kind.
    pub id: String,
    pub name: String,
    pub kind: String,
    /// Empty: it is only on or off.
    pub options: Vec<String>,
    pub now: String,
    /// None: it doesn't switch.
    pub switch: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Mode {
    pub name: String,
    pub rounds: i32,
    pub attack_ratings: AttackRatings,
    pub damage: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Ammunition {
    pub id: String,
    pub name: String,
    pub left: i32,
}

/// Who uses the weapons.
pub struct User<'a> {
    pub attributes: &'a Attributes,
    pub pools: &'a Pools,
    pub bonuses: &'a Bonuses<'a>,
    pub items: &'a [OwnedItem],
}

/// Its name without how many there are.
fn one(item: &OwnedItem) -> String {
    let one = OwnedItem {
        quantity: 1.0,
        ..item.clone()
    };
    one.label()
}

fn count(item: &OwnedItem) -> i32 {
    quantity(item).unwrap_or(0.0).min(1e6) as i32
}

/// Reaction and Strength, and what makes the body a better weapon (p. 108).
pub fn unarmed_attack_rating(attributes: &Attributes, bonuses: &Bonuses) -> i32 {
    let bones = bonuses.used.iter().filter(|i| i.is_ware());
    let bones = bones.map(|i| {
        let rated = by_rating(i, "unarmedAttackRatingModifierByRating").and_then(Value::as_f64);
        let usual = || number(i, "unarmedAttackRatingModifier").ok().flatten();
        rated.or_else(usual).unwrap_or(0.0).clamp(0.0, 100.0) as i32
    });
    let own = i32::from(attributes.reaction) + i32::from(attributes.strength);
    own + bones.max().unwrap_or(0) + bonuses.unarmed_attack_rating()
}

impl User<'_> {
    fn unarmed_attack_rating(&self) -> i32 {
        unarmed_attack_rating(self.attributes, self.bonuses)
    }

    fn ambidextrous(&self) -> bool {
        self.bonuses.used.iter().any(|i| i.name == "Ambidextrous")
    }

    fn strength(&self) -> i32 {
        i32::from(self.attributes.strength)
    }

    /// Strength for Agility in the pool, and Agility for Strength in the Attack Rating.
    fn strong(&self, pool: Option<i32>, rating: Option<i32>) -> Option<Sr6Strong> {
        if !self.bonuses.plays(Rule::StrengthForAgility) {
            return None;
        }
        let more = self.strength() - i32::from(self.attributes.agility);
        Some(Sr6Strong {
            pool: (pool? + more).max(0),
            attack_rating: (rating? - more).max(0),
        })
    }

    fn unarmed_damage(&self) -> Damage {
        let own = self.strength().div_ceil_two();
        let more = self.bonuses.melee_damage()
            + self.bonuses.unarmed_damage()
            + self.bonuses.strong(Rule::StrongDamage, self.strength());
        let mut out = Damage {
            value: Some(own),
            kind: "S".to_string(),
            ..Default::default()
        };
        for item in self.bonuses.used.iter().filter(|i| i.is_ware()) {
            let value = item.data["unarmedDamage"]["damageValue"]
                .as_i64()
                .or_else(|| {
                    let text = by_rating(item, "unarmedDamageByRating")?.as_str()?;
                    text.trim_end_matches(char::is_alphabetic).parse().ok()
                });
            if let Some(value) = value {
                // Someone strong doesn't hit less hard with better bones.
                out.value = out.value.max(Some(value.clamp(0, 100) as i32));
                out.kind = "P".to_string();
            }
        }
        if self.bonuses.gives(HARD_HANDS) {
            out.kind = "P".to_string();
        }
        if out.kind == "S" && self.bonuses.gives(LETHAL_HANDS) {
            out.kind = "S/P".to_string();
        }
        out.value = out.value.map(|v| v.saturating_add(more));
        out
    }

    /// Dice for a skill with one kind of weapon.
    pub fn pool(&self, skill: &str, kind: &str, weapon: &str) -> Option<i32> {
        let skill = self.pools.skills.iter().find(|s| s.name == skill)?;
        let same = |a: &str, b: &str| {
            let (a, b) = (a.to_lowercase(), b.to_lowercase());
            !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
        };
        let mut all = skill.specializations.iter();
        let fits = all.find(|s| same(&s.name, kind) || same(&s.name, weapon));
        skill
            .pool
            .map(|p| p + fits.map_or(0, |s| i32::from(s.bonus)))
    }
}

trait HalfUp {
    fn div_ceil_two(self) -> i32;
}

impl HalfUp for i32 {
    fn div_ceil_two(self) -> i32 {
        (self + 1).div_euclid(2)
    }
}

pub fn by_rating<'a>(item: &'a OwnedItem, field: &str) -> Option<&'a Value> {
    let at = usize::try_from(item.rating).ok()?.checked_sub(1)?;
    item.data.get(field)?.get(at)
}

#[derive(Debug, Clone, Default)]
struct Damage {
    /// None: only what it is loaded with does damage.
    value: Option<i32>,
    kind: String,
    element: String,
    /// At the centre, close and near.
    blast: String,
    /// The most it can do, if that isn't always the same.
    up_to: Option<i32>,
    /// What it can do instead: a value and its kind.
    other: Option<(i32, String)>,
}

impl Damage {
    fn of(item: &OwnedItem) -> Result<Self, Said> {
        let whole = |v: f64| v.clamp(-100.0, 100.0).ceil() as i32;
        let value = number(item, "damageValue")?;
        let other = match item.data.get("otherDamage") {
            None => None,
            Some(other) => Some((
                whole(read(item, &other["damageValue"])?),
                other["damageType"].as_str().unwrap_or_default().to_string(),
            )),
        };
        Ok(Damage {
            up_to: number(item, "damageUpTo")?.map(whole),
            other,
            value: value.map(whole),
            kind: text(item, "damageType").to_string(),
            element: text(item, "damageElement").to_string(),
            blast: blast(item),
        })
    }

    /// What changes the value changes everything it can do.
    fn raise(&mut self, by: i32) {
        let other = self.other.as_mut().map(|(value, _)| value);
        let all = [self.value.as_mut(), self.up_to.as_mut(), other];
        for value in all.into_iter().flatten() {
            *value = value.saturating_add(by);
        }
    }

    fn shown(&self, more: i32) -> String {
        if !self.blast.is_empty() {
            return self.blast.clone();
        }
        let Some(value) = self.value else {
            return "special".to_string();
        };
        let element = match self.element.as_str() {
            "" => String::new(),
            "electricity" => "(e)".to_string(),
            other => format!("({other})"),
        };
        let up_to = self.up_to.map_or(String::new(), |most| {
            format!("\u{2013}{}", (most + more).max(0))
        });
        let other = self.other.as_ref().map_or(String::new(), |(other, kind)| {
            format!("/{}{kind}", (other + more).max(0))
        });
        format!(
            "{}{up_to}{}{element}{other}",
            (value + more).max(0),
            self.kind
        )
    }
}

fn blast(item: &OwnedItem) -> String {
    let at = |zone: &str| item.data["blastDamage"][zone]["damageText"].as_str();
    let zones: Vec<&str> = ["groundZero", "close", "near"]
        .into_iter()
        .filter_map(at)
        .collect();
    if zones.is_empty() {
        return String::new();
    }
    let radius = item.data["blastRadiusM"].as_i64();
    let radius = radius.map_or(String::new(), |r| format!(", {r} m"));
    format!("{}{radius}", zones.join("/"))
}

/// What accessories and ammunition do to a weapon.
#[derive(Default)]
struct Changes {
    /// At each range.
    ratings: [i32; RANGES],
    dice: i32,
    /// What firing modes take off the attack rating less, and what they always take off.
    recoil: Vec<Effect>,
    damage: i32,
    damage_type: String,
    damage_element: String,
    settings: Vec<Sr6Setting>,
    /// Ranges it only reaches because of its parts.
    added: [bool; RANGES],
}

/// How a part is set: as the player said, or as it comes.
fn setting(part: &OwnedItem, options: &[String]) -> String {
    let known = options.contains(&part.choice);
    match options.first() {
        Some(first) if !known => first.clone(),
        _ => part.choice.clone(),
    }
}

/// What it reaches after its barrel was changed, and which part added each range.
fn reach(
    ratings: &mut AttackRatings,
    found: &[(Effect, Option<usize>)],
) -> [Option<usize>; RANGES] {
    let mut added = [None; RANGES];
    let last = |ratings: &AttackRatings| ratings.iter().rposition(Option::is_some);
    for _ in found.iter().filter(|(e, _)| e.drops_range) {
        if let Some(at @ 1..) = last(ratings) {
            ratings[at] = None;
        }
    }
    for (_, part) in found.iter().filter(|(e, _)| e.adds_range) {
        if let Some(next) = last(ratings).map(|at| at + 1).filter(|at| *at < RANGES) {
            ratings[next] = Some(0);
            added[next] = *part;
        }
    }
    added
}

fn changes(
    weapon: &OwnedItem,
    own_ratings: &mut AttackRatings,
    shoots: bool,
    bonuses: &Bonuses,
    notes: &mut Vec<Said>,
) -> Changes {
    let mut out = Changes::default();
    // With which part each comes from, if any.
    let mut found: Vec<(Effect, Option<usize>)> = vec![];
    for (at_part, part) in weapon.children.iter().enumerate() {
        if !["weapons/accessories", MODS].contains(&part.kind.as_str()) {
            continue;
        }
        let pick = match rules(part) {
            Ok(rules) => rules.pick.filter(|p| p.setting).unwrap_or_default(),
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        let set = setting(part, &pick.options);
        let own = match effects(part) {
            Ok(own) => own,
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        if part.in_use() {
            match weapon_notes(part) {
                Ok(own) => notes.extend(own),
                Err(e) => notes.push(e),
            }
        }
        // Those that the weapon's own ratings count.
        for e in own.iter().filter(|e| part.included && e.included_in_rating) {
            for (range, rating) in out.ratings.iter_mut().enumerate() {
                *rating -= if at(e, range) { e.attack_rating } else { 0 };
            }
        }
        if !part.in_use() {
            continue;
        }
        let switched = own.iter().any(|e| e.when == When::Active);
        // The book lists such weapons without saying whether their numbers count it.
        let changes = |e: &Effect| e.attack_rating != 0 || !e.recoil.is_empty() || e.adds_range;
        let listed_with = part.included && part.kind == MODS && own.iter().any(changes);
        if listed_with {
            notes.push(say!(
                "{name} comes with it: the listed attack ratings aren't changed for it",
                name = said::name(&part.kind, &part.name)
            ));
            continue;
        }
        if switched || !pick.options.is_empty() {
            out.settings.push(Sr6Setting {
                id: part.id.clone(),
                name: part.name.clone(),
                kind: part.kind.clone(),
                options: pick.options,
                now: set.clone(),
                switch: switched.then_some(part.active),
            });
        }
        for e in own {
            let on = match e.when {
                When::Always => true,
                When::Wireless => part.wireless,
                When::Active => part.active,
            } && (e.setting.is_empty() || e.setting == set)
                && (e.on.is_empty() || listed(&e.on, weapon));
            if on && (e.needs.is_empty() || bonuses.gives(&e.needs)) {
                found.push((e, Some(at_part)));
            } else if on && e.attack_rating != 0 {
                notes.push(say!(
                    "{name} needs a {needs}",
                    name = said::name(&part.kind, &part.name),
                    needs = said::name("", &e.needs)
                ));
            }
        }
    }
    if shoots {
        let has = |e: &Effect| {
            let mut parts = weapon.children.iter();
            parts.any(|p| p.in_use() && p.wireless && listed(&e.on_part, p))
        };
        let on = |e: &&Effect| {
            (e.on.is_empty() || listed(&e.on, weapon))
                && (e.on_part.is_empty() || has(e))
                && (e.needs.is_empty() || bonuses.gives(&e.needs))
        };
        let all = bonuses.on_weapons().filter(on);
        found.extend(all.map(|e| (e.clone(), None)));
    }
    let added = reach(own_ratings, &found);
    // Of a group, the best at each range.
    for (range, rating) in out.ratings.iter_mut().enumerate() {
        let mut groups: std::collections::BTreeMap<&str, i32> = Default::default();
        // What makes it reach further doesn't help there itself.
        let counts = |of: &Option<usize>| of.is_none() || *of != added[range];
        for (e, _) in found.iter().filter(|(e, of)| at(e, range) && counts(of)) {
            match e.group.as_str() {
                "" => *rating += e.attack_rating,
                group => {
                    let best = groups.entry(group).or_insert(e.attack_rating);
                    *best = e.attack_rating.max(*best);
                }
            }
        }
        *rating += groups.values().sum::<i32>();
    }
    out.dice = found.iter().map(|(e, _)| e.dice).sum();
    for (e, _) in found.iter().filter(|(_, of)| of.is_some()) {
        out.damage += e.damage;
        for (to, from) in [
            (&mut out.damage_type, &e.damage_type),
            (&mut out.damage_element, &e.damage_element),
        ] {
            if !from.is_empty() {
                to.clone_from(from);
            }
        }
    }
    out.added = added.map(|a| a.is_some());
    out.recoil = found
        .into_iter()
        .filter(|f| f.1.is_some())
        .map(|f| f.0)
        .collect();
    out
}

/// Whether an effect counts at a range.
fn at(e: &Effect, range: usize) -> bool {
    e.ranges.is_empty() || e.ranges.get(range) == Some(&true)
}

/// The attack ratings in the data.
pub fn own_ratings(weapon: &OwnedItem) -> Result<AttackRatings, Said> {
    let mut out = [None; RANGES];
    let given = weapon.data["attackRatings"]
        .as_array()
        .into_iter()
        .flatten();
    for (to, from) in out.iter_mut().zip(given) {
        if !from.is_null() {
            *to = Some(read(weapon, from)?.clamp(0.0, 1e3).ceil() as i32);
        }
    }
    Ok(out)
}

/// Rounds, what they take off the attack rating, and what they add to damage (p. 108).
const MODES: [(&str, i32, i32, i32); 3] = [("SA", 2, 2, 1), ("BF", 4, 4, 2), ("FA", 10, 6, 0)];

fn modes(
    weapon: &OwnedItem,
    magazine: i32,
    ratings: &AttackRatings,
    damage: &Damage,
    recoil: &[Effect],
    // What strong hands take off it.
    steady: i32,
) -> Vec<Sr6Mode> {
    let own = weapon.data["firingModes"].as_array();
    let own: Vec<&str> = own
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut out = vec![];
    for (name, mut rounds, mut off, mut more) in MODES {
        if !own.contains(&name) {
            continue;
        }
        // Fewer rounds in a burst do less.
        if name == "BF" && (2..rounds).contains(&magazine) {
            (rounds, off, more) = (magazine, magazine, 1);
        }
        let less: i32 = recoil.iter().filter_map(|e| e.recoil.get(name)).sum();
        let least = recoil.iter().filter_map(|e| e.least_recoil.get(name)).max();
        let least = least.map_or(0, |l| *l.min(&off));
        let off = (off - less).max(least);
        let off = (off - steady).max(off.min(0));
        out.push(Sr6Mode {
            name: name.to_string(),
            rounds,
            attack_ratings: ratings.map(|r| r.map(|r| (r - off).max(0))),
            damage: damage.shown(more),
        });
    }
    out
}

/// What it can be loaded with, of everything the character carries.
fn loadable<'a>(
    weapon: &OwnedItem,
    rules: &ItemRules,
    items: &'a [OwnedItem],
) -> Vec<&'a OwnedItem> {
    let fits = |i: &&OwnedItem| {
        let strong = i.kind != "weapons/weapons" || i.rating == 0 || i.rating >= weapon.rating;
        let type_fits = rules.rounds.is_empty() || i.choice == rules.rounds;
        i.in_use() && strong && type_fits && listed(&rules.ammunition, i)
    };
    items.iter().filter(fits).collect()
}

/// A bow with a part that sets how hard it is to draw. None: it is as it was bought.
fn drawn(bow: &OwnedItem) -> Result<Option<OwnedItem>, Said> {
    let mut set = None;
    for part in bow.children.iter().filter(|p| p.in_use()) {
        if rules(part)?.sets_rating {
            set = set.max(Some(part.rating));
        }
    }
    let highest = rules(bow)?.highest_rating.map_or(i32::MAX, i32::from);
    let most = bow.rating.saturating_mul(2).min(highest).max(bow.rating);
    Ok(set.map(|rating| OwnedItem {
        rating: rating.clamp(bow.rating, most),
        ..bow.clone()
    }))
}

/// How it is used. A bow is drawn with Strength, a crossbow isn't.
fn way(item: &OwnedItem, rules: &ItemRules) -> &'static str {
    let loaded = !rules.ammunition.is_empty();
    let athletic = rules.skill == "Athletics";
    if rules.thrown || (athletic && !loaded) {
        THROWN
    } else if athletic && !rules.least_strength.is_empty() {
        BOW
    } else if loaded || item.field("category").starts_with("Special Weapons") {
        SHOT
    } else {
        MELEE
    }
}

/// Numbers of one weapon. None: it is only ammunition, or something to fit elsewhere.
pub fn weapon(
    item: &OwnedItem,
    holder: &str,
    user: &User,
    // Skill and dice of who fires it, if it is mounted on something.
    mounted: Option<(&str, &str, Option<i32>)>,
) -> Result<Option<Sr6Weapon>, Said> {
    let rules = rules(item)?;
    if rules.skill.is_empty() {
        return Ok(None);
    }
    let drawn = drawn(item)?;
    let item = drawn.as_ref().unwrap_or(item);
    let mut notes = vec![];
    let mut ratings = own_ratings(item)?;
    let shoots = !rules.ammunition.is_empty();
    let changes = changes(item, &mut ratings, shoots, user.bonuses, &mut notes);
    let mut damage = Damage::of(item)?;
    damage.raise(changes.damage);
    for (to, from) in [
        (&mut damage.kind, &changes.damage_type),
        (&mut damage.element, &changes.damage_element),
    ] {
        if !from.is_empty() {
            to.clone_from(from);
        }
    }
    let strong = rules.strong_damage.filter(|_| mounted.is_none());
    let own = strong.filter(|s| user.strength() >= s.strength.into());
    let own = own.map_or(0, |s| i32::from(s.damage));
    // Weapons that need no Strength don't have it in their Attack Rating.
    let by_strength = mounted.is_none()
        && rules.skill == "Close Combat"
        && rules.attack_attribute.split('+').any(|a| a == "strength");
    // The rule widens what a few weapons have by themselves.
    let more = match by_strength {
        true => user.bonuses.strong(Rule::StrongDamage, user.strength()),
        false => 0,
    };
    damage.raise(own.max(more));
    if rules.thrown {
        // p. 115
        let own = user.unarmed_attack_rating();
        ratings = [Some(own), Some(own - 1), Some((own - 6).max(0)), None, None];
    }
    let attributes = rules.attack_attribute.split('+');
    for name in attributes.filter(|a| !a.is_empty()) {
        let more = attribute(user.attributes, name);
        let more = more.ok_or_else(|| {
            say!(
                "{name}: {attribute}?",
                name = said::name(&item.kind, &item.name),
                attribute = name
            )
        })?;
        ratings[0] = ratings[0].map(|r| r + i32::from(more));
    }
    let fitting = loadable(item, &rules, user.items);
    let loaded = fitting.iter().find(|a| a.id == item.loaded).copied();
    let mut more_dice = changes.dice;
    let mut from_use = 0;
    let mut at_range = [0; RANGES];
    let mut chosen = (0, [0; RANGES]);
    if mounted.is_none() {
        from_use += user.bonuses.wielded_attack_rating();
        more_dice += user.bonuses.with_weapon(&item.name);
        chosen = user.bonuses.of_weapon(&item.name);
        damage.raise(chosen.0);
        let close = rules.ammunition.is_empty() && ratings[1..].iter().all(Option::is_none);
        if (close || rules.skill == "Close Combat") && !rules.thrown {
            damage.raise(user.bonuses.melee_damage());
            let kinds = [item.field("category"), rules.skill.as_str()];
            damage.raise(user.bonuses.strength_with(kinds, user.strength()));
        }
    }
    if let Some(ammunition) = loaded.filter(|_| rules.rounds.is_empty()) {
        for part in std::iter::once(ammunition).chain(&ammunition.children) {
            let more = number(part, "attackRatingModifier")?.unwrap_or(0.0);
            from_use += more.clamp(-100.0, 100.0) as i32;
            let by_range = part.data["attackRatingModifiers"].as_array();
            for (to, from) in at_range.iter_mut().zip(by_range.into_iter().flatten()) {
                *to += read(part, from)?.clamp(-100.0, 100.0) as i32;
            }
            let of_part = effects(part)?;
            more_dice += of_part.iter().map(|e| e.dice).sum::<i32>();
        }
        let more = number(ammunition, "damageModifier")?.unwrap_or(0.0);
        damage.raise(more.clamp(-100.0, 100.0) as i32);
        if !text(ammunition, "damageType").is_empty() {
            damage.other = None;
        }
        for (to, field) in [
            (&mut damage.kind, "damageType"),
            (&mut damage.element, "damageElement"),
        ] {
            if !text(ammunition, field).is_empty() {
                *to = text(ammunition, field).to_string();
            }
        }
        damage.blast = blast(ammunition);
        notes.extend(weapon_notes(ammunition)?);
    }
    for (range, rating) in ratings.iter_mut().enumerate() {
        // What a weapon can't reach, nothing makes it reach.
        *rating = rating.map(|r| match r {
            0 if !changes.added[range] => 0,
            r => (r + changes.ratings[range] + from_use + at_range[range] + chosen.1[range]).max(0),
        });
    }
    let least = match rules.least_strength.as_str() {
        "" => 0.0,
        formula => expr::evaluate(formula, &[("Rating", f64::from(item.rating))]).map_err(|e| {
            say!(
                "{name}: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = e.to_string()
            )
        })?,
    };
    let mut least = least;
    let mut tanks = vec![];
    for part in item.children.iter().filter(|p| p.in_use()) {
        let own = super::data::rules(part)?;
        least -= f64::from(own.eases_strength);
        if let Some(most) = own.strength_at_most {
            least = least.min(most.into());
        }
        if own.magazine_adds != 0 || own.magazine_times.is_some() {
            tanks.push((own, part.rating.max(1)));
        }
    }
    if mounted.is_none() && f64::from(user.strength()) < least {
        notes.push(say!("It takes Strength {least}", least));
    }
    let magazines = item.data["magazines"].as_array().into_iter().flatten();
    let magazines: Vec<(i32, &str)> = magazines
        .map(|m| {
            let mut rounds = m["rounds"].as_i64().unwrap_or(0).clamp(0, 10_000) as i32;
            let load = m["load"].as_str().unwrap_or_default();
            for (tank, rating) in &tanks {
                if tank.needs_load.is_empty() || tank.needs_load.iter().any(|n| n == load) {
                    let times = tank.magazine_times.unwrap_or(1).clamp(0, 100);
                    let more = tank.magazine_adds.saturating_mul(*rating);
                    rounds = (rounds * times).saturating_add(more).max(0);
                }
            }
            (rounds, load)
        })
        .collect();
    let magazine = match magazines.iter().map(|m| m.0).max() {
        Some(most) => most,
        // An arrow at a time.
        None => i32::from(!rules.ammunition.is_empty()),
    };
    let specialization = match rules.specialization.as_str() {
        "" => item.name.clone(),
        name => name.to_string(),
    };
    let (skill, specialization, pool) = match mounted {
        Some((skill, kind, pool)) => (skill.to_string(), kind.to_string(), pool),
        None => {
            let pool = user.pool(&rules.skill, &specialization, &item.name);
            (rules.skill.clone(), specialization, pool)
        }
    };
    let own = user.items.iter().any(|i| i.id == item.id);
    let in_hand = own && mounted.is_none() && holder.is_empty() && !user.ambidextrous();
    let off_hand = in_hand.then(|| text(item, "offhand") == "True");
    if off_hand == Some(true) {
        notes.push(say!(
            "In the off hand no Edge can be gained or spent with it (p. 110)"
        ));
    }
    let strong = user.strong(pool.map(|p| (p + more_dice).max(0)), ratings[0]);
    let strong = strong.filter(|_| by_strength && off_hand != Some(true));
    let steady = match mounted.is_none() && off_hand != Some(true) {
        true => user.bonuses.strong(Rule::StrongRecoil, user.strength()),
        false => 0,
    };
    let mut wild = false;
    for one in std::iter::once(item).chain(item.children.iter().filter(|p| p.in_use())) {
        wild |= play(one)?.lines.iter().any(|l| l.wild);
    }
    if let Some(ammunition) = loaded {
        wild |= play(ammunition)?.lines.iter().any(|l| l.wild);
    }
    let left = loaded.map_or(0, count);
    let used_up = rules.thrown || (text(item, "category").starts_with("Throwing") && magazine == 0);
    Ok(Some(Sr6Weapon {
        id: item.id.clone(),
        name: item.title(),
        holder: holder.to_string(),
        way: way(item, &rules).to_string(),
        skill,
        specialization,
        pool: pool.map(|p| (p + more_dice).max(0)),
        damage: damage.shown(0),
        modes: modes(item, magazine, &ratings, &damage, &changes.recoil, steady),
        attack_ratings: ratings,
        magazine,
        magazines: magazines
            .iter()
            .map(|(n, how)| match how.is_empty() {
                true => n.to_string(),
                false => format!("{n}({how})"),
            })
            .collect(),
        rounds: item.rounds.clamp(0, magazine).min(left),
        loaded: loaded.map(|a| a.id.clone()).unwrap_or_default(),
        ammunition: fitting
            .iter()
            .map(|a| Sr6Ammunition {
                id: a.id.clone(),
                name: one(a),
                left: count(a),
            })
            .collect(),
        thrown: used_up.then(|| count(item)),
        parts: item.children.iter().map(OwnedItem::label).collect(),
        settings: changes.settings,
        wild,
        off_hand,
        strong,
        notes,
    }))
}

/// Everything the character can attack with, bare hands first.
pub fn of(user: &User, notes: &mut Vec<Said>) -> Vec<Sr6Weapon> {
    let skill = "Close Combat";
    let kind = "Unarmed Combat";
    let pool = user.pool(skill, kind, kind);
    let rating = Some(user.unarmed_attack_rating());
    let mut out = vec![Sr6Weapon {
        strong: user.strong(pool, rating),
        name: k("Unarmed").to_string(),
        skill: skill.to_string(),
        specialization: kind.to_string(),
        way: MELEE.to_string(),
        pool,
        attack_ratings: [rating, None, None, None, None],
        damage: user.unarmed_damage().shown(0),
        ..Default::default()
    }];
    fn gather(
        item: &OwnedItem,
        holder: &str,
        user: &User,
        out: &mut Vec<Sr6Weapon>,
        notes: &mut Vec<Said>,
    ) {
        if !item.in_use() || item.file() == "vehicles" {
            return;
        }
        if item.kind == "weapons/weapons" {
            match weapon(item, holder, user, None) {
                Ok(found) => out.extend(found),
                Err(e) => notes.push(e),
            }
        }
        for part in &item.children {
            gather(part, &item.name, user, out, notes);
        }
    }
    for item in user.items {
        gather(item, "", user, &mut out, notes);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{pools::SkillPool, sheet::tests::base};
    use crate::model::{edition::Edition, skills::Specialization};
    use serde_json::json;

    fn item(kind: &str, id: &str, data: Value) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: kind.to_string(),
            name: id.to_string(),
            wireless: true,
            data,
            ..Default::default()
        }
    }

    fn all(items: &[OwnedItem]) -> Vec<Sr6Weapon> {
        let mut attributes = base(Edition::SR6).attributes;
        (attributes.strength, attributes.reaction) = (5, 3);
        let skill = |name: &str, special: &str| SkillPool {
            name: name.to_string(),
            pool: Some(7),
            specializations: vec![Specialization {
                name: special.to_string(),
                bonus: 2,
                karma: false,
                free: false,
            }],
            ..Default::default()
        };
        let pools = Pools {
            skills: vec![skill("Squirting", "Hoses"), skill("Close Combat", "Mops")],
            ..Default::default()
        };
        let mut notes = vec![];
        let user = User {
            attributes: &attributes,
            pools: &pools,
            bonuses: &Bonuses::of(items),
            items,
        };
        let out = of(&user, &mut notes);
        assert!(notes.is_empty(), "{notes:?}");
        out
    }

    fn hose() -> OwnedItem {
        item(
            "weapons/weapons",
            "Hose",
            json!({"attackRatings": [9, 7, 3, null, null], "damageValue": 4, "damageType": "S",
                "firingModes": ["SA", "BF", "FA"], "magazines": [{"rounds": 20, "load": "t"}],
                "rules": {"skill": "Squirting", "specialization": "Hoses",
                    "ammunition": ["Water"]}}),
        )
    }

    const SHOT: AttackRatings = [Some(9), Some(7), Some(3), None, None];

    #[test]
    fn a_network_helps_weapons_that_are_linked_to_it() {
        let app = |name: &str, active: bool, effects: Value| OwnedItem {
            active,
            ..item(
                "gear/gears",
                name,
                json!({"matrix": {"app": true}, "effects": effects}),
            )
        };
        let mut choir = item(
            "gear/gears",
            "Choir",
            json!({"deviceRating": 3, "matrix": {"network": true}, "rules": {"holds": ["x"]},
                "effects": [{"attackRating": 2, "onPart": ["nozzle"]}]}),
        );
        choir.children = vec![
            app("Aim", true, json!([{"dice": 1, "on": ["Hoses"]}])),
            app("Off", false, json!([{"dice": 9}])),
        ];
        let mut linked = hose();
        linked.data["category"] = json!("Hoses");
        let mut nozzle = item("weapons/accessories", "nozzle", json!({}));
        nozzle.catalog_id = "nozzle".to_string();
        linked.children = vec![nozzle];
        let first = |items: &[OwnedItem]| {
            let all = all(items);
            let own = all.iter().find(|w| w.name == "Hose").unwrap();
            (own.attack_ratings, own.pool)
        };
        let (ratings, pool) = first(&[linked.clone(), choir.clone()]);
        assert_eq!(ratings, [Some(11), Some(9), Some(5), None, None]);
        let (plain, alone) = first(&[hose(), choir.clone()]);
        assert_eq!((plain, pool), (SHOT, alone.map(|p| p + 1)));
        // No one is in two networks.
        let both = first(&[linked.clone(), choir.clone(), choir.clone()]);
        assert_eq!(both, (ratings, pool));
        choir.wireless = false;
        assert_eq!(first(&[linked, choir]), (SHOT, alone));
    }

    /// p. 48 and 110
    #[test]
    fn a_wild_die_and_the_off_hand_are_told() {
        let mut ammunition = item("weapons/ammunition", "Water", json!({"class": "Water"}));
        assert!(!all(&[hose()])[1].wild);
        let mut gun = hose();
        gun.data["play"] = json!({"lines": [{"at": ["Attacks"], "text": "x", "wild": true}]});
        assert!(all(&[gun.clone()])[1].wild);
        ammunition.data["play"] = gun.data["play"].clone();
        let mut part = item("weapons/mods", "Part", json!({}));
        part.data["play"] = gun.data["play"].clone();
        assert!(with(hose(), &[part.clone()]).wild);
        part.equipped = false;
        assert!(!with(hose(), &[part]).wild);

        let bare = &all(&[hose()])[0];
        assert_eq!((bare.off_hand, bare.wild), (None, false));
        assert_eq!(all(&[hose()])[1].off_hand, Some(false));
        let mut left = hose();
        left.data["offhand"] = json!("True");
        let shown = &all(&[left.clone()])[1];
        assert_eq!((shown.off_hand, shown.pool), (Some(true), Some(9)));
        assert_eq!(shown.notes.len(), 1);
        let either = item("qualities/qualities", "Ambidextrous", json!({}));
        assert_eq!(all(&[left, either])[1].off_hand, None);
    }

    #[test]
    fn a_gun_has_modes() {
        let gun = &all(&[hose()])[1];
        assert_eq!((gun.pool, gun.attack_ratings), (Some(9), SHOT));
        assert_eq!((gun.damage.as_str(), gun.magazine), ("4S", 20));
        let of = |name: &str| gun.modes.iter().find(|m| m.name == name).unwrap();
        let close = |name: &str| of(name).attack_ratings[0];
        assert_eq!((close("SA"), of("SA").damage.as_str()), (Some(7), "5S"));
        assert_eq!((close("BF"), of("BF").damage.as_str()), (Some(5), "6S"));
        assert_eq!((close("FA"), of("FA").rounds), (Some(3), 10));
        assert_eq!(of("FA").attack_ratings[2..], [Some(0), None, None]);

        let mut short = hose();
        short.data["magazines"][0]["rounds"] = json!(3);
        let short = &all(&[short])[1].modes[1];
        assert_eq!((short.rounds, short.damage.as_str()), (3, "5S"));
        assert_eq!(short.attack_ratings[0], Some(6));
    }

    #[test]
    fn accessories_change_the_attack_rating() {
        let part = |name: &str, effects: Value| {
            item("weapons/accessories", name, json!({"effects": effects}))
        };
        let light = part(
            "Light",
            json!([{"attackRating": 1, "group": "aim", "includedInRating": true},
                {"attackRating": 3, "group": "aim", "when": "wireless"}]),
        );
        let clever = part(
            "Clever",
            json!([{"attackRating": 4, "group": "aim", "needs": "lens"},
                {"dice": 1, "when": "wireless", "needs": "lens"}]),
        );
        let close = |gun: OwnedItem| all(&[gun])[1].attack_ratings[0];
        let with = |parts: Vec<OwnedItem>| OwnedItem {
            children: parts,
            ..hose()
        };
        assert_eq!(close(with(vec![light.clone()])), Some(12));
        let mut off = light.clone();
        off.wireless = false;
        assert_eq!(close(with(vec![off.clone()])), Some(10));
        // One that it is sold with is in its own numbers.
        off.included = true;
        assert_eq!(close(with(vec![off.clone()])), Some(9));
        off.equipped = false;
        assert_eq!(close(with(vec![off])), Some(8));

        let gun = with(vec![light, clever]);
        let alone = &all(std::slice::from_ref(&gun))[1];
        assert_eq!((alone.pool, alone.attack_ratings[0]), (Some(9), Some(12)));
        assert_eq!(alone.notes.len(), 1);
        let lens = item(
            "gear/gears",
            "Lens",
            json!({"effects": [{"gives": ["lens"]},
                {"attackRating": 2, "ranges": [false, false, true, true, true]}]}),
        );
        let helped = &all(&[gun, lens])[1];
        assert_eq!(
            (helped.pool, helped.attack_ratings[0]),
            (Some(10), Some(13))
        );
        // Nothing reaches further than it did.
        assert_eq!(helped.attack_ratings[2..], [Some(9), None, None]);
    }

    #[test]
    fn some_parts_take_recoil() {
        let part =
            |effects: Value| item("weapons/accessories", "Vent", json!({"effects": effects}));
        let off = |parts: Vec<OwnedItem>| {
            let gun = OwnedItem {
                children: parts,
                ..hose()
            };
            let modes = all(&[gun])[1].modes.clone();
            modes
                .iter()
                .map(|m| 9 - m.attack_ratings[0].unwrap())
                .collect::<Vec<_>>()
        };
        let vent = part(json!({"recoil": {"SA": 9, "BF": 1}, "leastRecoil": {"BF": 3}}));
        let stand = part(json!({"recoil": {"SA": 1, "BF": 3, "FA": 2}}));
        assert_eq!(off(vec![]), [2, 4, 6]);
        assert_eq!(off(vec![vent.clone()]), [0, 3, 6]);
        assert_eq!(off(vec![stand.clone()]), [1, 1, 4]);
        assert_eq!(off(vec![vent, stand]), [0, 3, 4]);
    }

    fn change(name: &str, rules: Value, effects: Value) -> OwnedItem {
        let data = json!({"rules": rules, "effects": effects});
        item("weapons/mods", name, data)
    }

    fn with(gun: OwnedItem, parts: &[OwnedItem]) -> Sr6Weapon {
        let gun = OwnedItem {
            children: parts.to_vec(),
            ..gun
        };
        all(&[gun])[1].clone()
    }

    #[test]
    fn a_modification_changes_only_its_own_weapon() {
        let grip = change(
            "Grip",
            json!({}),
            json!([{"attackRating": -5, "ranges": [true]},
            {"attackRating": 7, "ranges": [false, true]}, {"recoil": {"BF": -1}}]),
        );
        let mut second = hose();
        second.id = "Second".to_string();
        let first = OwnedItem {
            children: vec![grip],
            ..hose()
        };
        let guns = all(&[first, second]);
        assert_eq!(guns[1].attack_ratings[..3], [Some(4), Some(14), Some(3)]);
        assert_eq!(guns[1].modes[1].attack_ratings[1], Some(9));
        assert_eq!(guns[2].attack_ratings, SHOT);
    }

    #[test]
    fn a_part_can_be_set() {
        let options = json!({"pick": {"options": ["Long", "Short"], "setting": true}});
        let effects = json!([{"attackRating": 5, "setting": "Long"},
            {"attackRating": -5, "setting": "Short"}, {"attackRating": 1, "when": "active"}]);
        let mut tube = change("Tube", options, effects);
        let close = |tube: &OwnedItem| with(hose(), std::slice::from_ref(tube)).attack_ratings[0];
        // As it comes: the first.
        assert_eq!(close(&tube), Some(14));
        tube.choice = "Short".to_string();
        assert_eq!(close(&tube), Some(4));
        tube.active = true;
        assert_eq!(close(&tube), Some(5));
        let settings = with(hose(), &[tube.clone()]).settings;
        assert_eq!(
            settings,
            [Sr6Setting {
                id: "Tube".to_string(),
                name: "Tube".to_string(),
                kind: "weapons/mods".to_string(),
                options: vec!["Long".to_string(), "Short".to_string()],
                now: "Short".to_string(),
                switch: Some(true),
            }]
        );
        tube.equipped = false;
        assert!(with(hose(), &[tube]).settings.is_empty());
    }

    #[test]
    fn an_effect_can_be_for_some_weapons() {
        let effects =
            json!([{"attackRating": 5, "on": ["Hoses"]}, {"attackRating": 7, "on": ["Mops"]}]);
        let wrap = change("Wrap", json!({}), effects);
        let mut gun = hose();
        gun.data["category"] = json!("Hoses");
        assert_eq!(with(gun, &[wrap]).attack_ratings[0], Some(14));
    }

    /// Firing Squad p. 57 and 63
    #[test]
    fn a_barrel_changes_how_far_it_reaches() {
        let longer = change(
            "Longer",
            json!({}),
            json!([{"addsRange": true},
            {"attackRating": 6, "ranges": [false, false, true, true, true]}]),
        );
        let shorter = change(
            "Shorter",
            json!({}),
            json!([{"dropsRange": true}, {"attackRating": 3}]),
        );
        let sight = change("Sight", json!({}), json!([{"attackRating": 4}]));
        let long = with(hose(), std::slice::from_ref(&longer)).attack_ratings;
        // The new range starts at 0, and the barrel itself doesn't help there.
        assert_eq!(long, [Some(9), Some(7), Some(9), Some(0), None]);
        let seen = with(hose(), &[longer.clone(), sight]).attack_ratings;
        assert_eq!(seen, [Some(13), Some(11), Some(13), Some(4), None]);
        let short = with(hose(), std::slice::from_ref(&shorter)).attack_ratings;
        assert_eq!(short, [Some(12), Some(10), None, None, None]);
        let mut far = hose();
        far.data["attackRatings"] = json!([1, 2, 3, 4, 5]);
        let far = with(far, &[longer]).attack_ratings;
        assert_eq!(far, [Some(1), Some(2), Some(9), Some(10), Some(11)]);
    }

    #[test]
    fn a_part_can_change_the_damage() {
        let sharp = change("Sharp", json!({}), json!({"damageType": "P"}));
        let mut hot = change(
            "Hot",
            json!({}),
            json!({"when": "active", "damage": 3, "damageElement": "electricity"}),
        );
        assert_eq!(with(hose(), std::slice::from_ref(&sharp)).damage, "4P");
        assert_eq!(with(hose(), &[sharp.clone(), hot.clone()]).damage, "4P");
        hot.active = true;
        let gun = with(hose(), &[sharp, hot]);
        assert_eq!(
            (gun.damage.as_str(), gun.modes[0].damage.as_str()),
            ("7P(e)", "8P(e)")
        );
    }

    /// The book prints numbers for a weapon with its parts, and not whether they count them.
    #[test]
    fn a_modification_it_is_sold_with_leaves_its_numbers() {
        let mut grip = change(
            "Grip",
            json!({}),
            json!([{"attackRating": 6}, {"recoil": {"BF": 1}}]),
        );
        grip.included = true;
        let gun = with(hose(), &[grip]);
        assert_eq!(gun.attack_ratings, SHOT);
        assert_eq!(gun.modes[1].attack_ratings[0], Some(5));
        assert_eq!(
            gun.notes,
            ["Grip comes with it: the listed attack ratings aren't changed for it"]
        );
    }

    /// Firing Squad p. 71
    #[test]
    fn a_magazine_can_hold_more() {
        let tank = |rules: Value| change("Tank", rules, json!([]));
        let mut more = tank(json!({"magazineAdds": 3, "needsLoad": ["t"]}));
        more.rating = 2;
        assert_eq!(
            with(hose(), std::slice::from_ref(&more)).magazines,
            ["26(t)"]
        );
        let twice = tank(json!({"magazineTimes": 2}));
        assert_eq!(with(hose(), &[twice]).magazine, 40);
        let mut other = hose();
        other.data["magazines"][0]["load"] = json!("");
        assert_eq!(with(other, &[more.clone()]).magazines, ["20"]);
        more.equipped = false;
        assert_eq!(with(hose(), &[more]).magazine, 20);
    }

    #[test]
    fn a_harness_can_say_how_much_strength_it_takes() {
        let mut gun = hose();
        gun.data["rules"]["leastStrength"] = json!("9");
        let arm = change(
            "Arm",
            json!({"easesStrength": 1, "strengthAtMost": 5}),
            json!([]),
        );
        assert_eq!(with(gun.clone(), &[]).notes, ["It takes Strength 9"]);
        assert!(with(gun, &[arm]).notes.is_empty());
    }

    #[test]
    fn p53_how_a_weapon_is_used_matters_to_the_prone() {
        let used = |rules: Value, category: &str| {
            let data = json!({"rules": rules, "category": category});
            all(&[item("weapons/weapons", "Thing", data)])[1]
                .way
                .clone()
        };
        let athletic = |more: Value| {
            let mut rules = json!({"skill": "Athletics"});
            for (name, value) in more.as_object().unwrap() {
                rules[name] = value.clone();
            }
            used(rules, "")
        };
        assert_eq!(all(&[hose()])[1].way, "Shot");
        assert_eq!(all(&[])[0].way, "Melee");
        assert_eq!(athletic(json!({})), "Thrown");
        assert_eq!(athletic(json!({"ammunition": ["Stick"]})), "Shot");
        let drawn = json!({"ammunition": ["Stick"], "leastStrength": "Rating"});
        assert_eq!(athletic(drawn), "Bow");
        let exotic = |category| used(json!({"skill": "Exotic Weapons"}), category);
        assert_eq!(exotic("Special Weapons (Odd)"), "Shot");
        assert_eq!(exotic("Mops"), "Melee");
        assert_eq!(
            used(json!({"skill": "Squirting", "thrown": true}), ""),
            "Thrown"
        );
    }

    #[test]
    fn a_bow_can_be_drawn_harder() {
        let mut bow = hose();
        bow.rating = 3;
        bow.data["damageValue"] = json!("Rating");
        bow.data["rules"]["highestRating"] = json!(5);
        let mut spring = change("Spring", json!({"setsRating": true}), json!([]));
        for (set, damage) in [(1, "3S"), (4, "4S"), (9, "5S")] {
            spring.rating = set;
            assert_eq!(
                with(bow.clone(), std::slice::from_ref(&spring)).damage,
                damage
            );
        }
        bow.rating = 2;
        assert_eq!(with(bow, &[spring]).damage, "4S");
    }

    /// Firing Squad p. 155
    #[test]
    fn some_ammunition_is_for_one_range() {
        let kind = item(
            "weapons/ammunition",
            "Rain",
            json!({"attackRatingModifiers": [-2, 0, 5, 7, 7], "damageModifier": 0}),
        );
        let mut water = item(
            "weapons/ammunitionprices",
            "Water",
            json!({"category": "Water"}),
        );
        (water.quantity, water.children) = (12.0, vec![kind]);
        let mut gun = hose();
        gun.loaded = "Water".to_string();
        let gun = &all(&[gun, water])[1];
        let ratings = [Some(7), Some(7), Some(8), None, None];
        assert_eq!(gun.attack_ratings, ratings);
    }

    #[test]
    fn some_weapons_do_one_damage_or_another() {
        let damage = |more: Value| {
            let mut gun = hose();
            for (field, value) in more.as_object().unwrap() {
                gun.data[field] = value.clone();
            }
            let gun = all(&[gun])[1].clone();
            (gun.damage, gun.modes[0].damage.clone())
        };
        let both = damage(json!({"otherDamage": {"damageValue": 7, "damageType": "P"}}));
        assert_eq!(both, ("4S/7P".to_string(), "5S/8P".to_string()));
        let range = damage(json!({"damageUpTo": 9}));
        assert_eq!(
            range,
            ("4\u{2013}9S".to_string(), "5\u{2013}10S".to_string())
        );
    }

    #[test]
    fn ammunition_changes_a_loaded_gun() {
        let mut water = item(
            "weapons/ammunitionprices",
            "Water",
            json!({"category": "Water", "attackRatingModifier": 2, "damageModifier": -1,
                "damageType": "P", "damageElement": "electricity"}),
        );
        water.quantity = 12.0;
        let sand = item("weapons/ammunitionprices", "Sand", json!({}));
        let mut gun = hose();
        (gun.loaded, gun.rounds) = ("Water".to_string(), 15);
        let gun = &all(&[gun, water.clone(), sand])[1];
        assert_eq!(gun.ammunition.len(), 1);
        assert_eq!((gun.loaded.as_str(), gun.rounds), ("Water", 12));
        assert_eq!(
            (gun.attack_ratings[0], gun.damage.as_str()),
            (Some(11), "3P(e)")
        );

        // One that is made for its only ammunition has that in its numbers.
        let mut own = hose();
        own.loaded = "Water".to_string();
        own.data["rules"]["rounds"] = json!("Salty");
        assert_eq!(all(&[own.clone(), water.clone()])[1].loaded, "");
        water.choice = "Salty".to_string();
        let own = &all(&[own, water])[1];
        assert_eq!((own.loaded.as_str(), own.attack_ratings), ("Water", SHOT));
    }

    #[test]
    fn strength_counts_in_melee_and_throwing() {
        let mop = item(
            "weapons/weapons",
            "Mop",
            json!({"attackRatings": [6, 2, null, null, null], "damageValue": "Rating / 2",
                "damageType": "S", "rules": {"skill": "Close Combat", "specialization": "Mops",
                    "attackAttribute": "strength", "leastStrength": "Rating"}}),
        );
        let mop = OwnedItem { rating: 7, ..mop };
        let bomb = item(
            "weapons/weapons",
            "Balloon",
            json!({"blastDamage": {"groundZero": {"damageText": "9S"}, "close": {"damageText": "5S"}},
                "blastRadiusM": 7, "rules": {"skill": "Squirting", "thrown": true}}),
        );
        let bomb = OwnedItem {
            quantity: 3.0,
            ..bomb
        };
        let harness = item(
            "weapons/accessories",
            "Harness",
            json!({"rules": {"easesStrength": 2}}),
        );
        let held = OwnedItem {
            children: vec![harness],
            ..mop.clone()
        };
        assert!(all(&[held])[1].notes.is_empty());
        let heavier = |strength: i32| {
            let mut own = mop.clone();
            own.data["rules"]["strongDamage"] = json!({"strength": strength, "damage": 1});
            all(&[own])[1].damage.clone()
        };
        assert_eq!((heavier(5).as_str(), heavier(6).as_str()), ("5S", "4S"));
        let helpless = mop.clone();
        let weapons = all(&[mop, bomb]);
        let fists = &weapons[0];
        assert_eq!(
            (fists.attack_ratings[0], fists.damage.as_str()),
            (Some(8), "3S")
        );
        assert_eq!(fists.pool, Some(7));
        let mop = &weapons[1];
        assert_eq!(mop.attack_ratings[..2], [Some(11), Some(2)]);
        assert_eq!((mop.damage.as_str(), mop.pool), ("4S", Some(9)));
        assert_eq!(mop.notes, ["It takes Strength 7"]);
        // Lenses only help to shoot.
        let lens = item(
            "gear/gears",
            "Lens",
            json!({"effects": {"attackRating": 5, "dice": 1}}),
        );
        let helped = &all(&[lens, helpless])[1];
        assert_eq!(
            (helped.attack_ratings, helped.pool),
            (mop.attack_ratings, mop.pool)
        );
        let bomb = &weapons[2];
        assert_eq!(bomb.attack_ratings, [Some(8), Some(7), Some(2), None, None]);
        assert_eq!((bomb.damage.as_str(), bomb.thrown), ("9S/5S, 7 m", Some(3)));
    }

    #[test]
    fn harder_bones_hit_harder() {
        let bones = |data: Value| {
            let bones = item("bioware/biowares", "Bones", data);
            let fists = all(&[OwnedItem { rating: 2, ..bones }])[0].clone();
            (fists.attack_ratings[0], fists.damage)
        };
        let strong = json!({"unarmedAttackRatingModifier": 2, "unarmedDamage": {"damageValue": 2}});
        assert_eq!(bones(strong), (Some(10), "3P".to_string()));
        let rated = json!({"unarmedAttackRatingModifierByRating": [1, 4],
            "unarmedDamageByRating": ["1P", "6P"]});
        assert_eq!(bones(rated), (Some(12), "6P".to_string()));
        let other = json!({"effects": {"unarmedAttackRating": 3}});
        assert_eq!(bones(other), (Some(11), "3S".to_string()));
    }
}
