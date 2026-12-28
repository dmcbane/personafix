//! What an Awakened character can do: drain, spells, spirits, adept powers, foci and initiation.
//! Rules are in section 2 of `docs/parity/creation-sr4.md` and `creation-sr5.md`, and section 3 of
//! `effects-sr4.md` and `effects-sr5.md`.

use crate::model::said::{IntoArg, Said, decimal, k, name, word};
use crate::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    allies::{self, Allies},
    arts,
    effects::{Effect, EffectKind, Limits, effective_limits, stack, total},
    expr,
    magic_prices::{self, MagicPrices},
    natural_magic,
    pools::attribute,
    quickening,
    requirements::{Facts, check},
    resonance::PersonaInitiative,
    sheet::natural,
    spell_limits,
};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::{Rule, Rules};
use crate::model::{
    attributes::RacialLimits,
    build::BuildSettings,
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, GradeStep, MagicTradition, Spell, SpellCategory},
    qualities::{GRANTED, Quality},
};
use crate::rules::sr5_karma::{special_after_loss, special_start};

/// Nuyen for a grade of initiation taken with schooling.
pub const SCHOOLING: i64 = 10_000;

pub const TRADITION: &str = "traditions/traditions";
pub const MENTOR: &str = "mentors/mentors";
pub const SPIRIT: &str = "traditions/spirits";
/// Fitted in a spirit that is fettered.
pub const FETTER: &str = "traditions/fettering";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Magic {
    /// The attributes that resist drain. Empty: no tradition says.
    pub drain_attributes: Vec<String>,
    /// What each spirit is called on for, and the spirits it can summon.
    pub spirits: Vec<SpiritType>,
    /// In the order of the character's spells.
    pub spells: Vec<Casting>,
    /// Hundredths of a power point. None: not an adept.
    pub power_points: Option<PowerPoints>,
    /// In the order of the character's powers.
    pub powers: Vec<PowerLevel>,
    /// Magic that counts for spells and spirits.
    pub magician: i32,
    /// SR5: the arts that still bring a lesson along.
    #[serde(default)]
    pub open_arts: Vec<String>,
    pub foci: Vec<FocusCost>,
    /// Karma for the next grade of initiation, by the number of discounts taken.
    pub next_grade: Vec<i32>,
    /// Karma for another spell, ritual and preparation in play.
    pub new_spell: [i32; 3],
    /// The only metamagics that can be learned at some grades.
    #[serde(default)]
    pub metamagics: Vec<(i32, String)>,
    /// Outside of the body. None: the character has no Magic.
    #[serde(default)]
    pub astral: Option<PersonaInitiative>,
    #[serde(default)]
    pub prices: MagicPrices,
    #[serde(default)]
    pub reagents: Vec<ReagentStock>,
    /// Least and most karma to quicken a spell, by Force from 1 on. Empty: the character can't.
    #[serde(default)]
    pub quickening: Vec<(i32, i32)>,
    #[serde(default)]
    pub allies: Allies,
}

