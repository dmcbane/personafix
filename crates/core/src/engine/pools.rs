//! What a character rolls: skill dice pools, limits, and tests made with attributes alone.
//! Rules are in section 3 of `docs/parity/effects-sr4.md` and `effects-sr5.md`. Wounds aren't
//! included.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::effects::{Effect, EffectKind, stack, total};
use super::load::{self, Load};
use super::{conditions, habits, knowledge, learning, magic, people::reputation, resonance, sheet};
use crate::model::said::{Said, k, name, word};
use crate::model::{
    character::ComputedCharacter, edition::Edition, items::OwnedItem, rule_table::Rule,
    skills::Specialization,
};
use crate::rules::martial_arts::ART;
use crate::say;

/// A skill as the game data has it.
#[derive(Debug, Clone, Default)]
pub struct SkillFacts {
    pub name: String,
    pub attribute: String,
    pub category: String,
    pub group: String,
    /// Can be tried untrained.
    pub defaults: bool,
    pub exotic: bool,
    pub knowledge: bool,
    /// Specializations the game data suggests.
    pub specializations: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Pools {
    /// Every active skill, trained or not, then the knowledge skills it has.
    pub skills: Vec<SkillPool>,
    /// None before SR5.
    pub limits: Vec<Pool>,
    pub tests: Vec<Pool>,
    /// Boxes of damage on one monitor for each die lost.
    pub wound_step: i32,
    /// Boxes on each monitor that don't count.
    pub wound_offset: i32,
    /// Boxes in all that don't count, on whichever monitor that helps most.
    #[serde(default)]
    pub wound_shared: i32,
    #[serde(default)]
    pub sustain: Sustaining,
    /// SR5: what it carries, if anything has a weight.
    #[serde(default)]
    pub load: Option<Load>,
    /// What no number has, and the book has to be asked about.
    #[serde(default)]
    pub look_up: Vec<LookUp>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LookUp {
    /// The quality or thing that has it.
    pub from: String,
    /// What the player chose or wrote for it.
    pub choice: String,
    pub what: String,
}

/// What keeping up a spell or complex form costs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sustaining {
    /// Dice lost for each.
    pub dice: i32,
    /// The highest Force and how many of them cost nothing, the lowest Force first. 0: any.
    pub free: Vec<(i32, i32)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillPool {
    /// Exotic skills include what they cover: "Exotic Melee Weapon (Whip)".
    pub name: String,
    pub attribute: String,
    pub knowledge: bool,
    /// 0: untrained.
    pub rating: i32,
    /// Dice from bonuses, included in `pool`.
    pub bonus: i32,
    /// None: can't be tried.
    pub pool: Option<i32>,
    /// The skill's own dice, before its attribute and what withdrawal takes.
    #[serde(skip)]
    #[ts(skip)]
    pub own: Option<i32>,
    pub specializations: Vec<Specialization>,
    pub situational: Vec<Situational>,
}

impl SkillPool {
    /// Its dice without the attribute, for tests that take another one. None: it can't be tried.
    pub(super) fn alone(&self, c: &ComputedCharacter) -> Option<i32> {
        let rest = || Some(self.pool? - attribute(c, &self.attribute));
        self.own.or_else(rest)
    }

    /// Its dice with another attribute.
    pub(super) fn rolled_with(&self, c: &ComputedCharacter, code: &str) -> Option<i32> {
        Some(self.alone(c)? + attribute(c, code) - habits::penalty(&c.base, &[code]))
    }
}

/// A limit, or a test made without a skill.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Pool {
    pub name: String,
    pub value: i32,
    /// How much of `value` is from bonuses.
    pub bonus: i32,
    /// No need to roll.
    pub immune: bool,
    /// Wounds take no dice from it.
    #[serde(default)]
    pub unhurt: bool,
    pub situational: Vec<Situational>,
}

/// A bonus for some uses only, so not included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Situational {
    pub value: i32,
    pub when: Said,
    pub source: String,
}

