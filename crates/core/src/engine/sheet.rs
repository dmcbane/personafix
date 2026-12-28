//! What a character's belongings do to it: gathers the effects of everything it has, and works out
//! the attributes and derived values. Rules are in `docs/parity/effects-sr4.md` and
//! `effects-sr5.md`.

use std::borrow::Cow;

use serde_json::{Value, json};

use super::armor::{self, Worn};
use super::changed;
use super::critter::{self, POWER};
use super::drugs;
use super::effects::{
    CUSTOM, Context, Effect, EffectKind, Limits, attribute_total, compile, critter_attribute_total,
    effective_limits, total,
};
use super::feeding;
use super::habits;
use super::limbs::{self, LimbAttribute};
use super::load;
use super::magic::{self, FETTER, SPIRIT};
use super::natural_magic::NaturalMagic;
use super::natural_weapons;
use super::pairs;
use super::people;
use super::qualities;
use super::resonance::{ECHO, SPRITE};
use super::two_forms;
use crate::model::rule_table::Rule;
use crate::model::said::{self, Said, name};
use crate::model::{
    attributes::{Attributes, RacialLimits},
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::{OwnedItem, find},
    magic::AdeptPower,
    qualities::Quality,
};
use crate::say;

/// Attributes an effect can change here. Essence, and the Magic and Resonance it burns, are worked
/// out by the edition's rules.
pub(super) const CODES: [&str; 9] = [
    "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG",
];

/// Something with a `<bonus>`.
struct Source<'a> {
    label: String,
    bonus: &'a Value,
    rating: f64,
    choice: &'a str,
    software: bool,
    power: Option<&'a AdeptPower>,
    /// Part of armor: what it adds against one kind of damage counts with that piece.
    armor: bool,
    /// Category of the drug it comes from.
    drug: Option<&'a str>,
    /// The player wrote it, so it adds to whatever the rest comes to.
    by_hand: bool,
}

fn push<'a>(
    out: &mut Vec<Source<'a>>,
    label: &str,
    data: &'a Value,
    rating: i32,
    choice: &'a str,
    wireless: bool,
) {
    for (field, on) in [("bonus", true), ("wirelessbonus", wireless)] {
        if let (true, Some(bonus @ Value::Object(_))) = (on, data.get(field)) {
            out.push(Source {
                label: label.to_string(),
                bonus,
                rating: f64::from(rating.max(1)),
                choice,
                software: data["category"] == "Skillsofts",
                power: None,
                armor: false,
                drug: None,
                by_hand: false,
            });
        }
    }
}

fn push_bonus<'a>(
    out: &mut Vec<Source<'a>>,
    label: &str,
    bonus: &'a Value,
    rating: i32,
    choice: &'a str,
) {
    out.push(Source {
        label: label.to_string(),
        bonus,
        rating: f64::from(rating.max(1)),
        choice,
        software: false,
        power: None,
        armor: false,
        drug: None,
        by_hand: false,
    });
}

fn from_item<'a>(item: &'a OwnedItem, wares: &[&OwnedItem], out: &mut Vec<Source<'a>>) {
    from_part(item, false, wares, out);
}

/// `awake`: it is in a stack of foci that is bonded.
fn from_part<'a>(
    item: &'a OwnedItem,
    awake: bool,
    wares: &[&OwnedItem],
    out: &mut Vec<Source<'a>>,
) {
    // Weapons and vehicles, and what is fitted to them, affect themselves and not the character.
    if drugs::is_drug(item) {
        return from_drug(item, out);
    }
    if !item.in_use() || matches!(item.file(), "vehicles" | "lifestyles") {
        return;
    }
    let awake = awake || item.bonded;
    let asleep = magic::is_focus(item) && !awake;
    if !asleep {
        by_hand(item, out);
    }
    if item.file() == "weapons" {
        return;
    }
    if matches!(item.kind.as_str(), SPIRIT | FETTER | SPRITE) {
        return;
    }
    if !asleep {
        let (data, choice) = (&item.data, item.choice.as_str());
        let start = out.len();
        match pairs::linked(item, wares) {
            Some(bonus) => push_bonus(out, &item.name, bonus, item.rating, choice),
            None => push(out, &item.name, data, item.rating, choice, item.wireless),
        }
        for source in &mut out[start..] {
            source.armor = item.file() == "armor";
        }
    }
    for child in &item.children {
        from_part(child, awake && magic::is_focus(item), wares, out);
    }
}