/// Reagents the character has (SR5 p. 316).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReagentStock {
    pub item_id: String,
    pub name: String,
    /// The tradition they are for. Empty: nobody said.
    pub tradition: String,
    pub drams: f64,
    /// Drams they count as: those of another tradition work at half strength.
    pub strength: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpiritType {
    /// The category of spells it helps with. Empty: none, or SR4.
    pub category: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Casting {
    pub id: String,
    /// The spell's.
    pub name: String,
    pub skill: String,
    /// None: the character can't cast it.
    pub pool: Option<i32>,
    /// Drain with everything that changes it, such as "F-1".
    pub drain: String,
    /// Drain at Force 1, 2 and so on, to twice Magic. Empty: it doesn't go by Force.
    pub drain_by_force: Vec<i32>,
    /// Added to the damage.
    pub damage_bonus: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PowerPoints {
    pub available: i32,
    pub used: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PowerLevel {
    pub id: String,
    /// Levels it works at, free ones included.
    pub level: i32,
    pub free: i32,
    /// Hundredths of a power point.
    pub cost: i32,
    /// The character's Way makes it cheaper, if the player wants.
    pub can_discount: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FocusCost {
    pub item_id: String,
    pub name: String,
    pub force: i32,
    pub bonded: bool,
    /// Karma to bond it.
    pub karma: i32,
    /// Ids of the other foci stacked with it. Its name, Force and karma are those of all.
    #[serde(default)]
    pub stacked: Vec<String>,
}

pub fn of(c: &ComputedCharacter) -> Magic {
    let powers = powers(c);
    Magic {
        drain_attributes: drain_attributes(&c.base),
        spirits: spirits(c),
        spells: c.base.spells.iter().map(|s| casting(c, s)).collect(),
        power_points: is_adept(c.base.magic_tradition).then(|| power_points(c, &powers)),
        powers,
        magician: magician_magic(c),
        open_arts: arts::open(&c.base),
        foci: foci(c),
        next_grade: next_grade(&c.base),
        new_spell: SPELL_KINDS
            .map(|kind| one_spell_karma(c, kind, c.base.rules().get(Rule::SpellKarma))),
        metamagics: spell_limits::metamagics(&c.effects),
        astral: astral(c),
        prices: magic_prices::of(c),
        reagents: reagents(&c.base),
        allies: allies::of(c),
        quickening: match quickening::can(c) {
            true => (1..=2 * attribute(c, "MAG"))
                .filter_map(|force| quickening::karma(c.base.edition, force))
                .collect(),
            false => vec![],
        },
    }
}

/// Only SR5 has reagents that are for a tradition.
fn reagents(base: &CharacterBase) -> Vec<ReagentStock> {
    let own: Vec<&str> = all_of(base, TRADITION).map(|t| t.name.as_str()).collect();
    let mut out = vec![];
    let mut left: Vec<&OwnedItem> = base.items.iter().rev().collect();
    while let Some(item) = left.pop() {
        left.extend(item.children.iter().rev());
        let asks = item.data["bonus"].get("selecttradition").is_some();
        if !asks || !item.name.contains("Reagents") || item.quantity <= 0.0 {
            continue;
        }
        let tradition = item.choice.trim();
        let foreign = !tradition.is_empty() && !own.is_empty() && !own.contains(&tradition);
        out.push(ReagentStock {
            item_id: item.id.clone(),
            name: item.name.clone(),
            tradition: tradition.to_string(),
            drams: item.quantity,
            strength: item.quantity / if foreign { 2.0 } else { 1.0 },
        });
    }
    out
}

fn astral(c: &ComputedCharacter) -> Option<PersonaInitiative> {
    c.computed_attributes.magic.filter(|m| *m > 0)?;
    // Only full magicians project. Without a talent on record, as in some older characters, it isn't
    // known not to be one.
    let magician = matches!(
        c.base.magic_tradition,
        // An explorer's book came after that rule, and we don't have it to look it up.
        None | Some(MagicTradition::Magician | MagicTradition::Explorer)
    );
    if !magician || natural_magic::dormant(&c.base).is_some() {
        return None;
    }
    Some(PersonaInitiative {
        name: "Astral".to_string(),
        score: 2 * i32::from(c.computed_attributes.intuition),
        dice: match c.base.edition {
            Edition::SR4 => 3,
            _ => c.base.rules().astral_dice(),
        },
    })
}

fn next_grade(base: &CharacterBase) -> Vec<i32> {
    let grade = base.purchases.initiations.len() as u8 + 1;
    let steps = [
        (false, false, false),
        (false, true, false),
        (true, true, false),
        (true, true, true),
    ];
    let most = if base.edition == Edition::SR4 { 3 } else { 4 };
    let steps = steps[..most].iter();
    let steps = steps.map(|&(group, ordeal, schooling)| GradeStep {
        group,
        ordeal,
        schooling,
    });
    steps.map(|s| grade_karma(base.rules(), grade, s)).collect()
}

fn is_adept(tradition: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(tradition, Some(Adept | MysticAdept))
}

/// The ones of a kind the character has, whatever their edition calls it.
pub(super) fn all_of<'a>(
    base: &'a CharacterBase,
    kind: &'a str,
) -> impl Iterator<Item = &'a OwnedItem> {
    base.items.iter().filter(move |i| i.kind == kind)
}

pub(super) fn list(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None => vec![],
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
    }
}

// -- Tradition --

/// The attributes added up against drain.
pub fn drain_attributes(base: &CharacterBase) -> Vec<String> {
    resisting_attributes(base, TRADITION)
}

/// The same for a tradition or a stream.
pub(super) fn resisting_attributes(base: &CharacterBase, kind: &str) -> Vec<String> {
    let Some(tradition) = all_of(base, kind).next() else {
        return vec![];
    };
    // A tradition of the player's own leaves them to be picked.
    let drain = match tradition.field("drain") {
        "" => tradition.choice.as_str(),
        drain => drain,
    };
    let codes = drain.split('+').map(|c| c.trim().trim_matches(['{', '}']));
    let codes = codes.filter(|c| !c.is_empty());
    codes.map(str::to_string).collect()
}

fn spirits(c: &ComputedCharacter) -> Vec<SpiritType> {
    let mut out: Vec<SpiritType> = vec![];
    let mut add = |category: &str, name: &str| {
        if !name.is_empty() && !out.iter().any(|s| s.name == name) {
            out.push(SpiritType {
                category: category.to_string(),
                name: name.to_string(),
            });
        }
    };
    for tradition in all_of(&c.base, TRADITION) {
        let given = &tradition.data["spirits"];
        for one in list(given.get("spirit")) {
            add("", one.as_str().unwrap_or(""));
        }
        for category in &SpellCategory::ALL[..5] {
            let field = format!("spirit{}", category.name().to_lowercase());
            add(category.name(), given[field].as_str().unwrap_or(""));
        }
    }
    let named = |kind| c.effects.iter().filter(move |e: &&Effect| e.kind == kind);
    let only: Vec<&str> = named(EffectKind::OnlySpiritType)
        .map(|e| e.name.as_str())
        .collect();
    for e in named(EffectKind::SpiritType) {
        add("", &e.name);
    }
    // Some are called with a ritual of their own.
    for data in c.base.spells.iter().filter_map(|s| s.data.as_ref()) {
        for node in list(data["bonus"].get("addspirit")) {
            for one in list(node.get("spirit")) {
                add("", one.as_str().unwrap_or(""));
            }
        }
    }
    if !only.is_empty() {
        out.retain(|s| only.contains(&s.name.as_str()));
        for name in only {
            if !out.iter().any(|s| s.name == name) {
                let name = name.to_string();
                out.push(SpiritType {
                    name,
                    ..Default::default()
                });
            }
        }
    }
    out
}

// -- Magic of a mystic adept --

/// Magic a mystic adept uses for powers: chosen, or as much as the powers need.
pub fn adept_share(c: &ComputedCharacter) -> i32 {
    let base = &c.base;
    let magic = attribute(c, "MAG");
    match base.magic_tradition {
        Some(MagicTradition::Adept) => magic,
        Some(MagicTradition::MysticAdept) if c.base.rules().on(Rule::SecondMagic) => {
            second_magic(c)
        }
        Some(MagicTradition::MysticAdept) => adept_points(c).min(magic),
        _ => 0,
    }
}

/// Power points a mystic adept has bought or set aside. With a second Magic for them, its value
/// before anything is lost.
pub fn adept_points(c: &ComputedCharacter) -> i32 {
    let base = &c.base;
    let chosen = base.purchases.power_points;
    let chosen = chosen.unwrap_or_else(|| points_needed(c));
    match base.rules().on(Rule::SecondMagic) {
        true => chosen.max(start(base)).into(),
        false => chosen.into(),
    }
}

/// SR5: Magic before any was bought.
fn start(base: &CharacterBase) -> u8 {
    let build = base.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(base.edition));
    special_start(base, &build).unwrap_or(0)
}