/// SR5 tests with their attributes, and the tags that add to them or make them unnecessary.
/// A test without attributes is a bonus shared by others, not a test.
const SR5_TESTS: &[(&str, &[&str], &str, &str)] = &[
    (k("Surprise"), &["REA", "INT"], "surprise", ""),
    (
        k("Resist judged intentions"),
        &["CHA", "WIL"],
        "judgeintentionsdefense",
        "",
    ),
    (
        k("Recover from stun"),
        &["BOD", "WIL"],
        "stuncmrecovery",
        "",
    ),
    (
        k("Recover from injury"),
        &["BOD", "BOD"],
        "physicalcmrecovery",
        "",
    ),
    // p. 397 and 141
    (k("Resist fear"), &["WIL", "LOG"], "fearresist", ""),
    (
        k("Resist Intimidation"),
        &["CHA", "WIL"],
        "intimidationresist",
        "",
    ),
    (k("Resist fatigue"), &["BOD", "WIL"], "fatigueresist", ""),
    (
        k("Resist radiation"),
        &["BOD", "WIL"],
        "radiationresist",
        "",
    ),
    (k("Resist sonic attack"), &["WIL"], "sonicresist", ""),
    (
        k("Resist toxin: contact"),
        &["BOD", "WIL"],
        "toxincontactresist",
        "toxincontactimmune",
    ),
    (
        k("Resist toxin: ingested"),
        &["BOD", "WIL"],
        "toxiningestionresist",
        "toxiningestionimmune",
    ),
    (
        k("Resist toxin: inhaled"),
        &["BOD", "WIL"],
        "toxininhalationresist",
        "toxininhalationimmune",
    ),
    (
        k("Resist toxin: injected"),
        &["BOD", "WIL"],
        "toxininjectionresist",
        "toxininjectionimmune",
    ),
    (
        k("Resist disease: contact"),
        &["BOD", "WIL"],
        "pathogencontactresist",
        "pathogencontactimmune",
    ),
    (
        k("Resist disease: ingested"),
        &["BOD", "WIL"],
        "pathogeningestionresist",
        "pathogeningestionimmune",
    ),
    (
        k("Resist disease: inhaled"),
        &["BOD", "WIL"],
        "pathogeninhalationresist",
        "pathogeninhalationimmune",
    ),
    (
        k("Resist disease: injected"),
        &["BOD", "WIL"],
        "pathogeninjectionresist",
        "pathogeninjectionimmune",
    ),
    (
        k("Resist physical addiction"),
        &["BOD", "WIL"],
        "physiologicaladdictionfirsttime",
        "",
    ),
    (
        k("Resist physical addiction: addicted"),
        &["BOD", "WIL"],
        "physiologicaladdictionalreadyaddicted",
        "",
    ),
    (
        k("Resist mental addiction"),
        &["LOG", "WIL"],
        "psychologicaladdictionfirsttime",
        "",
    ),
    (
        k("Resist mental addiction: addicted"),
        &["LOG", "WIL"],
        "psychologicaladdictionalreadyaddicted",
        "",
    ),
    (SPELLS, &[], "spellresistance", ""),
    (
        k("Resist direct mana spells"),
        &["WIL"],
        "directmanaspellresist",
        "",
    ),
    (
        k("Resist detection spells"),
        &["LOG", "WIL"],
        "detectionspellresist",
        "",
    ),
    (
        k("Resist mana illusions"),
        &["LOG", "WIL"],
        "manaillusionresist",
        "",
    ),
    (
        k("Resist physical illusions"),
        &["LOG", "INT"],
        "physicalillusionresist",
        "",
    ),
    (
        k("Resist mental manipulation"),
        &["LOG", "WIL"],
        "mentalmanipulationresist",
        "",
    ),
    (
        k("Resist physical manipulation"),
        &["BOD", "STR"],
        "physicalmanipulationresist",
        "",
    ),
    (
        k("Resist Decrease Body"),
        &["BOD", "WIL"],
        "decreasebodresist",
        "",
    ),
    (
        k("Resist Decrease Agility"),
        &["AGI", "WIL"],
        "decreaseagiresist",
        "",
    ),
    (
        k("Resist Decrease Reaction"),
        &["REA", "WIL"],
        "decreaserearesist",
        "",
    ),
    (
        k("Resist Decrease Strength"),
        &["STR", "WIL"],
        "decreasestrresist",
        "",
    ),
    (
        k("Resist Decrease Charisma"),
        &["CHA", "WIL"],
        "decreasecharesist",
        "",
    ),
    (
        k("Resist Decrease Intuition"),
        &["INT", "WIL"],
        "decreaseintresist",
        "",
    ),
    (
        k("Resist Decrease Logic"),
        &["LOG", "WIL"],
        "decreaselogresist",
        "",
    ),
    (
        k("Resist Decrease Willpower"),
        &["WIL", "WIL"],
        "decreasewilresist",
        "",
    ),
    (k("Judge intentions"), &[], "judgeintentionsoffense", ""),
    // Which attributes depends on the stream.
    (k("Fading"), &[], "fadingresist", ""),
];
const SPELLS: &str = "Spell resistance";

/// The tests SR4 has too, with its own attributes (SR4A p. 165, 204-210, 252-256, 295; Augmentation
/// p. 130).
const SR4_TESTS: &[(&str, &[&str])] = &[
    ("Surprise", &["REA", "INT"]),
    ("Recover from stun", &["BOD", "WIL"]),
    ("Recover from injury", &["BOD", "BOD"]),
    ("Resist fear", &["WIL"]),
    ("Resist toxin: contact", &["BOD"]),
    ("Resist toxin: ingested", &["BOD"]),
    ("Resist toxin: inhaled", &["BOD"]),
    ("Resist toxin: injected", &["BOD"]),
    ("Resist disease: contact", &["BOD"]),
    ("Resist disease: ingested", &["BOD"]),
    ("Resist disease: inhaled", &["BOD"]),
    ("Resist disease: injected", &["BOD"]),
    ("Resist physical addiction", &["BOD", "WIL"]),
    ("Resist mental addiction", &["LOG", "WIL"]),
    ("Resist direct mana spells", &["WIL"]),
    (PHYSICAL_SPELLS, &["BOD"]),
    ("Resist detection spells", &["WIL"]),
    ("Resist mana illusions", &["WIL"]),
    ("Resist physical illusions", &["INT"]),
    ("Resist mental manipulation", &["WIL"]),
    ("Resist physical manipulation", &["BOD"]),
    ("Resist Decrease Body", &["BOD"]),
    ("Resist Decrease Agility", &["AGI"]),
    ("Resist Decrease Reaction", &["REA"]),
    ("Resist Decrease Strength", &["STR"]),
    ("Resist Decrease Charisma", &["CHA"]),
    ("Resist Decrease Intuition", &["INT"]),
    ("Resist Decrease Logic", &["LOG"]),
    ("Resist Decrease Willpower", &["WIL"]),
];
const PHYSICAL_SPELLS: &str = k("Resist direct physical spells");