/// What the player wrote down for this one thing.
fn by_hand<'a>(item: &'a OwnedItem, out: &mut Vec<Source<'a>>) {
    let bonus = &item.by_hand.bonus;
    if bonus.is_object() {
        push_bonus(out, item.called(), bonus, item.rating, &item.choice);
        if let Some(source) = out.last_mut() {
            source.by_hand = true;
        }
    }
}

/// More of one quality than the game data ever brings. Ratings can come from a character file.
const MOST_COPIES: i64 = 50;

/// Drugs do nothing until taken.
fn from_drug<'a>(item: &'a OwnedItem, out: &mut Vec<Source<'a>>) {
    if !item.active {
        return;
    }
    let start = out.len();
    push(
        out,
        &item.name,
        &item.data,
        item.rating,
        &item.choice,
        false,
    );
    by_hand(item, out);
    // Qualities it gives for a while.
    for quality in item.data["brings"].as_array().into_iter().flatten() {
        for _ in 0..quality["rating"]
            .as_i64()
            .unwrap_or(1)
            .clamp(1, MOST_COPIES)
        {
            push(out, &item.name, quality, 1, "", false);
        }
    }
    for (power, rating, choice) in critter::given_by(item) {
        push(out, &item.name, power, rating, choice, false);
    }
    for source in &mut out[start..] {
        source.drug = Some(item.field("category"));
    }
}

/// Everything that can have effects. Entries saved before they carried their game data have none;
/// their `improvements` are applied separately.
fn sources(base: &CharacterBase) -> Vec<Source<'_>> {
    let mut out = vec![];
    if let Some(limits) = &base.racial_limits
        && let Some(bonus @ Value::Object(_)) = &limits.bonus
    {
        out.push(Source {
            label: limits.metatype.to_string(),
            bonus,
            rating: 1.0,
            choice: "",
            software: false,
            power: None,
            armor: false,
            drug: None,
            by_hand: false,
        });
    }
    let belongings = from_items(base);
    let bonuses: Vec<_> = belongings
        .iter()
        .map(|s| (s.label.as_str(), s.bonus))
        .collect();
    for q in base.qualities.iter().filter(|q| two_forms::counts(base, q)) {
        if let (Some(data), None) = (&q.data, qualities::off(q, &bonuses)) {
            push(&mut out, &q.name, data, 0, &q.choice, false);
            // What only the first of several levels does.
            let first = base.qualities.iter().find(|other| other.name == q.name);
            let once = &data["firstlevelbonus"];
            if once.is_object() && first.is_some_and(|first| std::ptr::eq(first, q)) {
                push_bonus(&mut out, &q.name, once, 1, &q.choice);
            }
        }
    }
    out.extend(belongings);
    for form in &base.complex_forms {
        if let Some(data) = &form.data {
            let (rating, choice) = (form.rating.into(), form.choice.as_str());
            push(&mut out, &form.name, data, rating, choice, false);
        }
    }
    // Last, because the rest can add to their levels.
    for p in &base.adept_powers {
        if let Some(data) = &p.data {
            let first = out.len();
            push(&mut out, &p.name, data, p.rating.into(), &p.choice, false);
            for source in &mut out[first..] {
                source.power = Some(p);
            }
        }
    }
    out
}

/// Bonuses of what the character carries and has built in.
fn from_items(base: &CharacterBase) -> Vec<Source<'_>> {
    let mut out = vec![];
    let wares = pairs::wares(&base.items);
    let raised = critter::raised(base);
    for item in base.items.iter().filter(|i| !pairs::unplugged(i)) {
        let first = out.len();
        from_item(item, &wares, &mut out);
        // What is built into it has its grade too, but was put in with it.
        let grade = item.grade.as_ref().filter(|_| item.in_use());
        if let Some((name, bonus)) = grade.map(|g| (&g.name, &g.bonus))
            && bonus.is_object()
        {
            let label = format!("{} ({name})", item.name);
            push_bonus(&mut out, &label, bonus, 1, "");
        }
        // Echoes go by the grade the character has now, not the one they were learned at.
        for source in out[first..].iter_mut().filter(|_| item.kind == ECHO) {
            source.rating = base.purchases.submersions.len().max(1) as f64;
        }
        for source in out[first..].iter_mut().filter(|_| item.kind == POWER) {
            source.rating += f64::from(raised.get(&item.name).copied().unwrap_or(0));
        }
    }
    for pair in pairs::pairs(&wares) {
        let item = pair.item;
        push_bonus(&mut out, &item.name, pair.bonus, item.rating, &item.choice);
    }
    out
}