/// What a mystic adept's second Magic comes to.
fn second_magic(c: &ComputedCharacter) -> i32 {
    let base = &c.base;
    let (value, start) = (adept_points(c) as u8, start(base));
    let loss = base.essence().magic_loss;
    let usual = || special_after_loss(value, start, loss);
    let grades = base.purchases.initiations.len();
    let left = base.rules().after_loss(value, grades, loss, usual);
    left.into()
}

/// The highest a mystic adept's second Magic can be.
pub(super) fn second_magic_most(base: &CharacterBase) -> i32 {
    i32::from(start(base)).max(6) + base.purchases.initiations.len() as i32
}

/// Whole points of Magic or karma that pay for the powers, beyond the points that came free.
pub fn points_needed(c: &ComputedCharacter) -> u8 {
    let missing = power_cost(c) - bonus_points(c);
    u8::try_from((missing.max(0) + 99) / 100).unwrap_or(u8::MAX)
}

/// Magic for skills, spells and spirits. An SR4 mystic adept divides it between those and powers.
pub fn magician_magic(c: &ComputedCharacter) -> i32 {
    let magic = attribute(c, "MAG");
    let divided = c.base.edition == Edition::SR4
        && c.base.magic_tradition == Some(MagicTradition::MysticAdept);
    match divided {
        true => magic - adept_share(c),
        false => magic,
    }
}

/// What bonuses add to an SR5 character's Magic.
fn magic_bonus(c: &ComputedCharacter) -> i32 {
    let bonuses = c.effects.iter().filter(|e| {
        c.base.edition == Edition::SR5 && e.kind == EffectKind::Attribute && e.name == "MAG"
    });
    bonuses.map(|e| e.value).sum::<f64>() as i32
}

/// Spirits that are stronger than the character could call: Force up to Magic when it is made, and
/// twice that in play.
pub fn too_strong(c: &ComputedCharacter, new: bool) -> Vec<(&'static str, Said)> {
    if c.computed_attributes.magic.is_none() {
        return vec![];
    }
    let rules = c.base.rules();
    let all = rules.on(Rule::SpiritForceByTotal) || rules.on(Rule::SpiritForceWithBonuses);
    let magic = match all {
        true => attribute(c, "MAG"),
        false => magician_magic(c) - magic_bonus(c),
    };
    let most = if new { magic } else { 2 * magic };
    let strong = all_of(&c.base, SPIRIT).filter(|s| s.rating > most);
    let message = |s: &OwnedItem| {
        say!(
            "{name} has Force {rating}; Magic allows {most}",
            name = name(&s.kind, &s.name),
            rating = &s.rating,
            most
        )
    };
    strong.map(|s| ("spirits", message(s))).collect()
}

// -- Spells --

fn casting(c: &ComputedCharacter, spell: &Spell) -> Casting {
    let sr4 = c.base.edition == Edition::SR4;
    let field = |name: &str| {
        let value = spell.data.as_ref().and_then(|d| d.get(name));
        value.and_then(Value::as_str).unwrap_or("")
    };
    let skill = match (field("useskill"), spell.category) {
        (named, _) if !named.is_empty() => named,
        (_, SpellCategory::Rituals) => "Ritual Spellcasting",
        (_, SpellCategory::Enchantments) => "Artificing",
        _ if spell.alchemical => "Alchemy",
        _ if spell.barehanded => "Unarmed Combat",
        _ => "Spellcasting",
    };
    let category = spell.category.name();
    let of_kind = |kind| {
        let mine = c.effects.iter();
        mine.filter(move |e: &&Effect| e.kind == kind)
    };

    let known = c.pools.skills.iter().find(|s| s.name == skill);
    let pool = known.and_then(|s| {
        let special = s.specializations.iter().filter(|x| x.name == category);
        let special: i32 = special.map(|x| i32::from(x.bonus)).max().unwrap_or(0);
        let dice = match spell.barehanded {
            true => (s.rating > 0).then_some(s.rating + s.bonus + attribute(c, "MAG")),
            false => s.pool,
        };
        dice.map(|d| d + special)
    });
    // Only one focus helps with a test, and a power focus is in the skill already.
    let power_focus = of_kind(EffectKind::SkillAttribute)
        .filter(|e| e.name == "MAG" && e.group.as_deref() == Some("precedence0"))
        .fold(0.0, |best: f64, e| best.max(e.value));
    let dice = of_kind(EffectKind::SpellCategory)
        .filter(|e| e.name == category && (e.condition.is_empty() || !spell.alchemical))
        .map(|e| {
            let focus = |g: &str| g == "precedence0" || g.ends_with("spellfocus");
            let value = match e.group.as_deref().is_some_and(focus) {
                true => (e.value - power_focus).max(0.0),
                false => e.value,
            };
            (value, e.group.as_deref())
        });
    let id = field("id");
    let named = |e: &&Effect| e.name == spell.name || (!id.is_empty() && e.name == id);
    let own = of_kind(EffectKind::SpellDice).filter(named);
    let bonus = stack(dice, c.base.edition) as i32 + own.map(|e| e.value as i32).max().unwrap_or(0);

    let described = |e: &&Effect| fits_descriptors(&e.name, &spell.descriptors);
    let sum = |found: &mut dyn Iterator<Item = &Effect>| found.map(|e| e.value).sum::<f64>();
    let of_category = |e: &&Effect| e.name == category;
    let mut change = sum(&mut of_kind(EffectKind::DrainValue).filter(|e| e.name.is_empty()));
    change += sum(&mut of_kind(EffectKind::DrainValue).filter(named));
    change += sum(&mut of_kind(EffectKind::CategoryDrain).filter(of_category));
    change += sum(&mut of_kind(EffectKind::DescriptorDrain).filter(described));
    if spell.extended {
        change += 2.0;
    }
    if !sr4 && spell.limited {
        change -= 2.0;
    }
    let damage = sum(&mut of_kind(EffectKind::CategoryDamage).filter(of_category))
        + sum(&mut of_kind(EffectKind::DescriptorDamage).filter(described));

    let (drain, drain_by_force) = drain(c, spell, change);
    Casting {
        id: spell.id.clone(),
        name: spell.name.clone(),
        skill: skill.to_string(),
        pool: pool.map(|p| (p + bonus).max(0)),
        drain,
        drain_by_force,
        damage_bonus: damage as i32,
    }
}