/// The test a tag adds dice to.
pub fn test_for(tag: &str, edition: Edition) -> Option<&'static str> {
    let name = SR5_TESTS.iter().find(|t| t.2 == tag)?.0;
    let has =
        edition != Edition::SR4 || name == SPELLS || SR4_TESTS.iter().any(|(of, _)| *of == name);
    has.then_some(name)
}

/// The test a tag makes unnecessary.
pub fn immunity_for(tag: &str) -> Option<&'static str> {
    let named = |t: &&(&str, _, _, &str)| !t.3.is_empty() && t.3 == tag;
    SR5_TESTS.iter().find(named).map(|t| t.0)
}

pub fn of(c: &ComputedCharacter, facts: &[SkillFacts]) -> Pools {
    let limits = match c.base.edition {
        Edition::SR4 => vec![],
        _ => limits(c),
    };
    let sum = |kind| total(&c.effects, kind, c.base.edition) as i32;
    Pools {
        skills: skills(c, facts),
        limits,
        tests: tests(c),
        wound_step: (3 + sum(EffectKind::WoundThreshold)).max(1),
        wound_offset: sum(EffectKind::WoundOffset).max(0),
        wound_shared: sum(EffectKind::WoundShared).max(0),
        sustain: sustaining(c),
        load: load::of(&c.base, attribute(c, "STR")),
        look_up: look_up(c),
    }
}

fn look_up(c: &ComputedCharacter) -> Vec<LookUp> {
    let mine = c.effects.iter().filter(|e| e.kind == EffectKind::LookUp);
    let all = mine.map(|e| LookUp {
        from: e.source.clone(),
        choice: e.detail.clone(),
        what: e.name.clone(),
    });
    all.collect()
}

fn sustaining(c: &ComputedCharacter) -> Sustaining {
    let mut psyche = c.base.items.iter();
    let psyche = psyche.any(|i| i.active && i.name == "Psyche");
    let dice = match c.base.rules().get(Rule::SustainDice) {
        usual if psyche => usual.min(1),
        usual => usual,
    };
    let free = c.effects.iter();
    let free = free.filter(|e| e.kind == EffectKind::FreeSustain && e.value >= 1.0);
    let force = |e: &Effect| {
        let limit = e.condition.strip_prefix("up to ");
        limit.and_then(|f| f.parse().ok()).unwrap_or(0)
    };
    let mut free: Vec<(i32, i32)> = free.map(|e| (force(e), e.value as i32)).collect();
    free.sort_by_key(|(force, _)| if *force == 0 { i32::MAX } else { *force });
    Sustaining { dice, free }
}

pub(super) fn attribute(c: &ComputedCharacter, code: &str) -> i32 {
    let a = &c.computed_attributes;
    i32::from(match code {
        "BOD" => a.body,
        "AGI" => a.agility,
        "REA" => a.reaction,
        "STR" => a.strength,
        "CHA" => a.charisma,
        "INT" => a.intuition,
        "LOG" => a.logic,
        "WIL" => a.willpower,
        "EDG" => a.edge,
        "MAG" => a.magic.unwrap_or(0),
        "RES" => a.resonance.unwrap_or(0),
        "DEP" => a.depth.unwrap_or(0),
        _ => 0,
    })
}

/// An attribute without what raises it.
fn natural(c: &ComputedCharacter, code: &str) -> i32 {
    let all = sheet::natural(&c.base.attributes).into_iter();
    let own = all.filter(|(own, _)| *own == code);
    own.map(|(_, value)| i32::from(value)).sum()
}

fn situational<'a>(effects: impl IntoIterator<Item = &'a Effect>) -> Vec<Situational> {
    let some = effects.into_iter().filter(|e| !e.condition.is_empty());
    some.map(|e| Situational {
        value: e.value as i32,
        when: conditions::said(&e.condition),
        source: e.source.clone(),
    })
    .collect()
}

// -- Skills --

struct Subject<'a> {
    name: String,
    attribute: &'a str,
    category: &'a str,
    group: &'a str,
    defaults: bool,
    exotic: bool,
    knowledge: bool,
    learned: i32,
    specializations: Vec<Specialization>,
}