pub(super) fn counts_by_hand(base: &CharacterBase, id: &str) -> bool {
    let bonus = find(&base.items, id).map(|i| &i.by_hand.bonus);
    let all = from_items(base);
    bonus.is_some_and(|bonus| all.iter().any(|s| std::ptr::eq(s.bonus, bonus)))
}

/// "Celerity: switched off by Muscle Toner"
fn switched_off(base: &CharacterBase) -> Vec<Said> {
    let belongings = from_items(base);
    let bonuses: Vec<_> = belongings
        .iter()
        .map(|s| (s.label.as_str(), s.bonus))
        .collect();
    let mut out = vec![];
    for q in &base.qualities {
        if let Some(by) = qualities::off(q, &bonuses) {
            out.push(say!(
                "{name}: switched off by {by}",
                name = said::name("qualities/qualities", &q.name),
                by = said::name("", by)
            ));
        }
    }
    out
}

/// Effects of the tags wanted only, with attributes at their natural values.
pub(super) fn effects_of(
    base: &CharacterBase,
    wanted: &dyn Fn(&str, &Value) -> bool,
) -> Vec<Effect> {
    let values = natural(&base.attributes);
    let mut out = vec![];
    for source in sources(base) {
        let Some(tags) = source.bonus.as_object() else {
            continue;
        };
        for (tag, payload) in tags {
            let nodes: Vec<&Value> = match payload {
                Value::Array(all) => all.iter().collect(),
                one => vec![one],
            };
            for node in nodes.into_iter().filter(|n| wanted(tag, n)) {
                let mut vars = vec![("Rating", source.rating)];
                vars.extend(values.iter().map(|(code, v)| (*code, f64::from(*v))));
                let context = Context {
                    edition: base.edition,
                    vars: vars.as_slice(),
                    choice: Some(source.choice),
                };
                // What can't be used is reported by `compute`.
                out.extend(compile(&json!({ tag.as_str(): node }), &context).effects);
            }
        }
    }
    out
}

/// Each thing that brings a Magic attribute, and what it says about it.
pub(super) fn magic_sources(base: &CharacterBase) -> Vec<NaturalMagic> {
    let all = |node: &Value| match node {
        Value::Array(all) => all.clone(),
        Value::Null => vec![],
        one => vec![one.clone()],
    };
    let number = |node: &Value| match node {
        Value::String(s) => s.parse::<f64>().ok(),
        other => other.as_f64(),
    };
    let mut out = vec![];
    for source in sources(base) {
        let bonus = source.bonus;
        let given = ["enableattribute", "addattribute"].map(|tag| all(&bonus[tag]));
        let given = given.iter().flatten().find(|n| n["name"] == "MAG");
        let Some(given) = given else {
            continue;
        };
        let rating = |key: &str, usual: u8| number(&given[key]).map_or(usual, |n| n as u8);
        let start = rating("val", rating("min", 1));
        let tabs = all(&bonus["enabletab"]["name"]);
        let tab = |wanted: &str| tabs.iter().any(|t| t == wanted);
        let penalty = number(&bonus["essencepenalty"]).unwrap_or(0.0);
        out.push(NaturalMagic {
            start,
            max: rating("max", 6),
            essence: (-penalty * 100.0).max(0.0) as u16,
            talent: tab("magician") || tab("adept") || !bonus["unlockskills"].is_null(),
            powers_only: tab("critter"),
        });
    }
    out
}

/// One thing or several of them.
fn all(node: Option<&Value>) -> Vec<Value> {
    match node {
        Some(Value::Array(all)) => all.clone(),
        Some(one) => vec![one.clone()],
        None => vec![],
    }
}

/// Weapons that come with something the character has: its own natural weapons, and the names of
/// others in the game data.
pub(super) fn weapons_given(base: &CharacterBase) -> (Vec<Value>, Vec<String>) {
    let (mut own, mut named) = (vec![], vec![]);
    let counted = base.qualities.iter();
    for q in counted.filter(|q| two_forms::counts(base, q)) {
        let data = q.data.as_ref();
        let list = data.and_then(|d| d.pointer("/naturalweapons/naturalweapon"));
        own.extend(all(list));
        // Named beside the bonus.
        let more = all(data.and_then(|d| d.get("addweapon")));
        named.extend(more.into_iter().filter_map(weapon_name));
    }
    let race = base.racial_limits.as_ref().and_then(|l| l.bonus.as_ref());
    for source in sources(base) {
        let natural = all(source.bonus.get("naturalweapon")).into_iter();
        let of_race = race.is_some_and(|race| std::ptr::eq(race, source.bonus));
        own.extend(natural.filter_map(|w| match of_race {
            true => two_forms::weapon(base, w),
            false => Some(w),
        }));
        let more = all(source.bonus.get("addweapon")).into_iter();
        named.extend(more.filter_map(weapon_name));
    }
    own.extend(natural_weapons::of(base));
    (own, named)
}