/// "Direct,NOT(Area)": described as direct and not as area.
fn fits_descriptors(wanted: &str, descriptors: &str) -> bool {
    let has = |name: &str| descriptors.split(',').any(|d| d.trim() == name);
    wanted.split(',').map(str::trim).all(|w| {
        let not = w.strip_prefix("NOT(").and_then(|w| w.strip_suffix(')'));
        not.map_or_else(|| has(w), |w| !has(w))
    })
}

fn drain(c: &ComputedCharacter, spell: &Spell, change: f64) -> (String, Vec<i32>) {
    let (least, times) = match c.base.edition {
        Edition::SR4 => (1.0, 1.0),
        _ if spell.barehanded => (4.0, 2.0),
        _ => (2.0, 1.0),
    };
    let most = 2 * magician_magic(c);
    let (text, by_force) = by_strength(&spell.drain, 'F', change, least / times, most);
    let text = match text.parse::<f64>() {
        _ if times == 1.0 || by_force.is_empty() => text,
        Ok(fixed) => (fixed * times).to_string(),
        Err(_) if spell.drain.starts_with('F') => format!("2×({text})"),
        Err(_) => text,
    };
    let by_force = by_force.into_iter().map(|d| d * times as i32);
    (text, by_force.collect())
}

/// Drain or fading with what changes it, as text such as "F-1", and at each Force or level to
/// `most`. The letter stands for that. Empty: it doesn't go by it.
pub(super) fn by_strength(
    formula: &str,
    letter: char,
    change: f64,
    least: f64,
    most: i32,
) -> (String, Vec<i32>) {
    let name = letter.to_string();
    let at = |strength: i32| {
        let vars = [(name.as_str(), f64::from(strength))];
        let value = expr::evaluate(formula, &vars).ok()?;
        Some((value.floor() + change).max(least) as i32)
    };
    // "Special", or a part that depends on what the spell is cast against.
    if at(1).is_none() {
        let text = match change as i32 {
            0 => formula.to_string(),
            n => format!("{formula} {n:+}"),
        };
        return (text, vec![]);
    }
    let number: Option<f64> = formula.trim_start_matches(letter).parse().ok();
    let shift = match number {
        _ if formula == name => Some(change),
        Some(n) if formula.starts_with(letter) => Some(n + change),
        _ => None,
    };
    let text = match shift {
        Some(0.0) => name.clone(),
        Some(n) => format!("{letter}{n:+}"),
        None if number.is_some() => at(1).unwrap_or(0).to_string(),
        None if change != 0.0 => format!("{formula}{change:+}"),
        None => formula.to_string(),
    };
    (text, (1..=most).filter_map(at).collect())
}

/// Spells that cost no karma beyond those the priority gives: any, and those cast by touch.
pub fn free_spells(c: &ComputedCharacter) -> (i32, i32) {
    let (mut any, mut touch) = (0, 0);
    for e in c
        .effects
        .iter()
        .filter(|e| e.kind == EffectKind::FreeSpells)
    {
        let skill = c.base.skills.iter().find(|s| s.name == e.name);
        let count = match skill {
            Some(skill) => {
                let used = |name: &str| {
                    let mut all = c.base.spells.iter();
                    all.any(|s| s.category.name() == name)
                };
                let special = skill.specializations.iter().filter(|s| used(&s.name));
                i32::from(skill.rating) + special.count() as i32
            }
            None => attribute(c, &e.name),
        };
        let limits: Vec<&str> = e.condition.split(',').map(str::trim).collect();
        let count = match limits.contains(&"half") {
            true => (count + 1) / 2,
            false => count,
        };
        match limits.contains(&"touchonly") {
            true => touch += count,
            false => any += count,
        }
    }
    (any, touch)
}

const SPELL_KINDS: [&str; 3] = ["Spells", "Rituals", "Preparations"];

fn one_spell_karma(c: &ComputedCharacter, kind: &str, each: i32) -> i32 {
    let change = c
        .effects
        .iter()
        .filter(|e| e.kind == EffectKind::SpellKarma);
    let change = change.filter(|e| e.name.is_empty() || e.name == kind);
    (each + change.map(|e| e.value as i32).sum::<i32>()).max(0)
}

/// Karma for the spells beyond the free ones, of which the priority gives `granted`.
pub fn spell_karma(c: &ComputedCharacter, granted: i32, each: i32) -> i32 {
    let (more, mut touch) = free_spells(c);
    let mut free = granted + more;
    let mut paid: Vec<&Spell> = c.base.spells.iter().filter(|s| !s.free).collect();
    paid.sort_by_key(|s| (s.alchemical, s.category == SpellCategory::Rituals));
    let mut karma = 0;
    for spell in paid {
        if touch > 0 && spell.range.starts_with('T') {
            touch -= 1;
        } else if free > 0 {
            free -= 1;
        } else {
            let kind = match (spell.category, spell.alchemical) {
                (_, true) => "Preparations",
                (SpellCategory::Rituals, _) => "Rituals",
                _ => "Spells",
            };
            karma += one_spell_karma(c, kind, each);
        }
    }
    karma
}