fn skills(c: &ComputedCharacter, facts: &[SkillFacts]) -> Vec<SkillPool> {
    let base = &c.base;
    let mut all = vec![];
    for f in facts.iter().filter(|f| !f.exotic && !f.knowledge) {
        let own = base.skills.iter().find(|s| s.name == f.name);
        let groups = base.skill_groups.iter();
        let groups = groups.filter(|g| g.skills.contains(&f.name));
        let group = groups.map(|g| g.rating).max().unwrap_or(0);
        all.push(Subject {
            name: f.name.clone(),
            attribute: &f.attribute,
            category: &f.category,
            group: &f.group,
            defaults: f.defaults,
            exotic: false,
            knowledge: false,
            learned: own.map_or(0, |s| s.rating).max(group).into(),
            specializations: own.map(|s| s.specializations.clone()).unwrap_or_default(),
        });
    }
    // Exotic ones, and any the game data doesn't have.
    for s in &base.skills {
        if facts
            .iter()
            .any(|f| !f.exotic && !f.knowledge && f.name == s.name)
        {
            continue;
        }
        let covers = s.specializations.first().filter(|_| s.exotic);
        all.push(Subject {
            name: covers.map_or(s.name.clone(), |x| format!("{} ({})", s.name, x.name)),
            attribute: &s.linked_attribute,
            category: &s.category,
            group: "",
            defaults: false,
            exotic: s.exotic,
            knowledge: false,
            learned: s.rating.into(),
            specializations: match s.exotic {
                true => vec![],
                false => s.specializations.clone(),
            },
        });
    }
    let known = knowledge::all(c, facts);
    for k in known.iter().filter(|k| !k.native) {
        all.push(Subject {
            name: k.name.clone(),
            attribute: knowledge::attribute(&k.category),
            category: &k.category,
            group: "",
            defaults: false,
            exotic: false,
            knowledge: true,
            learned: k.rating.into(),
            specializations: k.specializations.clone(),
        });
    }
    let eased = eased(c, facts);
    let one = |s: Subject| {
        let eased = eased.contains(&s.group) || eased.contains(&s.name.as_str());
        skill(c, s, eased)
    };
    all.into_iter().map(one).collect()
}

/// Skills, and groups of skills, that are tried untrained at no penalty thanks to a reflex
/// recorder.
fn eased<'a>(c: &'a ComputedCharacter, facts: &'a [SkillFacts]) -> Vec<&'a str> {
    let helps = |e: &Effect| e.kind == EffectKind::RecorderEasesGroup;
    if !c.effects.iter().any(helps) {
        return vec![];
    }
    let recorder = |i: &&OwnedItem| i.in_use() && i.name.starts_with("Reflex Recorder");
    let recorded = c.base.items.iter().filter(recorder);
    let recorded = recorded
        .map(|i| i.choice.as_str())
        .filter(|s| !s.is_empty());
    let group = |skill| {
        let fact = facts.iter().find(|f| f.name == skill);
        let group = fact.map(|f| f.group.as_str());
        group.filter(|g| !g.is_empty()).unwrap_or(skill)
    };
    recorded.map(group).collect()
}

fn applies(e: &Effect, s: &Subject, edition: Edition) -> bool {
    let named = match e.kind {
        EffectKind::Skill => e.name == s.name,
        EffectKind::SkillGroup => !s.group.is_empty() && e.name == s.group,
        EffectKind::SkillCategory => e.name == s.category,
        EffectKind::SkillAttribute => e.name == s.attribute,
        EffectKind::PhysicalSkills => {
            s.category == "Physical Active" && matches!(s.attribute, "BOD" | "AGI" | "REA" | "STR")
        }
        _ => false,
    };
    named
        && match edition {
            Edition::SR4 => !e.exclude.contains(&s.name),
            _ => {
                let excluded = e.exclude.split(',').map(str::trim);
                let mut excluded = excluded.filter(|x| !x.is_empty());
                !excluded.any(|x| x == s.name || x == s.category)
            }
        }
}

/// The rating skill software and hardwiring give.
fn software(c: &ComputedCharacter, name: &str) -> i32 {
    let edition = c.base.edition;
    let best = |kind| {
        let mine = c.effects.iter().filter(|e| e.kind == kind);
        let mine = mine.filter(|e: &&Effect| e.name == name);
        mine.map(|e| e.value as i32).max().unwrap_or(0)
    };
    let wires = total(&c.effects, EffectKind::Skillwire, edition) as i32;
    let limit = match edition {
        Edition::SR4 => wires,
        _ => wires.min(total(&c.effects, EffectKind::SkillsoftAccess, edition) as i32),
    };
    best(EffectKind::Hardwire).max(best(EffectKind::Activesoft).min(limit))
}