fn weapon_name(w: Value) -> Option<String> {
    w.get("name").unwrap_or(&w).as_str().map(str::to_string)
}

pub(super) fn natural_weapon_names(list: Option<&Value>) -> Vec<String> {
    all(list).into_iter().filter_map(weapon_name).collect()
}

/// Names of all weapons that come with a quality.
pub(super) fn weapon_names(q: &Quality) -> Vec<String> {
    let data = q.data.as_ref();
    let places = [
        "/naturalweapons/naturalweapon",
        "/bonus/naturalweapon",
        "/addweapon",
        "/bonus/addweapon",
    ];
    let named = |place| natural_weapon_names(data.and_then(|d| d.pointer(place)));
    places.into_iter().flat_map(named).collect()
}

/// Full limbs, with how many they stand for (None: every one of that kind), looking inside connectors for the limb attached to them.
fn limb(ware: &OwnedItem, edition: Edition) -> Option<(Option<u32>, &OwnedItem)> {
    if ware.kind != "cyberware/cyberwares" || ware.field("limbslot").is_empty() {
        return None;
    }
    let slots = match ware.field("limbslotcount") {
        "all" => None,
        slots => Some(slots.parse().unwrap_or(1).max(1)),
    };
    let inherits = edition != Edition::SR4
        && ware
            .data
            .get("inheritattributes")
            .is_some_and(|v| v != "False");
    let inner = |c: &&OwnedItem| inherits && c.in_use() && c.field("category") == "Cyberlimb";
    Some((slots, ware.children.iter().find(inner).unwrap_or(ware)))
}

/// Those that count for the character's attributes.
fn averaged_limbs(base: &CharacterBase, attribute: &str, effects: &[Effect]) -> Vec<LimbAttribute> {
    let rules = base.rules();
    limbs_where(base, attribute, effects, |slot| match slot {
        "skull" => rules.on(Rule::SkullCounts),
        "torso" => rules.on(Rule::TorsoCounts),
        _ => true,
    })
}

fn limbs_where(
    base: &CharacterBase,
    attribute: &str,
    effects: &[Effect],
    counts: impl Fn(&str) -> bool,
) -> Vec<LimbAttribute> {
    let all_of = |kind: &str| {
        let extra = effects.iter().filter(|e| e.name == kind).cloned();
        let extra: Vec<Effect> = extra.collect();
        2 + total(&extra, EffectKind::ExtraLimbs, base.edition).max(0.0) as u32
    };
    let installed = base.items.iter().filter(|i| i.in_use());
    let installed = installed.filter(|i| counts(i.field("limbslot")));
    let installed = installed.filter_map(|i| Some((i, limb(i, base.edition)?)));
    installed
        .map(|(ware, (slots, limb))| {
            let slots = slots.unwrap_or_else(|| all_of(ware.field("limbslot")));
            let parts = limb.children.iter().map(|p| (p.name.as_str(), p.rating));
            limbs::from_parts(attribute, slots, parts)
        })
        .collect()
}

/// Strength and Agility of a cyberlimb. None: it isn't one.
pub(super) fn limb_strength_and_agility(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
    ware: &OwnedItem,
) -> Option<(i32, i32)> {
    let edition = base.edition;
    let (slots, limb) = limb(ware, edition)?;
    let value = |code: &str, name: &str| {
        let parts = limb.children.iter().map(|p| (p.name.as_str(), p.rating));
        let own = natural(&base.attributes).into_iter().find(|a| a.0 == code);
        let own = own.map_or(0, |a| a.1);
        let range = metatype_limits(limits, code, own, edition);
        let range = effective_limits(effects, code, range);
        limbs::from_parts(name, slots.unwrap_or(1), parts).value(
            range.max as i32,
            range.aug as i32,
            base.rules(),
        )
    };
    Some((value("STR", "Strength"), value("AGI", "Agility")))
}