// -- Adept powers --

/// What a power says of its highest level, and Magic.
fn highest(power: &AdeptPower, magic: i32) -> i32 {
    match power.field("maxlevels").parse() {
        Ok(max) if max > 0 => magic.min(max),
        _ => magic,
    }
}

/// SR5: what the skill allows to the power that improves it.
fn ability_limit(base: &CharacterBase, power: &AdeptPower) -> i32 {
    if base.edition != Edition::SR5
        || !power.name.starts_with("Improved Ability")
        || power.choice.is_empty()
    {
        return i32::MAX;
    }
    let own = base.skills.iter().filter(|s| s.name == power.choice);
    let groups = base.skill_groups.iter();
    let groups = groups.filter(|g| g.skills.contains(&power.choice));
    let ratings = own.map(|s| s.rating).chain(groups.map(|g| g.rating));
    let rating = i32::from(ratings.max().unwrap_or(0));
    let half = (rating + 1) / 2;
    match base.rules().on(Rule::MoreImprovedAbility) {
        true => rating + half,
        false => half,
    }
}

/// Free levels, and hundredths of a point towards more.
fn gifts(power: &AdeptPower, effects: &[Effect]) -> (i32, i32) {
    let key = power.key();
    // What a power that came with something is for may be left to the player.
    let came = power.id.starts_with(GRANTED);
    let mine = |kind| {
        let all = effects.iter().filter(move |e| e.kind == kind);
        all.filter(|e| e.name == key || (came && e.name == power.name))
    };
    let points = mine(EffectKind::PowerFreePoints);
    let points = points.map(|e| (e.value * 100.0).round() as i32).sum();
    let mut levels = mine(EffectKind::PowerFreeLevels);
    let levels = match power.levels {
        true => levels.map(|e| e.value as i32).sum(),
        false => i32::from(levels.next().is_some()),
    };
    (levels, points)
}

/// Levels of a power that came free, some of them from power points meant for it.
fn free_levels(power: &AdeptPower, effects: &[Effect], magic: i32) -> i32 {
    let (mut levels, mut points) = gifts(power, effects);
    if power.bought() + levels == 0 && power.extra_cost > 0 {
        // The first level has to be paid for whole.
        points -= power.cost + power.extra_cost;
        if points < 0 {
            return 0;
        }
        levels += 1;
    }
    if power.cost > 0 {
        levels += points / power.cost;
    }
    levels.min(highest(power, magic))
}

/// The level a power works at.
pub fn power_level(power: &AdeptPower, effects: &[Effect], magic: i32) -> i32 {
    let free = free_levels(power, effects, magic);
    match free {
        0 => power.bought(),
        _ if !power.levels => 1,
        // What was bought stays, even if Magic has fallen since.
        _ => (power.bought() + free)
            .min(highest(power, magic))
            .max(power.bought()),
    }
}

fn hundredths(text: &str) -> i32 {
    let value: f64 = text.parse().unwrap_or(0.0);
    (value * 100.0).round() as i32
}

fn cost(c: &ComputedCharacter, power: &AdeptPower) -> i32 {
    let bought = power.bought();
    if bought == 0 {
        return 0;
    }
    if c.base.edition == Edition::SR4 {
        let share = 100 - 25 * i32::from(power.way) - 25 * i32::from(power.geas);
        let above = above_natural(c, power).min(bought);
        return (bought * power.cost * share + 50) / 100 + above * power.cost;
    }
    let magic = attribute(c, "MAG");
    let (_, points) = gifts(power, &c.effects);
    let free = free_levels(power, &c.effects, magic);
    if !power.levels && free > 0 {
        return 0;
    }
    let discount = match power.way {
        true => hundredths(power.field("adeptway")),
        false => 0,
    };
    let levels = match free * power.cost >= points {
        true => bought * power.cost,
        false => power_level(power, &c.effects, magic) * power.cost - points,
    };
    (levels + power.extra_cost - discount).max(0)
}

/// SR4: how far a power takes an attribute above its natural maximum. Those levels cost double.
fn above_natural(c: &ComputedCharacter, power: &AdeptPower) -> i32 {
    let single = matches!(power.field("doublecost"), "no" | "False");
    let (Some(limits), Some(data), false) = (&c.base.racial_limits, &power.data, single) else {
        return 0;
    };
    let mut codes: Vec<&str> = list(data["bonus"].get("specificattribute"))
        .into_iter()
        .filter_map(|n| n["name"].as_str())
        .collect();
    if data["bonus"].get("selectattribute").is_some() {
        codes.push(&power.choice);
    }
    let start = natural(&c.base.attributes);
    let above = |code: &&str| {
        let max = natural_maximum(limits, &c.effects, code);
        let own = start.iter().find(|(name, _)| name == code);
        let raised = c
            .effects
            .iter()
            .filter(|e| e.kind == EffectKind::Attribute && e.to_base && e.name == **code);
        let raised = raised.map(|e| (e.value, e.group.as_deref()));
        let own = own.map_or(0, |(_, v)| i32::from(*v)) + stack(raised, Edition::SR4) as i32;
        max.map_or(0, |max| (own - max).max(0))
    };
    codes.iter().map(above).sum()
}

fn natural_maximum(limits: &RacialLimits, effects: &[Effect], code: &str) -> Option<i32> {
    let (min, max) = match code {
        "BOD" => limits.body,
        "AGI" => limits.agility,
        "REA" => limits.reaction,
        "STR" => limits.strength,
        "CHA" => limits.charisma,
        "INT" => limits.intuition,
        "LOG" => limits.logic,
        "WIL" => limits.willpower,
        _ => return None,
    };
    let (min, max) = (f64::from(min), f64::from(max));
    let limits = Limits { min, max, aug: max };
    Some(effective_limits(effects, code, limits).max as i32)
}