fn skill(c: &ComputedCharacter, s: Subject, eased: bool) -> SkillPool {
    let edition = c.base.edition;
    let sr4 = edition == Edition::SR4;
    let mine: Vec<&Effect> = c
        .effects
        .iter()
        .filter(|e| applies(e, &s, edition))
        .collect();
    let always = || mine.iter().filter(|e| e.condition.is_empty());
    let raised = always().filter(|e| e.to_base).map(|e| e.value).sum::<f64>() as i32;
    let dice = always().filter(|e| !e.to_base).map(|e| {
        // SR4 has groups that only the best bonus of counts, except for these.
        let alone = matches!(e.kind, EffectKind::SkillGroup | EffectKind::PhysicalSkills);
        let group = e.group.as_deref().filter(|_| sr4 && !alone && !s.exotic);
        (e.value, group)
    });
    let dice = stack(dice, edition) as i32;

    let soft = match s.knowledge {
        true => knowledge::software(c, &s.name),
        false => software(c, &s.name),
    };
    let rating = if sr4 {
        // Bonuses to a rating need one to add to, and stop at half as much again.
        let plain = s.learned.max(soft);
        let most = match c.base.rules().on(Rule::BonusCap) {
            true => plain * 3 / 2,
            false => i32::MAX,
        };
        (plain + raised).min(most).max(0)
    } else {
        match s.learned {
            0 if raised <= 0 => soft,
            n => (n + raised).max(soft),
        }
    };
    let named = |kind, name: &str| {
        let mut of_kind = c.effects.iter().filter(|e: &&Effect| e.kind == kind);
        of_kind.any(|e| e.name == name)
    };
    let disabled = named(EffectKind::SkillDisabled, &s.name)
        || (!s.group.is_empty() && named(EffectKind::SkillGroupDisabled, s.group));
    // SR4's Incompetent lowers the highest rating possible, 6, to nothing.
    let hopeless = sr4 && 6.0 + mine.iter().map(|e| e.max).sum::<f64>() <= 0.0;
    let defaults = (s.defaults
        || named(EffectKind::AllowDefaulting, &s.name)
        || named(EffectKind::AllowDefaulting, ""))
        && !named(EffectKind::NoDefaulting, s.category);
    let locked =
        !s.knowledge && !learning::unlocked(&c.base, &c.effects, &s.name, s.category, s.group);
    let swap = |e: &&Effect| e.kind == EffectKind::SwapAttribute && e.name == s.attribute;
    let rolled = c.effects.iter().find(swap);
    let rolled = rolled.map_or(s.attribute, |e| e.detail.as_str());
    let attribute = match rolled {
        "MAG" => magic::magician_magic(c),
        code => attribute(c, code),
    };
    let mut situational = situational(mine);
    if rating > 0 {
        situational.extend(other_attributes(c, &s.name, rolled));
    }
    let untrained = c.base.rules().on(Rule::UntrainedBonuses);
    let pool = match rating {
        _ if disabled || hopeless || locked || (attribute <= 0 && !sr4) => None,
        0 if !defaults => None,
        0 if sr4 && !untrained => Some(attribute - 1),
        0 if sr4 => Some(attribute - 1 + raised + dice),
        0 => Some(attribute + dice - i32::from(!eased)),
        _ => Some(rating + attribute + dice),
    };
    let pool = pool.map(|p| match c.base.rules().on(Rule::PoolCap) {
        true => p.min((2 * (natural(c, rolled) + s.learned)).max(20)),
        false => p,
    });
    let specializations = specializations(c, &s.name, rating > 0, s.specializations);
    SkillPool {
        name: s.name,
        attribute: rolled.to_string(),
        knowledge: s.knowledge,
        rating,
        bonus: if rating == 0 && sr4 && !untrained {
            0
        } else {
            dice
        },
        own: pool.map(|p| p - attribute),
        pool: pool.map(|p| (p - habits::penalty(&c.base, &[rolled])).max(0)),
        specializations,
        situational,
    }
}

/// Better ways to roll a skill: with another attribute.
fn other_attributes(c: &ComputedCharacter, skill: &str, usual: &str) -> Vec<Situational> {
    let mine = c.effects.iter().filter(|e| e.kind == EffectKind::RollWith);
    let better = mine.filter(|e| e.name == skill).map(|e| Situational {
        value: match e.aug > 0.0 {
            true => natural(c, &e.detail) - attribute(c, usual),
            false => attribute(c, &e.detail) - attribute(c, usual),
        },
        when: match e.condition.as_str() {
            "" => say!("rolled with {attribute}", attribute = word(&e.detail)),
            spec => say!(
                "{spec}, rolled with {attribute}",
                spec = name("skills/specs", spec),
                attribute = word(&e.detail)
            ),
        },
        source: e.source.clone(),
    });
    better.filter(|s| s.value > 0).collect()
}

/// With what expertise adds, and what a shaken confidence takes away.
fn specializations(
    c: &ComputedCharacter,
    skill: &str,
    known: bool,
    mut all: Vec<Specialization>,
) -> Vec<Specialization> {
    let mine = |kind| {
        let of_kind = c.effects.iter().filter(move |e: &&Effect| e.kind == kind);
        of_kind.filter(|e| e.name == skill)
    };
    for e in mine(EffectKind::Expertise) {
        all.retain(|s| s.name != e.detail);
        all.push(Specialization {
            name: e.detail.clone(),
            bonus: e.value as u8,
            free: true,
            ..Default::default()
        });
    }
    if known && c.base.rules().on(Rule::ArtSpecializations) {
        let arts = c.base.items.iter().filter(|i| i.kind == ART);
        let arts: Vec<&str> = arts.map(|a| a.name.as_str()).collect();
        for e in mine(EffectKind::SpecializationOption) {
            let from_art = arts.contains(&e.source.as_str());
            if from_art && !all.iter().any(|s| s.name == e.detail) {
                all.push(Specialization {
                    name: e.detail.clone(),
                    bonus: 2,
                    free: true,
                    ..Default::default()
                });
            }
        }
    }
    if mine(EffectKind::NoSpecializations).next().is_some() {
        all.iter_mut().for_each(|s| s.bonus = 0);
    }
    all
}

// -- Limits and tests --

fn pool(c: &ComputedCharacter, name: &str, base: i32, matches: impl Fn(&Effect) -> bool) -> Pool {
    let mine: Vec<&Effect> = c.effects.iter().filter(|e| matches(e)).collect();
    let always = mine.iter().filter(|e| e.condition.is_empty());
    let entries = always.map(|e| (e.value, e.group.as_deref()));
    let bonus = stack(entries, c.base.edition) as i32;
    Pool {
        name: name.to_string(),
        value: (base + bonus).max(0),
        bonus,
        immune: false,
        unhurt: false,
        situational: situational(mine),
    }
}

