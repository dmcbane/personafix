//! What an Awakened character can do: drain, spells, spirits, adept powers, foci and initiation.
//! Rules are in section 2 of `docs/parity/creation-sr4.md` and `creation-sr5.md`, and section 3 of
//! `effects-sr4.md` and `effects-sr5.md`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    effects::{Effect, EffectKind, Limits, effective_limits, stack, total},
    expr,
    pools::attribute,
    requirements::{Facts, check},
    sheet::natural,
    spell_limits,
};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::{Rule, Rules};
use crate::model::{
    attributes::RacialLimits,
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, GradeStep, MagicTradition, Spell, SpellCategory},
    qualities::GRANTED,
};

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
    pub foci: Vec<FocusCost>,
    /// Karma for the next grade of initiation, by the number of discounts taken.
    pub next_grade: Vec<i32>,
    /// Karma for another spell, ritual and preparation in play.
    pub new_spell: [i32; 3],
    /// The only metamagics that can be learned at some grades.
    #[serde(default)]
    pub metamagics: Vec<(i32, String)>,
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
        foci: foci(c),
        next_grade: next_grade(&c.base),
        new_spell: SPELL_KINDS
            .map(|kind| one_spell_karma(c, kind, c.base.rules().get(Rule::SpellKarma))),
        metamagics: spell_limits::metamagics(&c.effects),
    }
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
    steps.map(|s| grade_karma(base.edition, grade, s)).collect()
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
fn adept_share(c: &ComputedCharacter) -> i32 {
    let base = &c.base;
    let magic = attribute(c, "MAG");
    match base.magic_tradition {
        Some(MagicTradition::Adept) => magic,
        Some(MagicTradition::MysticAdept) => i32::from(
            base.purchases
                .power_points
                .unwrap_or_else(|| points_needed(c)),
        )
        .min(magic),
        _ => 0,
    }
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
    if !sr4 {
        change += if spell.limited { -2.0 } else { 0.0 };
        change += if spell.extended { 2.0 } else { 0.0 };
    }
    let damage = sum(&mut of_kind(EffectKind::CategoryDamage).filter(of_category))
        + sum(&mut of_kind(EffectKind::DescriptorDamage).filter(described));

    let (drain, drain_by_force) = drain(c, spell, change);
    Casting {
        id: spell.id.clone(),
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

/// Whether the character's Way makes a power cheaper.
fn can_discount(c: &ComputedCharacter, power: &AdeptPower) -> bool {
    if c.base.edition == Edition::SR4 {
        let mut names = c.base.qualities.iter().map(|q| &q.name);
        return names.any(|n| n.starts_with("The ") && n.contains(" Way"));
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
    let all = c.base.adept_powers.iter();
    all.map(|p| PowerLevel {
        id: p.id.clone(),
        level: power_level(p, &c.effects, magic),
        free: free_levels(p, &c.effects, magic),
        cost: cost(c, p),
        can_discount: can_discount(c, p),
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

fn all_foci<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items {
        if item.kind == "gear/gears" && item.field("category").contains("Foci") {
            out.push(item);
        }
        all_foci(&item.children, out);
    }
}

fn foci(c: &ComputedCharacter) -> Vec<FocusCost> {
    let mut found = vec![];
    all_foci(&c.base.items, &mut found);
    let cost = |item: &OwnedItem| FocusCost {
        item_id: item.id.clone(),
        name: item.name.clone(),
        force: item.rating,
        bonded: item.bonded,
        karma: focus_karma(c, item),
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

/// Metamagics and the like of a kind that didn't come with something.
pub(super) fn lessons<'a>(
    base: &'a CharacterBase,
    kind: &'a str,
) -> impl Iterator<Item = &'a OwnedItem> {
    all_of(base, kind).filter(|i| !i.id.starts_with(GRANTED))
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
    name: &str,
    attribute: Option<u8>,
) -> Result<(), String> {
    let next = taken + 1;
    if usize::from(grade) != next {
        return Err(format!("The next is grade {next}"));
    }
    match attribute {
        None => Err(format!("A grade needs {name}")),
        Some(has) if has < grade => Err(format!("Grade {grade} needs {name} of at least {grade}")),
        Some(_) => Ok(()),
    }
}

/// The price of a grade of initiation, if the rules allow it as the event says. None: the event
/// is about something else.
pub(super) fn check_event(
    c: &ComputedCharacter,
    event: &LedgerEvent,
) -> Result<Option<i32>, String> {
    let LedgerEvent::Initiated {
        new_grade,
        karma_cost,
        step,
        ..
    } = event
    else {
        return Ok(None);
    };
    let taken = c.base.purchases.initiations.len();
    next_grade_allowed(*new_grade, taken, "Magic", c.computed_attributes.magic)?;
    let right = grade_karma(c.base.edition, *new_grade, *step);
    match *karma_cost == right {
        true => Ok(Some(*karma_cost)),
        false => Err(format!("Grade {new_grade} costs {right} karma")),
    }
}

/// What the character has that the rules on magic don't allow.
pub fn problems(c: &ComputedCharacter) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    let base = &c.base;
    if is_adept(base.magic_tradition) {
        let points = power_points(c, &powers(c));
        if points.used > points.available {
            let text = |n: i32| match n % 100 {
                0 => (n / 100).to_string(),
                _ => format!("{:.2}", f64::from(n) / 100.0),
            };
            let (used, there) = (f64::from(points.used) / 100.0, text(points.available));
            let message = format!("Powers cost {used:.2} power points; there are {there}");
            out.push(("adept_powers", message));
        }
    }
    for power in &base.adept_powers {
        let most = highest(power, attribute(c, "MAG"));
        if power.levels && power.bought() > most {
            let message = format!("{} can't be above level {most}", power.name);
            out.push(("adept_powers", message));
        }
        if power.way && !can_discount(c, power) {
            let message = format!("No Way of the character makes {} cheaper", power.name);
            out.push(("adept_powers", message));
        }
    }
    let magic = attribute(c, "MAG");
    let grade = base.purchases.initiations.len() as i32;
    if c.computed_attributes.magic.is_some() && grade > magic {
        let message = format!("Grade {grade} of initiation needs Magic of at least {grade}");
        out.push(("initiations", message));
    }
    let bonded = foci(c).into_iter().filter(|f| f.bonded).count() as i32;
    let force = bonded_force(c);
    if bonded > magic {
        let message = format!("{bonded} foci are bonded; Magic allows {magic}");
        out.push(("foci", message));
    }
    if force > 5 * magic {
        let message = format!(
            "Bonded foci have Force {force} together; Magic allows {}",
            5 * magic
        );
        out.push(("foci", message));
    }
    // One that owes nothing more is free to go.
    let bound = all_of(base, SPIRIT).filter(|s| s.bonded && s.quantity > 0.0);
    let bound = bound.count() as i32;
    let charisma = attribute(c, "CHA");
    if bound > charisma {
        let message = format!("{bound} spirits are bound; Charisma allows {charisma}");
        out.push(("spirits", message));
    }
    out.extend(spell_limits::problems(c));
    let mut qualities = base.qualities.iter();
    let follows = qualities.find(|q| q.name.starts_with("Mentor Spirit"));
    match (follows, all_of(base, MENTOR).next()) {
        // Without its game data the quality is from before mentors could be chosen.
        (Some(quality), None) if quality.data.is_some() => {
            out.push(("mentor", "Which mentor spirit isn't chosen".to_string()));
        }
        (None, Some(mentor)) => out.push((
            "mentor",
            format!("{} needs the quality Mentor Spirit", mentor.name),
        )),
        _ => {}
    }
    out
}