/// SR4: whether one of the character's Ways favors a power (Way of the Adept p. 13-14). The lists
/// are in the user's own books: `favoredpowers` of a Way has those it always favors under "", and
/// others under what the player can pick. Without that field any power passes.
fn favored(c: &ComputedCharacter, power: &AdeptPower) -> bool {
    // Burnouts have left their Way.
    let way = |q: &&Quality| {
        q.name.starts_with("The ") && q.name.contains(" Way") && !q.name.contains("Burnout")
    };
    c.base.qualities.iter().filter(way).any(|q| {
        let data = q.data.as_ref();
        let Some(lists) = data.and_then(|d| d.get("favoredpowers")) else {
            return true;
        };
        let picked = Some(q.choice.as_str()).filter(|c| !c.is_empty());
        let all = [Some(""), picked].into_iter().flatten();
        let mut all = all.flat_map(|of| list(lists.get(of)));
        all.any(|of| match of.as_str() {
            Some(name) => name == power.name,
            None => {
                let mut choices = list(of.get("choice")).into_iter();
                of["name"] == power.name && choices.any(|c| *c == power.choice)
            }
        })
    })
}

/// SR4: powers a Way can make cheaper, one for every two full points of Magic.
fn most_discounts(c: &ComputedCharacter) -> usize {
    usize::try_from(attribute(c, "MAG") / 2).unwrap_or(0)
}

fn discounts(c: &ComputedCharacter) -> usize {
    c.base.adept_powers.iter().filter(|p| p.way).count()
}

/// Whether the character's Way makes a power cheaper.
fn can_discount(c: &ComputedCharacter, power: &AdeptPower) -> bool {
    if c.base.edition == Edition::SR4 {
        return favored(c, power);
    }
    if hundredths(power.field("adeptway")) == 0 {
        return false;
    }
    let rules = power.data.as_ref().and_then(|d| d.get("adeptwayrequires"));
    let forbidden = rules.is_some_and(|r| r.get("magicianswayforbids").is_some());
    let any = c.effects.iter().any(|e| e.kind == EffectKind::WayDiscount);
    if any && !forbidden {
        return true;
    }
    let Some(rules) = rules.filter(|r| r.get("required").is_some()) else {
        return false;
    };
    let facts = Facts::from_draft(&c.base.as_draft(), 6.0);
    check(rules, "power", &facts).allowed()
}

fn powers(c: &ComputedCharacter) -> Vec<PowerLevel> {
    let magic = attribute(c, "MAG");
    let room = c.base.edition != Edition::SR4 || discounts(c) < most_discounts(c);
    let all = c.base.adept_powers.iter();
    all.map(|p| PowerLevel {
        id: p.id.clone(),
        level: power_level(p, &c.effects, magic),
        free: free_levels(p, &c.effects, magic),
        cost: cost(c, p),
        can_discount: can_discount(c, p) && (p.way || room),
    })
    .collect()
}

/// Hundredths of a power point the powers cost.
pub fn power_cost(c: &ComputedCharacter) -> i32 {
    c.base.adept_powers.iter().map(|p| cost(c, p)).sum()
}

fn bonus_points(c: &ComputedCharacter) -> i32 {
    100 * total(&c.effects, EffectKind::PowerPoints, c.base.edition) as i32
}

fn power_points(c: &ComputedCharacter, powers: &[PowerLevel]) -> PowerPoints {
    PowerPoints {
        available: 100 * adept_share(c) + bonus_points(c),
        used: powers.iter().map(|p| p.cost).sum(),
    }
}

// -- Foci --

pub fn is_focus(item: &OwnedItem) -> bool {
    item.kind == "gear/gears" && item.field("category").contains("Foci")
}

/// Every focus with those stacked with it, which are the foci in it.
fn all_foci<'a>(items: &'a [OwnedItem], out: &mut Vec<Vec<&'a OwnedItem>>) {
    for item in items {
        if is_focus(item) {
            let others = item.children.iter().filter(|i| is_focus(i));
            out.push([item].into_iter().chain(others).collect());
        } else {
            all_foci(&item.children, out);
        }
    }
}

/// The highest Force of stacked foci together.
const MOST_STACKED: i32 = 6;