pub(crate) fn limits(c: &ComputedCharacter) -> Vec<Pool> {
    let a = |code| attribute(c, code);
    let third = |sum: i32| sum.max(0).unsigned_abs().div_ceil(3) as i32;
    let essence = c
        .computed_attributes
        .essence
        .max(0)
        .unsigned_abs()
        .div_ceil(100) as i32;
    let of = |name, sum, kind| pool(c, name, third(sum), move |e: &Effect| e.kind == kind);
    let physical = 2 * a("STR") + a("BOD") + a("REA");
    let mental = 2 * a("LOG") + a("INT") + a("WIL");
    let social = 2 * a("CHA") + a("WIL") + essence;
    let mut out = vec![
        of("Physical", physical, EffectKind::PhysicalLimit),
        of("Mental", mental, EffectKind::MentalLimit),
        of("Social", social, EffectKind::SocialLimit),
    ];
    out[2].situational.extend(reputation::known(c));
    if c.computed_attributes.magic.is_some_and(|m| m > 0) {
        out.push(Pool {
            name: "Astral".to_string(),
            value: out[1].value.max(out[2].value),
            ..Pool::default()
        });
    }
    out
}

/// Whether wounds leave a test alone: SR4 (SR4A p. 163) says so of all resistance, SR5 (p. 169) only
/// of what is about taking fewer boxes.
fn unhurt(name: &str, edition: Edition) -> bool {
    let boxes = [
        "damage",
        "fatigue",
        "radiation",
        "sonic",
        "toxin",
        "disease",
        "direct",
    ];
    match name.strip_prefix("Resist ") {
        None => matches!(name, "Drain" | "Fading"),
        Some("judged intentions") => false,
        Some(what) => edition == Edition::SR4 || boxes.iter().any(|b| what.starts_with(b)),
    }
}