pub(super) fn natural(a: &Attributes) -> [(&'static str, u8); 12] {
    [
        ("BOD", a.body),
        ("AGI", a.agility),
        ("REA", a.reaction),
        ("STR", a.strength),
        ("CHA", a.charisma),
        ("INT", a.intuition),
        ("LOG", a.logic),
        ("WIL", a.willpower),
        ("EDG", a.edge),
        ("MAG", a.magic.unwrap_or(0)),
        ("RES", a.resonance.unwrap_or(0)),
        ("DEP", a.depth.unwrap_or(0)),
    ]
}

fn metatype_limits(
    limits: Option<&RacialLimits>,
    code: &str,
    value: u8,
    edition: Edition,
) -> Limits {
    let (min, max) = limits.map_or((0, value), |l| match code {
        "BOD" => l.body,
        "AGI" => l.agility,
        "REA" => l.reaction,
        "STR" => l.strength,
        "CHA" => l.charisma,
        "INT" => l.intuition,
        "LOG" => l.logic,
        "WIL" => l.willpower,
        _ => l.edge,
    });
    // A value above the maximum was allowed by something not recorded, so it stands.
    let max = f64::from(max.max(value));
    let aug = match (code, edition) {
        ("EDG", _) => max,
        (_, Edition::SR4) => (max * 1.5).floor(),
        _ => max + 4.0,
    };
    Limits {
        min: f64::from(min.min(value)),
        max,
        aug,
    }
}

/// Totals under one set of effects.
fn totals(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
) -> Vec<(&'static str, i32)> {
    let edition = base.edition;
    let extra = total(effects, EffectKind::ExtraLimbs, edition) as i32;
    let rules = base.rules();
    let limb_count = rules.get(Rule::LimbCount).unsigned_abs();
    let limb_count = limb_count.saturating_add_signed(extra);
    let mut out = vec![];
    for (code, value) in natural(&base.attributes) {
        if !CODES.contains(&code) {
            out.push((code, i32::from(value)));
            continue;
        }
        let range = metatype_limits(limits, code, value, edition);
        let points = f64::from(value) - range.min;
        let mut total = match limits.and_then(|l| l.critter.as_ref()) {
            Some(_) => critter_attribute_total(effects, code, points, range, rules),
            None => attribute_total(effects, code, points, range, rules),
        };
        let limb_attribute = match code {
            "AGI" => Some("Agility"),
            "STR" => Some("Strength"),
            "BOD" if edition == Edition::SR4 => Some("Body"),
            _ => None,
        };
        let limb_attribute = limb_attribute.filter(|_| !rules.on(Rule::IgnoreLimbs));
        if let Some(name) = limb_attribute {
            let range = effective_limits(effects, code, range);
            let (max, aug) = (range.max as i32, range.aug as i32);
            let limbs = averaged_limbs(base, name, effects);
            total = limbs::average(total, &limbs, limb_count, max, aug, rules);
        }
        out.push((code, total));
    }
    out
}

/// SR4: Agility and Reaction without what heavy armor takes from them.
pub fn without_encumbrance(c: &ComputedCharacter) -> (i32, i32) {
    let (base, a) = (&c.base, &c.computed_attributes);
    let mut effects = c.effects.clone();
    let worn = armor::worn_by(base, a.body.into(), a.strength.into(), &effects);
    for penalty in armor::encumbrance(worn) {
        if let Some(at) = effects.iter().position(|e| *e == penalty) {
            effects.remove(at);
        }
    }
    let all = totals(base, base.racial_limits.as_ref(), &effects);
    let of = |code: &str| all.iter().find(|(c, _)| *c == code).map_or(0, |v| v.1);
    (of("AGI"), of("REA"))
}

/// Agility as the rest of the body has it, whatever its limbs are.
pub(super) fn agility_without_limbs(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
) -> i32 {
    let own = base.attributes.agility;
    let range = metatype_limits(limits, "AGI", own, base.edition);
    let points = f64::from(own) - range.min;
    attribute_total(effects, "AGI", points, range, base.rules())
}

/// The Agility of the worse cyberleg. None: fewer than two legs are cyberware.
pub(super) fn agility_of_legs(
    base: &CharacterBase,
    limits: Option<&RacialLimits>,
    effects: &[Effect],
) -> Option<i32> {
    let legs = base.items.iter().filter(|i| i.in_use());
    let legs = legs.filter(|i| i.field("limbslot") == "leg");
    let mut covered = 0;
    let mut lowest = None;
    for leg in legs {
        // One that says "all" is a pair.
        covered += limb(leg, base.edition).map_or(0, |(slots, _)| slots.unwrap_or(2));
        let agility = limb_strength_and_agility(base, limits, effects, leg)?.1;
        lowest = Some(lowest.map_or(agility, |l: i32| l.min(agility)));
    }
    lowest.filter(|_| covered >= 2)
}

pub struct Sheet {
    pub attributes: Attributes,
    pub effects: Vec<Effect>,
    pub worn: Worn,
    /// What the game data says that isn't applied, worded for display.
    pub unapplied: Vec<Said>,
}

impl Sheet {
    pub fn total(&self, kind: EffectKind, edition: Edition) -> i32 {
        total(&self.effects, kind, edition) as i32
    }
}

pub fn compute(base: &CharacterBase, limits: Option<&RacialLimits>) -> Sheet {
    let sources = sources(base);
    let edition = base.edition;
    let compile_all = |values: &[(&str, i32)]| {
        let mut effects = vec![];
        let mut unapplied = vec![];
        let mut from_drugs = vec![];
        for s in &sources {
            let magic = base.attributes.magic.unwrap_or(0).into();
            let rating = s.power.map(|p| magic::power_level(p, &effects, magic));
            if rating == Some(0) {
                continue;
            }
            let mut vars = vec![("Rating", rating.map_or(s.rating, f64::from))];
            vars.extend(values.iter().map(|(code, v)| (*code, f64::from(*v))));
            let mut bonus = Cow::Borrowed(s.bonus);
            if s.by_hand {
                bonus.to_mut()["@unique"] = json!(CUSTOM);
            }
            let mut compiled = compile(
                &bonus,
                &Context {
                    edition,
                    vars: vars.as_slice(),
                    choice: Some(s.choice),
                },
            );
            let missing = compiled.choices_needed.iter();
            let missing = missing.map(|tag| say!("{tag}: nothing was chosen", tag));
            let problems = compiled.problems.into_iter();
            let problems = problems.chain(missing).map(|problem| {
                say!(
                    "{name}: {problem}",
                    name = name("", s.label.as_str()),
                    problem
                )
            });
            unapplied.extend(problems);
            if s.armor {
                let elsewhere = EffectKind::SpecialArmor;
                compiled.effects.retain(|e| e.kind != elsewhere);
            }
            for e in &mut compiled.effects {
                e.source = s.label.clone();
                // SR4 skill software only names its skill; the rating is the item's.
                if s.software && e.kind == EffectKind::Skill {
                    (e.kind, e.value) = (EffectKind::Activesoft, s.rating);
                }
                if s.software && edition == Edition::SR4 && e.kind == EffectKind::Choice {
                    (e.kind, e.value) = (EffectKind::Knowsoft, s.rating);
                    if s.label.starts_with("Linguasoft") {
                        e.detail = "Language".to_string();
                    }
                }
                let attribute = matches!(
                    e.kind,
                    EffectKind::Attribute | EffectKind::ReplaceAttributeLimits
                );
                let essence = edition == Edition::SR4 && e.name == "ESS";
                if attribute && !essence && !CODES.iter().any(|c| c.eq_ignore_ascii_case(&e.name)) {
                    unapplied.push(say!(
                        "{name}: changes to {attribute} aren't applied",
                        name = name("", s.label.as_str()),
                        attribute = e.name.as_str()
                    ));
                }
            }
            if let Some(category) = s.drug {
                let own = effects.len()..effects.len() + compiled.effects.len();
                from_drugs.extend(own.map(|i| (i, category.to_string())));
            }
            effects.extend(compiled.effects);
        }
        drugs::strengthen(&mut effects, &from_drugs);
        effects.extend(super::effects::skills::by_name(&base.qualities));
        effects.extend(changed::effects(base));
        effects.extend(feeding::effects(base));
        effects.extend(habits::effects(base));
        let rules = base.rules();
        let full = limbs_where(base, "Agility", &effects, |slot| match slot {
            "skull" => rules.on(Rule::SkullForSeekers),
            "torso" => rules.on(Rule::TorsoForSeekers),
            _ => true,
        });
        let full = full.iter().map(|l| l.slots).sum();
        effects.extend(limbs::seeker_effects(&effects, full));
        let value = |code: &str| values.iter().find(|(c, _)| *c == code).map_or(0, |v| v.1);
        let worn = armor::worn_by(base, value("BOD"), value("STR"), &effects);
        effects.extend(armor::encumbrance(worn));
        effects.extend(load::effects(base, value("STR")));
        (effects, unapplied, worn)
    };
    let start = natural(&base.attributes).map(|(code, v)| (code, i32::from(v)));
    let (mut effects, mut unapplied, mut worn) = compile_all(&start);
    let mut values = totals(base, limits, &effects);
    // Some bonuses depend on augmented attributes, so repeat until nothing changes. Data that
    // never settles is reported instead of looping.
    let mut settled = values == start;
    for _ in 0..10 {
        if settled {
            break;
        }
        (effects, unapplied, worn) = compile_all(&values);
        let next = totals(base, limits, &effects);
        settled = next == values;
        values = next;
    }
    if !settled {
        unapplied.push(say!(
            "bonuses that depend on each other don't settle on a value"
        ));
    }
    let more = [
        switched_off(base),
        armor::problems(base),
        load::problems(base),
        drugs::problems(base),
        natural_weapons::problems(base),
        people::problems(base),
    ];
    unapplied.extend(more.into_iter().flatten());
    unapplied.dedup();

    let get = |code: &str| {
        let found = values.iter().find(|(c, _)| *c == code);
        found.map_or(0, |(_, v)| (*v).clamp(0, 255) as u8)
    };
    let attributes = Attributes {
        body: get("BOD"),
        agility: get("AGI"),
        reaction: get("REA"),
        strength: get("STR"),
        charisma: get("CHA"),
        intuition: get("INT"),
        logic: get("LOG"),
        willpower: get("WIL"),
        edge: get("EDG"),
        ..base.attributes.clone()
    };
    Sheet {
        attributes,
        effects,
        worn,
        unapplied,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{attributes::Metatype, qualities::Quality};

    pub(crate) fn base(edition: Edition) -> CharacterBase {
        let json = json!({
            "id": "", "campaign_id": "", "name": "", "edition": edition,
            "metatype": Metatype::Human,
            "attributes": {
                "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
                "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
                "magic": null, "resonance": null,
            },
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": null,
        });
        serde_json::from_value(json).unwrap()
    }

    fn ware(name: &str, rating: i32, bonus: Value) -> OwnedItem {
        OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            name: name.to_string(),
            rating,
            data: json!({ "bonus": bonus }),
            ..Default::default()
        }
    }

    #[test]
    fn a_character_without_items_is_unchanged() {
        let sheet = compute(&base(Edition::SR5), None);
        assert_eq!(sheet.attributes.agility, 3);
        assert!(sheet.effects.is_empty() && sheet.unapplied.is_empty());
    }

    #[test]
    fn a_drug_cannot_bring_a_quality_without_end() {
        let mut c = base(Edition::SR5);
        let bonus = json!({"attribute": {"name": "BOD", "val": "1"}});
        c.items.push(OwnedItem {
            name: "Endless".to_string(),
            kind: "drugs/drugs".to_string(),
            active: true,
            data: json!({"brings": [{"name": "Again", "rating": 60_000, "bonus": bonus}]}),
            ..Default::default()
        });
        assert!(sources(&c).len() <= MOST_COPIES as usize + 2);
    }

    #[test]
    fn a_drug_in_the_pocket_does_nothing() {
        let mut c = base(Edition::SR5);
        let bonus = json!({"attribute": {"name": "REA", "value": "1"}});
        let mut jazz = ware("Jazz", 0, bonus);
        jazz.kind = "drugs/drugs".to_string();
        jazz.equipped = true;
        c.items.push(jazz);
        assert_eq!(compute(&c, None).attributes.reaction, 3);
    }

    #[test]
    fn bonuses_count_only_while_in_use() {
        let bonus = json!({"specificattribute": {"name": "AGI", "val": "Rating"}});
        let mut character = base(Edition::SR5);
        character.items = vec![ware("Muscle Replacement", 2, bonus.clone())];
        assert_eq!(compute(&character, None).attributes.agility, 5);
        character.items[0].equipped = false;
        assert_eq!(compute(&character, None).attributes.agility, 3);

        let focus = OwnedItem {
            kind: "gear/gears".to_string(),
            data: json!({"category": "Foci", "bonus": bonus}),
            ..Default::default()
        };
        character.items = vec![focus];
        assert_eq!(compute(&character, None).attributes.agility, 3);
        character.items[0].bonded = true;
        assert_eq!(compute(&character, None).attributes.agility, 4);
    }

    #[test]
    fn bonuses_see_what_other_bonuses_did() {
        let mut character = base(Edition::SR5);
        let strong = json!({"specificattribute": {"name": "STR", "val": "2"}});
        let quick = json!({"specificattribute": {"name": "REA", "val": "STR - 3"}});
        character.items = vec![ware("Quick", 0, quick), ware("Strong", 0, strong)];
        let a = compute(&character, None).attributes;
        assert_eq!((a.strength, a.reaction), (5, 5));
    }

    #[test]
    fn bonuses_that_chase_each_other_are_reported() {
        let mut character = base(Edition::SR5);
        // Each makes the other swap between two values.
        let one = json!({"specificattribute": {"name": "STR", "val": "3 - REA"}});
        let two = json!({"specificattribute": {"name": "REA", "val": "STR - 2"}});
        character.items = vec![ware("One", 0, one), ware("Two", 0, two)];
        let sheet = compute(&character, None);
        assert!(sheet.unapplied.iter().any(|u| u.contains("don't settle")));
    }

    #[test]
    fn what_is_not_applied_is_named() {
        let mut character = base(Edition::SR5);
        character.qualities = vec![Quality {
            name: "Odd".to_string(),
            data: Some(json!({"bonus": {
                "madeuptag": "1", "specificattribute": {"name": "MAG", "val": "1"},
            }})),
            ..Default::default()
        }];
        let unapplied = compute(&character, None).unapplied;
        assert_eq!(unapplied.len(), 2, "{unapplied:?}");
        assert!(unapplied.iter().all(|u| u.starts_with("Odd: ")));
    }

    #[test]
    fn drugs_and_implants_give_the_most_dice_of_either() {
        let mut c = base(Edition::SR5);
        let item = |kind: &str, bonus: Value| OwnedItem {
            name: kind.to_string(),
            kind: kind.to_string(),
            active: true,
            data: json!({ "bonus": bonus }),
            ..Default::default()
        };
        let wires = json!({"initiativepass": {"@precedence": "0", "$text": "1"}});
        let wires = item("cyberware/cyberwares", wires);
        let jazz = item("drugs/drugs", json!({"initiativedice": "2"}));
        for (items, dice) in [
            (vec![wires.clone()], 1),
            (vec![wires.clone(), jazz.clone()], 2),
            (vec![wires, jazz.clone(), jazz], 2),
        ] {
            c.items = items;
            let sheet = compute(&c, None);
            assert_eq!(sheet.total(EffectKind::InitiativeDice, Edition::SR5), dice);
        }
    }

    #[test]
    fn more_legs_widen_the_average() {
        let mut c = base(Edition::SR5);
        c.attributes.agility = 5;
        let enhanced = json!({"category": "Cyberlimb Enhancement"});
        let part = |name: &str, rating| OwnedItem {
            name: name.to_string(),
            kind: "cyberware/cyberwares".to_string(),
            rating,
            data: enhanced.clone(),
            ..Default::default()
        };
        let mut legs = part("Centaur Legs", 0);
        legs.data = json!({"limbslot": "leg", "limbslotcount": "all",
            "bonus": {"addlimb": {"@precedence": "0", "limbslot": "leg", "val": "2"}}});
        legs.children = vec![part("Customized Agility", 5), part("Enhanced Agility", 3)];
        c.items = vec![legs];
        // Four legs at 8 and four other limbs at 5, over eight.
        assert_eq!(compute(&c, None).attributes.agility, 7);
        c.items[0].stored = "At home".to_string();
        assert_eq!(compute(&c, None).attributes.agility, 5);
    }

    #[test]
    fn pairs_and_linked_implants_do_more() {
        let mut c = base(Edition::SR5);
        let arm = |side: &str| OwnedItem {
            id: side.to_string(),
            name: "Lower Arm".to_string(),
            kind: "cyberware/cyberwares".to_string(),
            choice: side.to_string(),
            data: json!({"pairbonus": {"conditionmonitor": {"physical": "1"}}}),
            ..Default::default()
        };
        c.items = vec![arm("Left"), arm("Right")];
        let monitor =
            |c: &CharacterBase| compute(c, None).total(EffectKind::PhysicalMonitor, Edition::SR5);
        assert_eq!(monitor(&c), 1);
        c.items.pop();
        assert_eq!(monitor(&c), 0);

        let wires = |name: &str, other: &str| OwnedItem {
            id: name.to_string(),
            name: name.to_string(),
            kind: "cyberware/cyberwares".to_string(),
            rating: 2,
            wireless: true,
            data: json!({
                "bonus": {"specificattribute": {"@precedence": "0", "name": "REA", "val": "Rating"}},
                "wirelesspairinclude": {"@includeself": "False", "name": other},
                "wirelesspairbonus": {"@mode": "replace", "specificattribute":
                    {"@precedence": "1", "name": "REA", "val": "Rating"}},
            }),
            ..Default::default()
        };
        c.items = vec![wires("Wired Reflexes", "Reaction Enhancers")];
        assert_eq!(compute(&c, None).attributes.reaction, 5);
        c.items.push(wires("Reaction Enhancers", "Wired Reflexes"));
        assert_eq!(compute(&c, None).attributes.reaction, 7);
    }
}