fn foci(c: &ComputedCharacter) -> Vec<FocusCost> {
    let mut found = vec![];
    all_foci(&c.base.items, &mut found);
    let cost = |stack: Vec<&OwnedItem>| FocusCost {
        item_id: stack[0].id.clone(),
        name: stack
            .iter()
            .map(|i| i.name.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        force: stack.iter().map(|i| i.rating).sum(),
        bonded: stack[0].bonded,
        karma: stack.iter().map(|i| focus_karma(c, i)).sum(),
        stacked: stack[1..].iter().map(|i| i.id.clone()).collect(),
    };
    found.into_iter().map(cost).collect()
}

/// Karma to bond a focus.
/// Foci by the start of their name.
const FOCI: [(&str, Rule); 22] = [
    ("Power", Rule::PowerFocus),
    ("Weapon", Rule::WeaponFocus),
    ("Centering", Rule::CenteringFocus),
    ("Masking", Rule::MaskingFocus),
    ("Spellcasting", Rule::SpellcastingFocus),
    ("Ritual", Rule::RitualFocus),
    ("Counterspelling", Rule::CounterspellingFocus),
    ("Sustaining", Rule::SustainingFocus),
    ("Summoning", Rule::SummoningFocus),
    ("Banishing", Rule::BanishingFocus),
    ("Binding", Rule::BindingFocus),
    ("Anchoring", Rule::AnchoringFocus),
    ("Shielding", Rule::ShieldingFocus),
    ("Divining", Rule::DiviningFocus),
    ("Dowsing", Rule::DowsingFocus),
    ("Infusion", Rule::InfusionFocus),
    ("Symbolic", Rule::SymbolicLinkFocus),
    ("Alchemical", Rule::AlchemicalFocus),
    ("Disenchanting", Rule::DisenchantingFocus),
    ("Flexible Signature", Rule::SignatureFocus),
    ("Spell Shaping", Rule::ShapingFocus),
    ("Qi", Rule::QiFocus),
];

fn focus_karma(c: &ComputedCharacter, focus: &OwnedItem) -> i32 {
    let kind = focus.name.split([',', '(']).next().unwrap_or("").trim();
    let rules = c.base.rules();
    let known = FOCI.iter().find(|(name, _)| kind.starts_with(name));
    let each = known
        .filter(|(_, rule)| rules.has(*rule))
        .map(|(_, rule)| rules.get(*rule));
    if let Ok(own) = focus.field("bondingKarma").parse() {
        return own;
    }
    if c.base.edition == Edition::SR4 {
        return focus.rating * each.unwrap_or(1);
    }
    let each = each.unwrap_or(2);
    let own = match &focus.name {
        n if n.contains("Individualized, Complete") => -2,
        n if n.contains("Individualized, Partial") => -1,
        _ => 0,
    };
    let less = c.effects.iter().filter(|e| {
        e.kind == EffectKind::FocusBonding
            && e.name == kind
            && (e.condition.is_empty() || focus.choice.contains(&e.condition))
    });
    let less: i32 = less.map(|e| e.value as i32).sum();
    (focus.rating * each + own + less).max(0)
}

/// Karma spent on foci that are bonded.
pub fn bonding_karma(c: &ComputedCharacter) -> i32 {
    let bonded = foci(c).into_iter().filter(|f| f.bonded);
    bonded.map(|f| f.karma).sum()
}

/// Force of the foci that are bonded.
pub fn bonded_force(c: &ComputedCharacter) -> i32 {
    let bonded = foci(c).into_iter().filter(|f| f.bonded);
    bonded.map(|f| f.force).sum()
}

// -- Spirits --

/// Services owed by all the character's spirits, and the Force of those fettered.
pub fn services(base: &CharacterBase) -> (i32, i32) {
    let services = all_of(base, SPIRIT).map(|s| s.quantity as i32).sum();
    let fettered = |s: &&OwnedItem| s.children.iter().any(|x| x.kind == FETTER);
    let fettered = all_of(base, SPIRIT).filter(fettered);
    (services, fettered.map(|s| s.rating).sum())
}

// -- Initiation --

/// Karma for a grade of initiation, rounded up.
pub fn grade_karma<'a>(rules: impl Into<Rules<'a>>, grade: u8, step: GradeStep) -> i32 {
    let rules = rules.into();
    let edition = rules.edition;
    let each = if edition == Edition::SR4 { 2 } else { 1 };
    let taken = [
        step.group,
        step.ordeal,
        step.schooling && edition != Edition::SR4,
    ];
    let taken = taken.into_iter().filter(|t| *t).count() as i32;
    (rules.grade(grade) * (10 - each * taken) + 9) / 10
}

/// Karma for the grades a character starts play with.
pub fn grades_karma<'a>(rules: impl Into<Rules<'a>>, steps: &[GradeStep]) -> i32 {
    let rules = rules.into();
    let numbered = steps.iter().zip(1..);
    numbered.map(|(s, g)| grade_karma(rules, g, *s)).sum()
}

pub(super) const ENHANCEMENT: &str = "powers/enhancements";

/// Metamagics and the like of a kind that didn't come with something, such as an art.
pub(super) fn lessons<'a>(
    base: &'a CharacterBase,
    kind: &'a str,
) -> impl Iterator<Item = &'a OwnedItem> {
    all_of(base, kind).filter(|i| !i.id.starts_with(GRANTED) && !arts::came_along(i))
}

/// Karma for metamagics beyond one a grade, and for enhancements. Those that came with something
/// are free.
pub fn learned_karma(base: &CharacterBase) -> i32 {
    let bought = |kind: &str| lessons(base, kind).count() as i32;
    let lessons = bought("metamagic/metamagics") + bought("metamagic/arts");
    let grades = base.purchases.initiations.len() as i32;
    let rules = base.rules();
    rules.get(Rule::MetamagicKarma) * (lessons - grades).max(0)
        + rules.get(Rule::EnhancementKarma) * bought(ENHANCEMENT)
}

// -- Checks --

/// A grade follows the last one, and can't be above Magic or Resonance.
pub(super) fn next_grade_allowed(
    grade: u8,
    taken: usize,
    name: &'static str,
    attribute: Option<u8>,
) -> Result<(), Said> {
    let next = taken + 1;
    if usize::from(grade) != next {
        return Err(say!("The next is grade {next}", next));
    }
    match attribute {
        None => Err(say!("A grade needs {attribute}", attribute = word(name))),
        Some(has) if has < grade => Err(say!(
            "Grade {grade} needs {attribute} of at least {grade}",
            grade,
            attribute = word(name)
        )),
        Some(_) => Ok(()),
    }
}

/// SR4: a discount that is new needs a Way for that power, and room for one more.
fn new_discount(c: &ComputedCharacter, power: &AdeptPower) -> Result<(), Said> {
    let had = |p: &AdeptPower| p.id == power.id && p.way;
    if c.base.edition != Edition::SR4 || !power.way || c.base.adept_powers.iter().any(had) {
        return Ok(());
    }
    if !can_discount(c, power) {
        return Err(say!(
            "No Way of the character makes {name} cheaper",
            name = name("powers/powers", &power.name)
        ));
    }
    let (cheaper, most) = (discounts(c) + 1, most_discounts(c));
    match cheaper > most {
        false => Ok(()),
        true => Err(too_many_discounts(cheaper, most)),
    }
}

fn too_many_discounts(cheaper: usize, most: usize) -> Said {
    say!(
        "A Way makes {cheaper} powers cheaper; Magic allows {most}",
        cheaper,
        most
    )
}