fn tests(c: &ComputedCharacter) -> Vec<Pool> {
    let sum = |codes: &[&str]| codes.iter().map(|code| attribute(c, code)).sum::<i32>();
    // With what else counts besides attributes, such as armor.
    let with = |name: &'static str, codes: &[&str], more: i32, kind: Option<EffectKind>| {
        let base = sum(codes) + more - habits::penalty(&c.base, codes);
        pool(c, name, base, move |e| {
            Some(e.kind) == kind || (e.kind == EffectKind::Test && e.name == name)
        })
    };
    let of = |name, codes: &[&str], kind| with(name, codes, 0, kind);
    let judge = Some(EffectKind::JudgeIntentions);
    let resist = Some(EffectKind::DamageResistance);
    let dodge = Some(EffectKind::Dodge);
    let armor = c.effective_armor as i32;
    let sr4 = c.base.edition == Edition::SR4;
    let mut out = vec![
        of(k("Composure"), &["WIL", "CHA"], Some(EffectKind::Composure)),
        of(k("Judge intentions"), &["INT", "CHA"], judge),
        of(k("Memory"), &["LOG", "WIL"], Some(EffectKind::Memory)),
        of(k("Lift and carry"), &["STR", "BOD"], None),
    ];
    let drain = magic::drain_attributes(&c.base);
    if !drain.is_empty() {
        let codes: Vec<&str> = drain.iter().map(String::as_str).collect();
        let resist = Some(EffectKind::DrainResistance);
        out.push(of(k("Drain"), &codes, resist));
    }
    let fading = c.computed_attributes.resonance;
    let fading = fading.map(|_| resonance::fading_attributes(&c.base));
    if let Some(codes) = fading {
        let codes: Vec<&str> = codes.iter().map(String::as_str).collect();
        out.push(of(k("Fading"), &codes, None));
    }
    if sr4 {
        let impact = c.impact_armor.unwrap_or(c.effective_armor) as i32;
        out.push(of(k("Defense"), &["REA"], dodge));
        out.push(with(k("Resist damage: ballistic"), &["BOD"], armor, resist));
        out.push(with(k("Resist damage: impact"), &["BOD"], impact, resist));
    } else {
        out.push(of(k("Defense"), &["REA", "INT"], dodge));
        out.push(with(k("Resist damage"), &["BOD"], armor, resist));
    }
    let against_spells = pool(c, SPELLS, 0, |e| {
        e.kind == EffectKind::Test && e.name == SPELLS
    });
    let mut listed: Vec<(&'static str, &[&str])> = SR4_TESTS.to_vec();
    if !sr4 {
        listed = SR5_TESTS.iter().map(|t| (t.0, t.1)).collect();
        listed.retain(|(_, codes)| !codes.is_empty());
    }
    for (name, codes) in listed {
        let kind = (name == "Resist judged intentions").then_some(EffectKind::JudgeIntentions);
        let mut test = of(name, codes, kind);
        let magical = ["spells", "illusions", "manipulation", "Decrease"];
        if magical.iter().any(|m| name.contains(m)) {
            test.value += against_spells.bonus;
            test.bonus += against_spells.bonus;
        }
        let heals = |e: &Effect| e.kind == EffectKind::EssenceHeals && e.name == name;
        if c.effects.iter().any(heals) {
            // Only whole points count.
            let essence = c.computed_attributes.essence.max(0) / 100;
            test.value += essence;
            test.bonus += essence;
        }
        test.immune = c
            .effects
            .iter()
            .any(|e| e.kind == EffectKind::Immunity && e.name == name);
        out.push(test);
    }
    for test in &mut out {
        test.unhurt = unhurt(&test.name, c.base.edition);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{qualities::Quality, skills::Skill};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn facts() -> Vec<SkillFacts> {
        let f = |name: &str, attribute: &str, category: &str, group: &str, defaults| SkillFacts {
            name: name.to_string(),
            attribute: attribute.to_string(),
            category: category.to_string(),
            group: group.to_string(),
            defaults,
            ..Default::default()
        };
        vec![
            f("Pistols", "AGI", "Combat Active", "Firearms", true),
            f("Sneaking", "AGI", "Physical Active", "Stealth", true),
            f("Medicine", "LOG", "Technical Active", "Biotech", false),
            f("Con", "CHA", "Social Active", "Acting", true),
        ]
    }

    #[test]
    fn wounds_leave_resistance_alone() {
        let hurt = |edition| {
            let tests = pools(edition, &[]).tests.into_iter();
            let hurt = tests.filter(|t| !t.unhurt).map(|t| t.name);
            hurt.collect::<Vec<_>>()
        };
        let (sr4, sr5) = (hurt(Edition::SR4), hurt(Edition::SR5));
        assert!(sr5.iter().any(|n| n == "Resist judged intentions"));
        for both in ["Defense", "Surprise", "Memory"] {
            assert!(sr4.iter().any(|n| n == both), "{both}: {sr4:?}");
            assert!(sr5.iter().any(|n| n == both), "{both}: {sr5:?}");
        }
        // Being fooled costs no boxes, and only SR4 leaves out all resistance.
        assert!(sr5.iter().any(|n| n == "Resist mana illusions"));
        assert!(!sr4.iter().any(|n| n == "Resist mana illusions"));
        for none in ["Resist damage", "Resist toxin", "Resist direct"] {
            assert!(!sr4.iter().any(|n| n.starts_with(none)), "{none}");
            assert!(!sr5.iter().any(|n| n.starts_with(none)), "{none}");
        }
    }

    /// A character with 3 in everything, Pistols 4, and one quality for each bonus.
    fn pools(edition: Edition, bonuses: &[Value]) -> Pools {
        let mut c = base(edition);
        c.skills.push(Skill {
            name: "Pistols".to_string(),
            rating: 4,
            ..Default::default()
        });
        for (i, bonus) in bonuses.iter().enumerate() {
            c.qualities.push(Quality {
                name: format!("Quality {i}"),
                data: Some(json!({ "bonus": bonus })),
                choice: "Pistols".to_string(),
                ..Quality::default()
            });
        }
        let sheet = match edition {
            Edition::SR4 => SR4Rules.apply_improvements(&c, &[]),
            _ => SR5Rules.apply_improvements(&c, &[]),
        };
        of(&sheet, &facts())
    }

    fn dice(p: &Pools, name: &str) -> Option<i32> {
        p.skills.iter().find(|s| s.name == name).unwrap().pool
    }

    fn value(list: &[Pool], name: &str) -> i32 {
        list.iter().find(|s| s.name == name).unwrap().value
    }

    #[test]
    fn trained_untrained_and_impossible_skills() {
        for edition in [Edition::SR4, Edition::SR5] {
            let p = pools(edition, &[]);
            assert_eq!(dice(&p, "Pistols"), Some(7));
            assert_eq!(dice(&p, "Sneaking"), Some(2));
            assert_eq!(dice(&p, "Medicine"), None);
        }
    }

    #[test]
    fn bonuses_for_the_skill_its_group_category_and_attribute_add_up() {
        let all = [
            json!({"specificskill": {"name": "Pistols", "bonus": "1"}}),
            json!({"skillgroup": {"name": "Firearms", "bonus": "1"}}),
            json!({"skillcategory": {"name": "Combat Active", "bonus": "1"}}),
            json!({"skillattribute": {"name": "AGI", "bonus": "1"}}),
            json!({"skillcategory": {"name": "Combat Active", "bonus": "5", "exclude": "Pistols"}}),
        ];
        for edition in [Edition::SR4, Edition::SR5] {
            assert_eq!(dice(&pools(edition, &all), "Pistols"), Some(11));
        }
        // Untrained, SR5 counts bonuses and SR4 doesn't.
        assert_eq!(dice(&pools(Edition::SR5, &all), "Sneaking"), Some(3));
        assert_eq!(dice(&pools(Edition::SR4, &all), "Sneaking"), Some(2));
    }

    #[test]
    fn only_sr4_groups_bonuses() {
        let same = [
            json!({"@unique": "x", "specificskill": {"name": "Pistols", "bonus": "1"}}),
            json!({"@unique": "x", "skillcategory": {"name": "Combat Active", "bonus": "2"}}),
        ];
        assert_eq!(dice(&pools(Edition::SR4, &same), "Pistols"), Some(9));
        assert_eq!(dice(&pools(Edition::SR5, &same), "Pistols"), Some(10));
    }

    #[test]
    fn situational_bonuses_are_listed_and_not_added() {
        let bonus = json!({
            "skillcategory": {"name": "Combat Active", "bonus": "2",
                "condition": "LimitCondition_SkillsActiveGymnasticsClimbing"},
            "limitmodifier": {"limit": "Social", "value": "-1"},
        });
        let p = pools(Edition::SR5, &[bonus]);
        let pistols = p.skills.iter().find(|s| s.name == "Pistols").unwrap();
        assert_eq!(pistols.pool, Some(7));
        assert_eq!(pistols.situational[0].when, "gymnastics climbing");
        assert_eq!(pistols.situational[0].value, 2);
        let social = p.limits.iter().find(|l| l.name == "Social").unwrap();
        assert_eq!((social.value, social.situational[0].value), (5, -1));
        assert_eq!(social.situational[0].when, "all tests");
    }

    #[test]
    fn skills_can_be_closed_or_opened() {
        let p = |bonus| pools(Edition::SR5, &[bonus]);
        assert_eq!(
            dice(&p(json!({"skilldisable": "Pistols"})), "Pistols"),
            None
        );
        assert_eq!(
            dice(&p(json!({"skillgroupdisable": "Acting"})), "Con"),
            None
        );
        let closed = json!({"blockskillcategorydefaulting": "Social Active"});
        assert_eq!(dice(&p(closed), "Con"), None);
        let open = json!({"allowskilldefaulting": ""});
        assert_eq!(dice(&p(open), "Medicine"), Some(2));
    }

    #[test]
    fn skill_software_needs_wires_and_access() {
        let soft = json!({"activesoft": {"val": "6"}});
        let wires = json!({"skillwire": "5"});
        let access = json!({"skillsoftaccess": "6"});
        let p = pools(Edition::SR5, &[soft.clone(), wires.clone()]);
        assert_eq!(dice(&p, "Pistols"), Some(7), "nothing reads the software");
        let p = pools(Edition::SR5, &[soft, wires, access]);
        assert_eq!(dice(&p, "Pistols"), Some(8));
        let p = pools(Edition::SR5, &[json!({"hardwires": "6"})]);
        assert_eq!(dice(&p, "Pistols"), Some(9));
    }

    #[test]
    fn an_sr4_rating_grows_by_half_at_most() {
        let bonus =
            json!({"specificskill": {"name": "Pistols", "bonus": "3", "applytorating": "yes"}});
        assert_eq!(
            dice(
                &pools(Edition::SR4, std::slice::from_ref(&bonus)),
                "Pistols"
            ),
            Some(9)
        );
        assert_eq!(dice(&pools(Edition::SR5, &[bonus]), "Pistols"), Some(10));
    }

    #[test]
    fn an_sr4_character_can_be_hopeless_at_something() {
        let bonus = json!({"specificskill": {"name": "Sneaking", "max": "-6"}});
        assert_eq!(dice(&pools(Edition::SR4, &[bonus]), "Sneaking"), None);
    }

    #[test]
    fn limits_and_tests() {
        let p = pools(
            Edition::SR5,
            &[json!({
                "physicallimit": "1", "composure": "2", "toxincontactresist": "3",
                "toxininhalationimmune": "", "spellresistance": "2",
                "mentalmanipulationresist": "1", "judgeintentionsoffense": "1",
                "damageresistance": "1", "dodge": "1",
            })],
        );
        // (2x3 + 3 + 3) / 3 is 4; Social has Essence 6 in place of an attribute.
        assert_eq!(value(&p.limits, "Physical"), 5);
        assert_eq!(value(&p.limits, "Mental"), 4);
        assert_eq!(value(&p.limits, "Social"), 5);
        assert_eq!(p.limits.len(), 3, "nothing astral without Magic");
        for (name, expected) in [
            ("Composure", 8),
            ("Judge intentions", 7),
            ("Resist judged intentions", 6),
            ("Resist toxin: contact", 9),
            ("Resist toxin: injected", 6),
            ("Resist mental manipulation", 9),
            ("Resist direct mana spells", 5),
            ("Resist damage", 4),
            ("Defense", 7),
        ] {
            assert_eq!(value(&p.tests, name), expected, "{name}");
        }
        let inhaled = p.tests.iter().find(|t| t.name == "Resist toxin: inhaled");
        assert!(inhaled.unwrap().immune);
        assert!(pools(Edition::SR4, &[]).limits.is_empty());
    }

    #[test]
    fn tolerating_pain_delays_the_penalties() {
        let bonus = json!({"conditionmonitor": {"threshold": "1", "thresholdoffset": "2"}});
        let p = pools(Edition::SR5, &[bonus]);
        assert_eq!((p.wound_step, p.wound_offset), (4, 2));
        let p = pools(Edition::SR5, &[]);
        assert_eq!((p.wound_step, p.wound_offset), (3, 0));
    }

    /// Core p. 460: a number of boxes in all, not on each monitor.
    #[test]
    fn boxes_ignored_on_either_monitor_are_kept_apart() {
        let bonus = json!({"conditionmonitor": {"sharedthresholdoffset": "3"}});
        let p = pools(Edition::SR5, &[bonus]);
        assert_eq!((p.wound_offset, p.wound_shared), (0, 3));
        assert_eq!(pools(Edition::SR5, &[]).wound_shared, 0);
    }
}