/// The price of a grade of initiation, if the rules allow it as the event says. None: the event
/// is about something else.
pub(super) fn check_event(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    if let LedgerEvent::PowerChanged { power } = event {
        new_discount(c, power)?;
    }
    let LedgerEvent::Initiated {
        new_grade,
        karma_cost,
        step,
        ..
    } = event
    else {
        return Ok(None);
    };
    if let Some(problem) = natural_magic::not_active(&c.base) {
        return Err(problem);
    }
    let taken = c.base.purchases.initiations.len();
    let mut magic = c.computed_attributes.magic;
    if c.base.magic_tradition == Some(MagicTradition::MysticAdept)
        && c.base.rules().on(Rule::SecondMagic)
    {
        magic = magic.map(|m| m.min(second_magic(c) as u8));
    }
    next_grade_allowed(*new_grade, taken, k("Magic"), magic)?;
    let right = grade_karma(c.base.rules(), *new_grade, *step);
    match *karma_cost == right {
        true => Ok(Some(*karma_cost)),
        false => Err(say!(
            "Grade {grade} costs {karma} karma",
            grade = new_grade,
            karma = right
        )),
    }
}

/// What the character has that the rules on magic don't allow.
pub fn problems(c: &ComputedCharacter) -> Vec<(&'static str, Said)> {
    let mut out = vec![];
    let base = &c.base;
    if is_adept(base.magic_tradition) {
        if base.rules().on(Rule::SecondMagic) && adept_points(c) > second_magic_most(base) {
            let most = second_magic_most(base);
            let problem = say!("Magic for powers can't be above {most}", most);
            out.push(("adept_powers", problem));
        }
        let points = power_points(c, &powers(c));
        if points.used > points.available {
            let text = |n: i32| match n % 100 {
                0 => (n / 100).into_arg(),
                _ => decimal(f64::from(n) / 100.0, 2),
            };
            let (used, there) = (f64::from(points.used) / 100.0, text(points.available));
            let message = say!(
                "Powers cost {used} power points; there are {there}",
                used = decimal(used, 2),
                there
            );
            out.push(("adept_powers", message));
        }
    }
    for power in &base.adept_powers {
        let most = highest(power, attribute(c, "MAG")).min(ability_limit(base, power));
        if power.levels && power.bought() > most {
            let message = say!(
                "{name} can't be above level {most}",
                name = name("powers/powers", &power.name),
                most
            );
            out.push(("adept_powers", message));
        }
        if power.way && !can_discount(c, power) {
            let message = say!(
                "No Way of the character makes {name} cheaper",
                name = name("powers/powers", &power.name)
            );
            out.push(("adept_powers", message));
        }
    }
    let (cheaper, most) = (discounts(c), most_discounts(c));
    if base.edition == Edition::SR4 && cheaper > most {
        out.push(("adept_powers", too_many_discounts(cheaper, most)));
    }
    let magic = attribute(c, "MAG");
    let grade = base.purchases.initiations.len() as i32;
    if c.computed_attributes.magic.is_some() && grade > magic {
        let message = say!(
            "Grade {grade} of initiation needs Magic of at least {grade}",
            grade
        );
        out.push(("initiations", message));
    }
    let bonded = foci(c).into_iter().filter(|f| f.bonded).count() as i32;
    let force = bonded_force(c);
    if let Some(problem) = natural_magic::not_active(base) {
        if grade > 0 {
            out.push(("initiations", problem.clone()));
        }
        if bonded > 0 {
            out.push(("foci", problem));
        }
    }
    if bonded > magic {
        let message = say!(
            "{bonded} foci are bonded; Magic allows {magic}",
            bonded,
            magic
        );
        out.push(("foci", message));
    }
    if force > 5 * magic {
        let message = say!(
            "Bonded foci have Force {force} together; Magic allows {magic}",
            force,
            magic = 5 * magic
        );
        out.push(("foci", message));
    }
    let all = foci(c).into_iter().filter(|f| !f.stacked.is_empty());
    for stack in all.filter(|f| f.force > MOST_STACKED && !base.rules().on(Rule::HigherStacks)) {
        let force = stack.force;
        let message = say!(
            "Stacked foci have Force {force} together; {most} is the most",
            force,
            most = MOST_STACKED
        );
        out.push(("foci", message));
    }
    let extended = base.spells.iter().filter(|s| s.extended);
    if base.edition == Edition::SR4 && !base.rules().on(Rule::ExtendAnyDetection) {
        let barred = extended.map(|s| {
            say!(
                "{name} can't be cast on an extended area",
                name = name("spells/spells", &s.name)
            )
        });
        out.extend(barred.map(|message| ("spells", message)));
    }
    // One that owes nothing more is free to go.
    let bound =
        all_of(base, SPIRIT).filter(|s| s.bonded && s.quantity > 0.0 && s.name != allies::ALLY);
    let bound = bound.count() as i32;
    let most = attribute(c, "CHA") * base.rules().get(Rule::BoundSpirits);
    if bound > most {
        let message = say!("{bound} spirits are bound; {most} is the most", bound, most);
        out.push(("spirits", message));
    }
    out.extend(spell_limits::problems(c));
    out.extend(arts::problems(base).into_iter().map(|p| ("initiations", p)));
    let mut qualities = base.qualities.iter();
    let follows = qualities.find(|q| q.name.starts_with("Mentor Spirit"));
    match (follows, all_of(base, MENTOR).next()) {
        // Without its game data the quality is from before mentors could be chosen.
        (Some(quality), None) if quality.data.is_some() => {
            out.push(("mentor", say!("Which mentor spirit isn't chosen")));
        }
        (None, Some(mentor)) => out.push((
            "mentor",
            say!(
                "{name} needs the quality Mentor Spirit",
                name = name(&mentor.kind, &mentor.name)
            ),
        )),
        _ => {}
    }
    out
}
