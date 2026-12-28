//! What it costs in karma to learn more in play, and what can't be learned. Rules are in
//! `docs/parity/creation-sr4.md` and `creation-sr5.md`; the prices of levels are shared with
//! creation.

use crate::model::said::{Arg, IntoArg, Joint, Said, list, name, word};
use crate::say;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::downtime::{self, Times};
use super::effects::{Effect, EffectKind, Limits, effective_limits, skills::counts, stack};
use super::knowledge::{CATEGORIES, native_languages};
use super::pools::SkillFacts;
use super::{
    ai, allies, changed, critter, feeding, habits, magic, magic_prices, natural_magic, people,
    quickening, resonance, sheet, spell_limits, two_forms,
};
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    critter::Critter,
    edition::Edition,
    magic::MagicTradition,
    rule_table::{Rule, Rules},
    skills::{Skill, Specialization},
};
use crate::rules::martial_arts::{self, Prices};

/// Something that can be raised by one level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Raise {
    /// Empty for a knowledge skill still to be named.
    pub name: String,
    /// What an exotic skill covers. Empty for a new one.
    pub subject: String,
    pub category: String,
    pub attribute: String,
    pub exotic: bool,
    /// Skills in a group.
    pub members: Vec<String>,
    pub from: u8,
    /// The highest it can be.
    pub most: i32,
    /// Price of the next level.
    pub karma: i32,
    /// Why it can't be raised. Empty: it can.
    pub blocked: Said,
    /// Price of a specialization. None: it can't have another.
    pub specialization: Option<i32>,
    /// The skill group that raising or specializing it alone breaks for good. Empty: none.
    #[serde(default)]
    pub breaks: String,
    /// SR6: price of turning a specialization into an expertise. None: it can't be done now.
    #[serde(default)]
    pub expertise: Option<i32>,
    /// How long the next level takes in play, and a specialization and an expertise.
    #[serde(default)]
    pub takes: Said,
    #[serde(default)]
    pub special_takes: Said,
    #[serde(default)]
    pub expert_takes: Said,
    /// Specializations to suggest, or names of new knowledge skills.
    pub suggestions: Vec<String>,
}

/// Everything karma can raise.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Learning {
    pub attributes: Vec<Raise>,
    /// Active skills, learned or not.
    pub skills: Vec<Raise>,
    pub groups: Vec<Raise>,
    pub knowledge: Vec<Raise>,
    /// A new knowledge skill, by category.
    pub new_knowledge: Vec<Raise>,
    pub martial_arts: Prices,
    /// Karma for each point of a positive quality in play.
    pub quality_karma: i32,
    /// The same for the few that never cost double.
    pub single_quality_karma: i32,
    /// Karma for each point of a drawback bought off.
    pub buy_off_karma: i32,
    /// How long the rest takes.
    #[serde(default)]
    pub times: Times,
}

// -- Prices --

/// What a level is of.
#[derive(Debug, Clone, Copy)]
pub enum Trait<'a> {
    /// By its code, such as BOD.
    Attribute(&'a str),
    /// Skills by their category; groups by those of their members.
    Active(&'a str),
    Knowledge(&'a str),
    Group(&'a [String]),
}

/// Levels are priced by their new rating.
fn level(what: Trait, to: i32, rules: Rules) -> i32 {
    use Rule::*;
    let (new, more) = match what {
        Trait::Attribute(_) => return rules.get(AttributeKarma) * to,
        Trait::Active(_) => (NewSkillKarma, SkillKarma),
        Trait::Knowledge(_) => (NewKnowledgeKarma, KnowledgeKarma),
        Trait::Group(_) => (NewGroupKarma, GroupKarma),
    };
    match to {
        1 => rules.get(new),
        _ if to > 6 && rules.edition == Edition::SR4 && matches!(what, Trait::Active(_)) => {
            2 * rules.get(more) * to
        }
        _ => rules.get(more) * to,
    }
}

/// Karma to go from one rating to a higher one.
pub fn cost<'a>(
    what: Trait,
    from: i32,
    to: i32,
    effects: &[Effect],
    rules: impl Into<Rules<'a>>,
    in_play: bool,
) -> i32 {
    let rules = rules.into();
    let least = match rules.edition {
        _ if !in_play => 0,
        Edition::SR4 => 0,
        _ => (to - from).max(0),
    };
    round_up(exact_cost(what, from, to, effects, rules, in_play)).max(least)
}

/// The same before rounding, for adding up.
pub fn exact_cost(
    what: Trait,
    from: i32,
    to: i32,
    effects: &[Effect],
    rules: Rules,
    in_play: bool,
) -> f64 {
    if to <= from {
        return 0.0;
    }
    let free = |category: &str| {
        let mut all = effects.iter();
        all.any(|e| e.kind == EffectKind::FreeFirstLevel && e.name == category)
    };
    let mut first = from + 1;
    if matches!(what, Trait::Knowledge(c) if from == 0 && free(c)) {
        first += 1;
    }
    let levels = || first..=to;
    let sum: f64 = levels().map(|t| f64::from(level(what, t, rules))).sum();
    let (mut percent, mut extra) = (1.0, 0.0);
    for e in effects.iter().filter(|e| counts(e, in_play)) {
        use EffectKind::*;
        let (adds, multiplies) = match what {
            Trait::Attribute(code) => (e.kind == AttributeKarma && e.name == code, false),
            Trait::Active(c) => (
                e.kind == ActiveKarma || (e.kind == CategoryKarma && e.name == c),
                e.kind == CategoryKarmaPercent && e.name == c,
            ),
            Trait::Knowledge(c) => (
                e.kind == KnowledgeKarma || (e.kind == CategoryKarma && e.name == c),
                e.kind == CategoryKarmaPercent && e.name == c,
            ),
            Trait::Group(all) => (false, e.kind == GroupKarmaPercent && all.contains(&e.name)),
        };
        if adds {
            let within =
                |t: &i32| f64::from(*t) >= e.min && (e.max == 0.0 || f64::from(*t) <= e.max);
            extra += e.value * levels().filter(within).count() as f64;
        }
        if multiplies {
            percent *= e.value / 100.0;
        }
    }
    sum * percent + extra
}

/// What a character being made has that changes prices.
pub fn effects_of(draft: &CharacterDraft) -> Vec<Effect> {
    sheet::compute(&draft.as_base(), draft.racial_limits.as_ref()).effects
}

/// Any part of a point costs a whole one.
pub fn round_up(karma: f64) -> i32 {
    (karma - 1e-9).ceil() as i32
}

/// What a level of a group costs more than the same level of each of its skills. Less than nothing
/// when the group is cheaper.
pub fn less_as_group(level: i32, size: u8, rules: Rules) -> i32 {
    let price = |what| self::level(what, level, rules);
    price(Trait::Group(&[])) - i32::from(size) * price(Trait::Active(""))
}

/// `what` is the skill's kind, active or knowledge.
pub fn specialization(what: Trait, effects: &[Effect], rules: Rules, in_play: bool) -> i32 {
    let (each, category) = match what {
        Trait::Knowledge(category) => (Rule::KnowledgeSpecializationKarma, category),
        Trait::Active(category) => (Rule::SpecializationKarma, category),
        Trait::Attribute(_) | Trait::Group(_) => return 0,
    };
    if rules.edition == Edition::SR4 {
        return rules.get(each);
    }
    let kind = EffectKind::SpecializationKarmaPercent;
    let percent = percent(kind, category, effects, in_play);
    round_up(f64::from(rules.get(each) * percent) / 100.0)
}

/// What bonuses make of a category's price, in percent.
pub fn percent(kind: EffectKind, category: &str, effects: &[Effect], in_play: bool) -> i32 {
    let mine = effects.iter().filter(|e| e.kind == kind);
    let mine = mine.filter(|e| e.name == category && counts(e, in_play));
    (100.0 * mine.map(|e| e.value / 100.0).product::<f64>()) as i32
}

// -- What can be learned --

/// A skill's rating, its own or its group's.
pub fn learned(base: &CharacterBase, skill: &str) -> u8 {
    let own = base.skills.iter().filter(|s| s.name == skill && !s.exotic);
    let own = own.map(|s| s.rating).max().unwrap_or(0);
    let groups = base.skill_groups.iter();
    let groups = groups.filter(|g| g.skills.iter().any(|s| s == skill));
    own.max(groups.map(|g| g.rating).max().unwrap_or(0))
}

/// Whether the character's talent, if the skill needs one, covers it.
pub fn unlocked(
    base: &CharacterBase,
    effects: &[Effect],
    name: &str,
    category: &str,
    group: &str,
) -> bool {
    let magical = category == "Magical Active";
    let resonance = category == "Resonance Active";
    if !magical && !resonance {
        return true;
    }
    if base.edition == Edition::SR4 {
        // Its data doesn't tell talents apart.
        return match magical {
            true if natural_magic::dormant(base).is_some() => {
                natural_magic::sr4_skill(base, name, group)
            }
            true => base.attributes.magic.is_some(),
            false => base.attributes.resonance.is_some(),
        };
    }
    let covers = |talent: &str| match talent {
        "Magician" => magical,
        "Adept" | "Aware" | "Explorer" => magical && group.is_empty(),
        "Sorcery" | "Conjuring" | "Enchanting" => magical && (group.is_empty() || group == talent),
        "Technomancer" => resonance,
        one => one == name,
    };
    let talents = [
        "Magician",
        "Adept",
        "Aware",
        "Explorer",
        "Sorcery",
        "Conjuring",
        "Enchanting",
        "Technomancer",
    ];
    let all = effects.iter();
    let given: Vec<&str> = all
        .filter(|e| e.kind == EffectKind::UnlockSkills)
        .map(|e| e.name.as_str())
        .collect();
    // With priorities the talent isn't a quality.
    let chosen = match base.magic_tradition {
        _ if given.iter().any(|g| talents.contains(g)) => None,
        Some(MagicTradition::Magician | MagicTradition::MysticAdept) => Some("Magician"),
        Some(MagicTradition::Adept) => Some("Adept"),
        Some(MagicTradition::Technomancer) => Some("Technomancer"),
        Some(aspected) => aspected.aspect(),
        None => None,
    };
    given.into_iter().chain(chosen).any(covers)
}

/// How much a quality raises or lowers the most a skill can be.
fn lifted(effects: &[Effect], name: &str) -> i32 {
    let mine = effects.iter().filter(|e| e.kind == EffectKind::Skill);
    mine.filter(|e| e.name == name).map(|e| e.max).sum::<f64>() as i32
}

/// Highest rating a skill can start at. `usual` is what other skills can.
pub fn most_at_creation(effects: &[Effect], name: &str, usual: i32) -> u8 {
    (usual + lifted(effects, name)).clamp(0, 255) as u8
}

/// What a character being made can't have learned, by the field it is about.
pub fn creation_problems(draft: &CharacterDraft) -> Vec<(&'static str, Said)> {
    let effects = effects_of(draft);
    let base = draft.as_base();
    let has = |kind, name: &str| effects.iter().any(|e| e.kind == kind && e.name == name);
    let mut out = vec![];
    for group in &draft.skill_groups {
        let mut categories = group.categories.iter();
        if categories.any(|c| has(EffectKind::NoGroups, c))
            || has(EffectKind::SkillGroupDisabled, &group.name)
        {
            let problem = say!(
                "{name} can't be learned as a group",
                name = name("skills/skillgroups", &group.name)
            );
            out.push(("skill_groups", problem));
        }
    }
    for skill in &draft.skills {
        let mut groups = draft.skill_groups.iter();
        let group = groups.find(|g| g.rating > 0 && g.skills.contains(&skill.name));
        if let Some(group) = group
            && !skill.exotic
            && skill.rating > group.rating
            && !base.rules().on(Rule::SkillsAboveGroup)
        {
            let problem = say!(
                "{name} can't be raised above its group {group}",
                name = name("skills/skills", &skill.name),
                group = name("skills/skillgroups", &group.name)
            );
            out.push(("skills", problem));
        }
        if has(EffectKind::SkillDisabled, &skill.name) {
            out.push((
                "skills",
                say!(
                    "{name} can't be learned",
                    name = name("skills/skills", &skill.name)
                ),
            ));
        }
        let group = skill.group.as_deref().unwrap_or_default();
        if !unlocked(&base, &effects, &skill.name, &skill.category, group) {
            out.push((
                "skills",
                say!(
                    "{name} needs the talent for it",
                    name = name("skills/skills", &skill.name)
                ),
            ));
        }
    }
    for (at, skill) in draft.skills.iter().enumerate().filter(|(_, s)| s.exotic) {
        let same = |s: &Skill| s.name == skill.name && s.subject() == skill.subject();
        if skill.subject().is_empty() {
            out.push((
                "skills",
                say!(
                    "{name}: say what it is for",
                    name = name("skills/skills", &skill.name)
                ),
            ));
        } else if draft.skills[..at].iter().any(same) {
            let problem = say!(
                "{name} ({subject}) is listed twice",
                name = name("skills/skills", &skill.name),
                subject = skill.subject()
            );
            out.push(("skills", problem));
        }
    }
    let native = draft.knowledge_skills.iter().filter(|k| k.native).count();
    let most = native_languages(&effects, &draft.qualities, draft.edition);
    if native > most {
        let problem = say!("{native} native languages; {most} allowed", native, most);
        out.push(("knowledge_skills", problem));
    }
    let arts = martial_arts::problems(draft, &effects, false);
    out.extend(arts.into_iter().map(|p| ("martial_arts", p)));
    out
}

/// What a character being made can learn. The karma in it is for play, except the martial arts'.
pub fn at_creation(c: &ComputedCharacter, facts: &[SkillFacts], karma: bool) -> Learning {
    let mut out = of(c, facts);
    let rules = c.base.rules();
    let in_play = rules.get(Rule::SkillInPlay);
    for (all, most) in [
        (&mut out.skills, Rule::SkillAtCreation),
        (&mut out.groups, Rule::GroupAtCreation),
        (&mut out.knowledge, Rule::KnowledgeAtCreation),
        (&mut out.new_knowledge, Rule::KnowledgeAtCreation),
    ] {
        for r in all {
            r.most += rules.get(most) - in_play;
        }
    }
    out.martial_arts = martial_arts::prices(&c.effects, rules, karma);
    out
}

struct Learner<'a> {
    c: &'a ComputedCharacter,
    facts: &'a [SkillFacts],
    edition: Edition,
}

pub fn of(c: &ComputedCharacter, facts: &[SkillFacts]) -> Learning {
    let learner = Learner {
        c,
        facts,
        edition: c.base.edition,
    };
    let knowledge = c.base.knowledge_skills.iter();
    let mut out = Learning {
        attributes: [learner.attributes(), learner.animal()].concat(),
        skills: learner.skills(),
        groups: learner.groups(),
        knowledge: knowledge
            .filter(|k| !k.native)
            .map(|k| {
                let mut raise = learner.knowledge(&k.name, &k.category, k.rating);
                raise.specialization = learner.another(
                    &k.name,
                    k.rating,
                    &k.specializations,
                    Trait::Knowledge(&k.category),
                );
                raise
            })
            .collect(),
        new_knowledge: CATEGORIES
            .iter()
            .map(|category| {
                let known = facts
                    .iter()
                    .filter(|f| f.knowledge && f.category == *category);
                Raise {
                    suggestions: known.map(|f| f.name.clone()).collect(),
                    ..learner.knowledge("", category, 0)
                }
            })
            .collect(),
        martial_arts: martial_arts::prices(&c.effects, c.base.rules(), true),
        quality_karma: c.base.rules().quality_in_play(false),
        single_quality_karma: c.base.rules().quality_in_play(true),
        buy_off_karma: c.base.rules().buying_off(),
        times: Times::default(),
    };
    downtime::write(c, &mut out);
    out
}

impl Learner<'_> {
    fn cost(&self, what: Trait, from: u8) -> i32 {
        let from = i32::from(from);
        cost(
            what,
            from,
            from + 1,
            &self.c.effects,
            self.c.base.rules(),
            true,
        )
    }

    fn has(&self, kind: EffectKind, name: &str) -> bool {
        let mut all = self.c.effects.iter();
        all.any(|e| e.kind == kind && e.name == name)
    }

    /// Highest rating in play. Aptitude raises it, and Incompetent lowers it to nothing.
    fn most(&self, name: &str, now: u8) -> i32 {
        // A critter can be better than that at what it is made for.
        let own = self.critter().map_or(0, |_| now.into());
        self.usual_most().max(own) + lifted(&self.c.effects, name)
    }

    fn critter(&self) -> Option<&Critter> {
        let limits = self.c.base.racial_limits.as_ref();
        limits.and_then(|l| l.critter.as_ref())
    }

    fn most_edge(&self, (min, max): (u8, u8)) -> (u8, u8) {
        (min, ai::most_edge(&self.c.base).unwrap_or(max))
    }

    fn usual_most(&self) -> i32 {
        let critter = self.critter().map_or(0, |c| c.most_skill);
        let most = self.c.base.rules().get(Rule::SkillInPlay);
        most.max(critter.into())
    }

    fn at_most(&self, rating: u8, most: i32) -> Said {
        match i32::from(rating) >= most {
            true if most <= 0 => say!("Can't be learned"),
            true => say!("{most} is the highest", most),
            false => Said::default(),
        }
    }

    /// Those of the other form, raised by themselves (Run Faster p. 102).
    fn animal(&self) -> Vec<Raise> {
        let Some(base) = two_forms::as_animal(&self.c.base) else {
            return vec![];
        };
        let c = ComputedCharacter {
            base,
            ..self.c.clone()
        };
        let all = Learner {
            c: &c,
            facts: self.facts,
            edition: self.edition,
        }
        .attributes();
        let names = all.into_iter().zip(two_forms::ANIMAL);
        names
            .map(|(raise, name)| Raise {
                name: name.to_string(),
                ..raise
            })
            .collect()
    }

    fn attributes(&self) -> Vec<Raise> {
        let a = &self.c.base.attributes;
        let limits = self.c.base.racial_limits.as_ref();
        let after_loss = self.c.base.rules().on(Rule::SpecialAfterLoss);
        let lost = self.c.base.essence();
        [
            ("body", "BOD", a.body, limits.map(|l| l.body)),
            ("agility", "AGI", a.agility, limits.map(|l| l.agility)),
            ("reaction", "REA", a.reaction, limits.map(|l| l.reaction)),
            ("strength", "STR", a.strength, limits.map(|l| l.strength)),
            ("willpower", "WIL", a.willpower, limits.map(|l| l.willpower)),
            ("logic", "LOG", a.logic, limits.map(|l| l.logic)),
            ("intuition", "INT", a.intuition, limits.map(|l| l.intuition)),
            ("charisma", "CHA", a.charisma, limits.map(|l| l.charisma)),
            (
                "edge",
                "EDG",
                a.edge,
                limits.map(|l| self.most_edge(l.edge)),
            ),
        ]
        .into_iter()
        .chain(
            a.depth
                .map(|now| ("depth", "DEP", now, limits.and_then(|l| l.depth))),
        )
        .chain(a.magic.map(|now| {
            // Each grade of initiation raises the most.
            let usual = if changed::is_zombie(&self.c.base) {
                1
            } else {
                6
            };
            let natural = natural_magic::dormant(&self.c.base).map(|n| (n.start, n.max));
            let own = self.critter().and_then(|c| c.magic).or(natural);
            let own = own.unwrap_or((1, usual));
            let most = own.1.saturating_add(self.c.initiation_grade);
            // What Essence doesn't carry would be gone at once.
            let fed = feeding::highest_magic(&self.c.base);
            let most = fed.map_or(most, |most| most.clamp(0, 255) as u8);
            ("magic", "MAG", now, Some((own.0, most)))
        }))
        .chain(a.resonance.map(|now| {
            let own = self.critter().and_then(|c| c.resonance).unwrap_or((1, 6));
            let most = own.1.saturating_add(self.c.submersion_grade);
            ("resonance", "RES", now, Some((own.0, most)))
        }))
        .map(|(name, code, value, limits)| {
            // Some bonuses change the natural value, which is what the next level is priced by.
            let of = |(min, max): (u8, u8)| Limits {
                min: min.into(),
                max: max.into(),
                aug: max.into(),
            };
            let metatype = of(limits.unwrap_or((value, u8::MAX)));
            let range = effective_limits(&self.c.effects, code, metatype);
            let mine = self.c.effects.iter().filter(|e| {
                e.kind == EffectKind::Attribute
                    && e.to_base
                    && e.condition.is_empty()
                    && e.name.eq_ignore_ascii_case(code)
            });
            let bonus = stack(mine.map(|e| (e.value, e.group.as_deref())), self.edition);
            let least = self.c.base.rules().least(range.min);
            let natural = f64::from(value) - metatype.min + least + bonus;
            let special = matches!(code, "EDG" | "MAG" | "RES");
            let natural_after_loss = match code {
                "MAG" if after_loss => natural - f64::from(lost.magic_loss),
                "RES" if after_loss => natural - f64::from(lost.resonance_loss),
                _ => natural,
            };
            let from_one = !special && self.c.base.rules().on(Rule::AttributesFromOne);
            let priced = match from_one {
                true => natural - (range.min - 1.0).max(0.0),
                false => natural_after_loss,
            };
            Raise {
                name: name.to_string(),
                attribute: code.to_string(),
                from: value,
                most: range.max as i32,
                karma: self.cost(Trait::Attribute(code), priced.clamp(0.0, 200.0) as u8),
                blocked: self.at_most(natural.clamp(0.0, 255.0) as u8, range.max as i32),
                ..Default::default()
            }
        })
        .collect()
    }

    fn suggestions(&self, name: &str, facts: Option<&SkillFacts>) -> Vec<String> {
        let mut all = facts.map_or(vec![], |f| f.specializations.clone());
        let more = self.c.effects.iter();
        let more = more.filter(|e| e.kind == EffectKind::SpecializationOption && e.name == name);
        for e in more {
            if !all.contains(&e.detail) {
                all.push(e.detail.clone());
            }
        }
        all
    }

    /// Price of one more specialization, if there can be one.
    fn another(&self, name: &str, rating: u8, has: &[Specialization], what: Trait) -> Option<i32> {
        let full = self.edition == Edition::SR4 && !has.is_empty();
        let useless = self.has(EffectKind::NoSpecializations, name);
        (rating > 0 && !full && !useless)
            .then(|| specialization(what, &self.c.effects, self.c.base.rules(), true))
    }

    fn knowledge(&self, name: &str, category: &str, from: u8) -> Raise {
        let fact = self.facts.iter().find(|f| f.knowledge && f.name == name);
        Raise {
            name: name.to_string(),
            category: category.to_string(),
            attribute: super::knowledge::attribute(category).to_string(),
            from,
            most: self.most(name, from),
            karma: self.cost(Trait::Knowledge(category), from),
            blocked: self.at_most(from, self.most(name, from)),
            suggestions: self.suggestions(name, fact),
            ..Default::default()
        }
    }

    fn active(&self, fact: &SkillFacts, subject: &str, from: u8) -> Raise {
        let shut = self.has(EffectKind::SkillDisabled, &fact.name)
            || (!fact.group.is_empty() && self.has(EffectKind::SkillGroupDisabled, &fact.group));
        let blocked = if shut {
            say!("Can't be learned")
        } else if !unlocked(
            &self.c.base,
            &self.c.effects,
            &fact.name,
            &fact.category,
            &fact.group,
        ) {
            say!("Needs the talent for it")
        } else {
            self.at_most(from, self.most(&fact.name, from))
        };
        let own = self.c.base.skills.iter().find(|s| s.name == fact.name);
        let has = own.map_or(&[][..], |s| &s.specializations);
        Raise {
            name: fact.name.clone(),
            subject: subject.to_string(),
            category: fact.category.clone(),
            attribute: fact.attribute.clone(),
            exotic: fact.exotic,
            from,
            most: self.most(&fact.name, from),
            karma: self.active_cost(fact, from),
            specialization: match fact.exotic || !blocked.is_empty() && shut {
                true => None,
                false => self.another(&fact.name, from, has, Trait::Active(&fact.category)),
            },
            blocked,
            breaks: self.breaks(fact),
            suggestions: self.suggestions(&fact.name, Some(fact)),
            ..Default::default()
        }
    }

    /// Karma for the next level, less when it completes a level of the whole group.
    fn active_cost(&self, fact: &SkillFacts, from: u8) -> i32 {
        let alone = self.cost(Trait::Active(&fact.category), from);
        let rules = self.c.base.rules();
        if fact.group.is_empty() || !rules.on(Rule::EqualSkillsAsGroup) {
            return alone;
        }
        let all = self.facts.iter().filter(|f| !f.knowledge);
        let others: Vec<&SkillFacts> = all
            .filter(|f| f.group == fact.group && f.name != fact.name)
            .filter(|f| self.usable(f))
            .collect();
        let last = others.iter().all(|f| learned(&self.c.base, &f.name) > from);
        if others.is_empty() || !last {
            return alone;
        }
        let size = u8::try_from(others.len() + 1).unwrap_or(u8::MAX);
        (alone + less_as_group(i32::from(from) + 1, size, rules)).max(1)
    }

    fn usable(&self, f: &SkillFacts) -> bool {
        !self.has(EffectKind::SkillDisabled, &f.name)
            && unlocked(
                &self.c.base,
                &self.c.effects,
                &f.name,
                &f.category,
                &f.group,
            )
    }

    fn breaks(&self, fact: &SkillFacts) -> String {
        // Otherwise it is whole again once the skills are equal.
        if self.c.base.rules().on(Rule::Regroup) || self.edition == Edition::SR6 {
            return String::new();
        }
        let base = &self.c.base;
        let mut groups = base.skill_groups.iter();
        let whole = groups.find(|g| g.rating > 0 && g.skills.contains(&fact.name));
        let alone = |skill: &String| {
            let mut own = base.skills.iter();
            own.any(|s| s.name == *skill && s.rating > 0)
        };
        let whole = whole.filter(|g| !g.skills.iter().any(alone));
        whole.map(|g| g.name.clone()).unwrap_or_default()
    }

    fn skills(&self) -> Vec<Raise> {
        let base = &self.c.base;
        let mut out = vec![];
        for fact in self.facts.iter().filter(|f| !f.knowledge) {
            if fact.exotic {
                for own in base.skills.iter().filter(|s| s.name == fact.name) {
                    out.push(self.active(fact, own.subject(), own.rating));
                }
                out.push(self.active(fact, "", 0));
            } else {
                out.push(self.active(fact, "", learned(base, &fact.name)));
            }
        }
        // Ones the game data doesn't have.
        for own in &base.skills {
            if !self
                .facts
                .iter()
                .any(|f| !f.knowledge && f.name == own.name)
            {
                let fact = SkillFacts {
                    name: own.name.clone(),
                    attribute: own.linked_attribute.clone(),
                    category: own.category.clone(),
                    exotic: own.exotic,
                    ..Default::default()
                };
                out.push(self.active(&fact, own.subject(), own.rating));
            }
        }
        out
    }

    fn groups(&self) -> Vec<Raise> {
        let mut names: Vec<&str> = vec![];
        for f in self.facts.iter().filter(|f| !f.group.is_empty()) {
            if !names.contains(&f.group.as_str()) {
                names.push(&f.group);
            }
        }
        names.sort_unstable();
        names.into_iter().map(|name| self.group(name)).collect()
    }

    fn group(&self, name: &str) -> Raise {
        let base = &self.c.base;
        let all = self
            .facts
            .iter()
            .filter(|f| f.group == name && !f.knowledge);
        let members: Vec<&SkillFacts> = all.collect();
        // Skills that can't be used don't hold the rest back.
        let usable: Vec<&&SkillFacts> = members.iter().filter(|f| self.usable(f)).collect();
        let ratings: Vec<u8> = usable.iter().map(|f| learned(base, &f.name)).collect();
        let from = ratings.iter().copied().min().unwrap_or(0);
        let own = |f: &&&SkillFacts| base.skills.iter().find(|s| s.name == f.name);
        let apart = ratings.iter().any(|r| *r != from);
        let rules = base.rules();
        let special = rules.on(Rule::SpecializationBreaksGroup)
            && usable
                .iter()
                .filter_map(own)
                .any(|s| !s.specializations.is_empty());
        // A member learned or raised alone breaks the group for good.
        let whole = base.skill_groups.iter().find(|g| g.name == name);
        let whole = whole.map_or(0, |g| g.rating);
        let mut mine = base.skills.iter();
        let alone = !rules.on(Rule::Regroup)
            && mine.any(|s| s.rating > whole && members.iter().any(|f| f.name == s.name));
        let mut categories: Vec<String> = members.iter().map(|f| f.category.clone()).collect();
        categories.sort();
        categories.dedup();
        let barred = categories.iter().any(|c| self.has(EffectKind::NoGroups, c));
        let blocked = if usable.is_empty() {
            say!("Needs the talent for it")
        } else if self.has(EffectKind::SkillGroupDisabled, name) || barred {
            say!("Can't be learned as a group")
        } else if alone {
            say!("Broken: its skills are raised one by one")
        } else if apart {
            say!("Broken until its skills are equal again")
        } else if special {
            say!("Broken by a specialization")
        } else {
            self.at_most(from, self.usual_most())
        };
        Raise {
            name: name.to_string(),
            category: categories.join(", "),
            members: members.iter().map(|f| f.name.clone()).collect(),
            from,
            most: self.usual_most(),
            karma: self.cost(Trait::Group(&categories), from),
            blocked,
            ..Default::default()
        }
    }
}

// -- Checking what the player does --

/// Whether the rules allow an event, at the price it says. `c.learning` and
/// `c.resonance` must be filled in.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<(), Said> {
    if let LedgerEvent::HouseRulesChanged { house } = event {
        let problems = house.problems(c.base.edition);
        return match problems.is_empty() {
            true => Ok(()),
            false => Err(say!("{name}", name = list(problems, Joint::Semicolon))),
        };
    }
    if c.base.edition == Edition::SR6 {
        return super::sr6_learning::check(c, event);
    }
    let left = c.total_karma_earned - c.total_karma_spent;
    // What is free can also be had with a debt.
    let afford = |karma: i32| match karma > 0 && karma > left {
        true => Err(say!(
            "That costs {karma} karma, and {left} is left",
            karma,
            left
        )),
        false => Ok(()),
    };
    let raise = |found: Option<&Raise>, name: Arg, from: u8, to: u8, karma: i32| {
        let r = found.ok_or_else(|| say!("{name} can't be raised", name))?;
        if !r.blocked.is_empty() {
            return Err(say!("{name}: {problem}", name, problem = &r.blocked));
        }
        if (from, to) != (r.from, r.from + 1) || karma != r.karma {
            let (from, to, karma) = (r.from, r.from + 1, r.karma);
            return Err(say!(
                "{name} goes from {from} to {to} for {karma} karma",
                name,
                from,
                to,
                karma
            ));
        }
        afford(karma)
    };
    let l = &c.learning;
    let named = |all: &'_ [Raise], name: &str, subject: &str| {
        let found = all.iter().find(|r| r.name == name && r.subject == subject);
        found.cloned()
    };
    match event {
        // Burned for good (SR4A p. 75, SR5 p. 57).
        LedgerEvent::AttributeImproved {
            attribute,
            from,
            to,
            karma_cost,
        } if attribute == "edge" && to < from => {
            let now = c.base.attributes.edge;
            if *from != now || *to + 1 != now || *karma_cost != 0 {
                return Err(say!("Burning Edge takes one point of {now}", now));
            }
            Ok(())
        }
        LedgerEvent::AttributeImproved {
            attribute,
            from,
            to,
            karma_cost,
        } => {
            let found = named(&l.attributes, attribute, "");
            let of_animal = two_forms::ANIMAL.iter().position(|name| name == attribute);
            let shown = match of_animal {
                Some(i) => say!("Animal form: {name}", name = word(two_forms::NAMES[i])),
                None => say!("{name}", name = word(attribute)),
            };
            raise(found.as_ref(), shown.into_arg(), *from, *to, *karma_cost)
        }
        LedgerEvent::SkillImproved {
            skill_name,
            subject,
            from,
            to,
            karma_cost,
            ..
        } => {
            let found = named(&l.skills, skill_name, subject);
            raise(
                found.as_ref(),
                name("", skill_name),
                *from,
                *to,
                *karma_cost,
            )
        }
        LedgerEvent::SkillLearned { skill, karma_cost } => {
            let subject = skill.subject();
            if skill.exotic && subject.is_empty() {
                return Err(say!(
                    "{name}: say what it is for",
                    name = name("", &skill.name)
                ));
            }
            if skill.exotic && named(&l.skills, &skill.name, subject).is_some() {
                return Err(say!(
                    "{name} ({subject}) is known already",
                    name = name("", &skill.name),
                    subject = name("", subject)
                ));
            }
            let found = named(&l.skills, &skill.name, "");
            raise(
                found.as_ref(),
                name("", &skill.name),
                0,
                skill.rating,
                *karma_cost,
            )
        }
        LedgerEvent::SkillGroupImproved {
            group_name,
            from,
            to,
            karma_cost,
            ..
        } => {
            let found = named(&l.groups, group_name, "");
            raise(
                found.as_ref(),
                name("skills/skillgroups", group_name),
                *from,
                *to,
                *karma_cost,
            )
        }
        LedgerEvent::KnowledgeSkillImproved {
            skill_name,
            from,
            to,
            karma_cost,
        } => {
            let found = named(&l.knowledge, skill_name, "");
            raise(
                found.as_ref(),
                name("", skill_name),
                *from,
                *to,
                *karma_cost,
            )
        }
        LedgerEvent::KnowledgeSkillLearned { skill, karma_cost } => {
            let known = c.base.knowledge_skills.iter();
            let mut known = known.map(|k| k.name.to_lowercase());
            if skill.name.trim().is_empty() {
                return Err(say!("Name the skill"));
            }
            if known.any(|k| k == skill.name.to_lowercase()) {
                return Err(say!(
                    "{name} is known already",
                    name = name("", &skill.name)
                ));
            }
            if skill.native {
                return Err(say!("Native languages are only learned as a child"));
            }
            let mut found = l.new_knowledge.iter();
            let found = found.find(|r| r.category == skill.category);
            raise(found, name("", &skill.name), 0, skill.rating, *karma_cost)
        }
        LedgerEvent::SpecializationLearned {
            skill_name,
            knowledge,
            specialization,
            karma_cost,
        } => {
            let all = if *knowledge { &l.knowledge } else { &l.skills };
            let price = named(all, skill_name, "").and_then(|r| r.specialization);
            let price = price.ok_or_else(|| {
                say!(
                    "{name} can't have another specialization now",
                    name = name("", skill_name)
                )
            })?;
            if specialization.trim().is_empty() {
                return Err(say!("Name the specialization"));
            }
            let has = |all: &[Specialization]| all.iter().any(|s| s.name == *specialization);
            let twice = match knowledge {
                true => {
                    let mut all = c.base.knowledge_skills.iter();
                    all.any(|k| k.name == *skill_name && has(&k.specializations))
                }
                false => {
                    let mut all = c.base.skills.iter();
                    all.any(|s| s.name == *skill_name && has(&s.specializations))
                }
            };
            if twice {
                return Err(say!(
                    "{name} ({subject}) is known already",
                    name = name("", skill_name),
                    subject = name("", specialization)
                ));
            }
            if price != *karma_cost {
                return Err(say!(
                    "A specialization of {name} costs {price} karma",
                    name = name("", skill_name),
                    price
                ));
            }
            afford(price)
        }
        LedgerEvent::ExpertiseLearned { .. } => Err(say!("Only SR6 has expertises")),
        LedgerEvent::CyberzombieMade { .. } => match changed::zombie_problem(&c.base) {
            Some(problem) => Err(problem),
            None => Ok(()),
        },
        _ => match magic::check_event(c, event)?
            .or(magic_prices::check(c, event)?)
            .or(resonance::check(c, event)?)
            .or(martial_arts::check(c, event)?)
            .or(feeding::check(c, event)?)
            .or(habits::check(c, event)?)
            .or(quickening::check(c, event)?)
            .or(allies::check(c, event)?)
            .or(critter::check(c, event)?)
            .or(spell_limits::check(c, event)?)
            .or(people::check(c, event)?)
        {
            Some(price) => afford(price),
            None => Ok(()),
        },
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_magical_skills_at_creation_without_the_talent() {
        for edition in [Edition::SR4, Edition::SR5] {
            let mut c = base(edition);
            c.skills = vec![skill("Spellcasting", 1, &[])];
            c.skills[0].category = "Magical Active".to_string();
            let problems = |c: &CharacterBase| creation_problems(&c.as_draft()).len();
            assert_eq!(problems(&c), 1);
            c.magic_tradition = Some(MagicTradition::Magician);
            c.attributes.magic = Some(3);
            assert_eq!(problems(&c), 0);
        }
    }

    /// No book gives dragons and other critters a maximum of their own, so what they start with
    /// is where a skill ends, if that is more than others can have.
    #[test]
    fn a_critter_keeps_a_skill_above_the_usual_maximum() {
        let mut c = base(Edition::SR4);
        c.racial_limits = SR4Rules.racial_limits(&c.metatype);
        c.racial_limits.as_mut().unwrap().critter = Some(Critter::default());
        c.skills = vec![skill("Pistols", 8, &[]), skill("Longarms", 5, &[])];
        let computed = SR4Rules.apply_improvements(&c, &[]);
        let learning = of(&computed, &facts());
        let [best, other] = ["Pistols", "Longarms"].map(|n| find(&learning.skills, n));
        assert_eq!((best.from, best.most), (8, 8));
        assert!(!best.blocked.is_empty());
        assert_eq!((other.from, other.most), (5, 6));
        assert!(other.blocked.is_empty());
    }

    #[test]
    fn aptitude_lifts_only_its_skill_at_creation() {
        for edition in [Edition::SR4, Edition::SR5] {
            let rules: &dyn CharacterRules = match edition {
                Edition::SR4 => &SR4Rules,
                _ => &SR5Rules,
            };
            let mut c = base(edition);
            let mut apt = quality("Aptitude", json!({"selectskill": {"max": "1"}}));
            apt.choice = "Pistols".to_string();
            c.qualities = vec![apt];
            c.priority_selection = serde_json::from_value(json!({
                "metatype": "D", "attributes": "A", "magic_or_resonance": "E", "skills": "B",
                "resources": "C",
            }))
            .unwrap();
            let over = |c: &CharacterBase| {
                let errors = rules.validate_creation(&c.as_draft()).into_iter();
                let mut errors = errors.map(|e| e.message);
                errors.any(|m| m.contains("exceeds creation maximum of"))
            };
            c.skills = vec![skill("Pistols", 7, &[])];
            assert!(!over(&c), "{edition}");
            c.skills = vec![skill("Longarms", 7, &[])];
            assert!(over(&c), "{edition}");
            let computed = rules.apply_improvements(&c, &[]);
            let learning = at_creation(&computed, &facts(), true);
            assert_eq!(find(&learning.skills, "Pistols").most, 7);
            assert_eq!(find(&learning.skills, "Longarms").most, 6);
        }
    }

    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{critter::Critter, qualities::Quality, skills::SkillGroup};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::{Value, json};

    fn quality(name: &str, bonus: Value) -> Quality {
        Quality {
            name: name.to_string(),
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        }
    }

    fn facts() -> Vec<SkillFacts> {
        let f = |name: &str, category: &str, group: &str| SkillFacts {
            name: name.to_string(),
            attribute: "AGI".to_string(),
            category: category.to_string(),
            group: group.to_string(),
            ..Default::default()
        };
        vec![
            f("Pistols", "Combat Active", "Firearms"),
            f("Longarms", "Combat Active", "Firearms"),
            f("Hardware", "Technical Active", "Electronics"),
            f("Con", "Social Active", "Acting"),
            f("Spellcasting", "Magical Active", "Sorcery"),
            f("Assensing", "Magical Active", ""),
            SkillFacts {
                exotic: true,
                ..f("Exotic Melee Weapon", "Combat Active", "")
            },
        ]
    }

    fn computed(base: &CharacterBase) -> ComputedCharacter {
        let rules: &dyn CharacterRules = match base.edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        let mut c = rules.apply_improvements(base, &[]);
        c.learning = of(&c, &facts());
        c.total_karma_earned = 100;
        c
    }

    fn skill(name: &str, rating: u8, specializations: &[&str]) -> Skill {
        let named = |s: &&str| Specialization {
            name: s.to_string(),
            bonus: 2,
            ..Default::default()
        };
        Skill {
            name: name.to_string(),
            rating,
            specializations: specializations.iter().map(named).collect(),
            ..Default::default()
        }
    }

    fn find<'a>(all: &'a [Raise], name: &str) -> &'a Raise {
        all.iter().find(|r| r.name == name).unwrap()
    }

    fn price(edition: Edition, what: Trait, to: i32, effects: &[Effect]) -> i32 {
        cost(what, to - 1, to, effects, edition, true)
    }

    fn effects(edition: Edition, bonus: Value) -> Vec<Effect> {
        let mut c = base(edition);
        c.qualities = vec![quality("Test", bonus)];
        effects_of(&c.as_draft())
    }

    #[test]
    fn each_edition_has_its_prices() {
        use Edition::*;
        let (active, known) = (Trait::Active("Combat Active"), Trait::Knowledge("Street"));
        let group = Trait::Group(&[]);
        let of = |edition, what, levels: [i32; 3]| levels.map(|to| price(edition, what, to, &[]));
        assert_eq!(of(SR4, active, [1, 2, 7]), [4, 4, 28]);
        assert_eq!(of(SR5, active, [1, 2, 7]), [2, 4, 14]);
        assert_eq!(of(SR4, known, [1, 2, 6]), [2, 2, 6]);
        assert_eq!(of(SR5, known, [1, 2, 6]), [1, 2, 6]);
        assert_eq!(of(SR4, group, [1, 2, 6]), [10, 10, 30]);
        assert_eq!(of(SR5, group, [1, 2, 6]), [5, 10, 30]);
        for edition in [SR4, SR5] {
            assert_eq!(
                of(edition, Trait::Attribute("BOD"), [2, 4, 6]),
                [10, 20, 30]
            );
        }
    }

    #[test]
    fn a_table_decides_when_a_group_is_whole() {
        let mut c = base(Edition::SR5);
        c.skills = vec![
            skill("Pistols", 2, &[]),
            skill("Longarms", 2, &["Shotguns"]),
        ];
        let group = |c: &CharacterBase| find(&computed(c).learning.groups, "Firearms").clone();
        assert!(group(&c).blocked.contains("by a specialization"));
        let rules = |rules: &[(Rule, i32)]| {
            let mut build = crate::model::build::BuildSettings::standard(Edition::SR5);
            build.house.rules = rules.iter().copied().collect();
            Some(build)
        };
        c.build = rules(&[(Rule::SpecializationBreaksGroup, 0)]);
        assert_eq!((&*group(&c).blocked, group(&c).from), ("", 2));
        c.build = rules(&[(Rule::SpecializationBreaksGroup, 0), (Rule::Regroup, 0)]);
        assert!(group(&c).blocked.contains("one by one"));
    }

    #[test]
    fn the_last_skill_of_a_group_can_be_cheaper() {
        let mut c = base(Edition::SR5);
        c.skills = vec![skill("Pistols", 4, &[]), skill("Longarms", 3, &[])];
        let price = |c: &CharacterBase| find(&computed(c).learning.skills, "Longarms").karma;
        assert_eq!(price(&c), 2 * 4);
        let mut build = crate::model::build::BuildSettings::standard(Edition::SR5);
        build.house.rules = [(Rule::EqualSkillsAsGroup, 1)].into();
        c.build = Some(build);
        // Two skills and a group: 5 x 4 - 8.
        assert_eq!(price(&c), 12);
        c.skills[0].rating = 3;
        assert_eq!(price(&c), 8);
    }

    #[test]
    fn sr4_uneducated_pays_double_in_play() {
        let e = effects(Edition::SR4, json!({"uneducated": ""}));
        let pays = |what, to| price(Edition::SR4, what, to, &e);
        assert_eq!(pays(Trait::Active("Technical Active"), 1), 8);
        assert_eq!(pays(Trait::Active("Technical Active"), 3), 12);
        assert_eq!(pays(Trait::Active("Combat Active"), 3), 6);
        assert_eq!(pays(Trait::Knowledge("Academic"), 3), 6);
    }

    #[test]
    fn sr4_linguists_start_languages_free() {
        let e = effects(Edition::SR4, json!({"adeptlinguistics": ""}));
        let pays = |what, to| price(Edition::SR4, what, to, &e);
        assert_eq!(pays(Trait::Knowledge("Language"), 1), 0);
        assert_eq!(pays(Trait::Knowledge("Language"), 2), 2);
        assert_eq!(pays(Trait::Knowledge("Street"), 1), 2);
    }

    #[test]
    fn sr5_bonuses_change_prices_for_some_levels() {
        let jack = json!({"activeskillkarmacost": [
            {"val": "-1", "max": "5", "condition": "/character/created"},
            {"val": "2", "min": "6", "condition": "/character/created"},
        ]});
        let e = effects(Edition::SR5, jack);
        let active = Trait::Active("Combat Active");
        let pays = [1, 5, 6].map(|to| price(Edition::SR5, active, to, &e));
        assert_eq!(pays, [1, 9, 14]);
        assert_eq!(cost(active, 0, 6, &e, Edition::SR5, false), 42);
        // Never free in play.
        let gift = effects(
            Edition::SR5,
            json!({"knowledgeskillkarmacost": {"val": "-3"}}),
        );
        let known = Trait::Knowledge("Street");
        assert_eq!(price(Edition::SR5, known, 1, &gift), 1);
    }

    #[test]
    fn parts_of_a_point_are_rounded_up() {
        let half = json!({"skillcategorykarmacostmultiplier": {"name": "Academic", "val": "50",
            "condition": "/character/created = false"}});
        let e = effects(Edition::SR5, half);
        let known = Trait::Knowledge("Academic");
        assert_eq!(cost(known, 0, 2, &e, Edition::SR5, false), 2); // half of 3
        assert_eq!(cost(known, 1, 2, &e, Edition::SR5, true), 2);
    }

    #[test]
    fn ratings_stop_at_the_highest() {
        let mut c = base(Edition::SR4);
        c.skills = vec![skill("Pistols", 6, &[]), skill("Con", 5, &["Fast Talk"])];
        let l = computed(&c).learning;
        let blocked = &find(&l.skills, "Pistols").blocked;
        assert_eq!(*blocked, "6 is the highest");
        assert_eq!(blocked.template(), "{most} is the highest");
        assert_eq!(find(&l.skills, "Con").blocked, "");
        // SR4 has one specialization for each skill.
        assert_eq!(find(&l.skills, "Con").specialization, None);
        assert_eq!(find(&l.skills, "Pistols").specialization, Some(2));

        let mut apt = quality("Aptitude", json!({"selectskill": {"max": "1"}}));
        apt.choice = "Pistols".to_string();
        c.qualities = vec![apt];
        let l = computed(&c).learning;
        assert_eq!(find(&l.skills, "Pistols").blocked, "");
        assert_eq!(find(&l.skills, "Pistols").karma, 28);

        c.edition = Edition::SR5;
        let l = computed(&c).learning;
        assert_eq!(find(&l.skills, "Con").specialization, Some(7));
    }

    #[test]
    fn attributes_stop_at_the_metatypes_maximum() {
        let mut c = base(Edition::SR5);
        c.racial_limits = SR5Rules.racial_limits(&c.metatype);
        c.attributes.body = 6;
        let l = computed(&c).learning;
        assert!(find(&l.attributes, "body").blocked.contains('6'));
        assert_eq!(find(&l.attributes, "agility").karma, 20);
        c.qualities = vec![quality(
            "Exceptional",
            json!({"specificattribute": {"name": "BOD", "max": "1"}}),
        )];
        let l = computed(&c).learning;
        assert_eq!(find(&l.attributes, "body").karma, 35);
        assert_eq!(find(&l.attributes, "body").blocked, "");
    }

    #[test]
    fn sr4_p75_sr5_p57_edge_can_be_burned_a_point_at_a_time() {
        for edition in [Edition::SR4, Edition::SR5] {
            let mut c = base(edition);
            c.attributes.edge = 2;
            let burn = |from: u8, to, karma_cost| LedgerEvent::AttributeImproved {
                attribute: "edge".to_string(),
                from,
                to,
                karma_cost,
            };
            let now = computed(&c);
            assert_eq!(check(&now, &burn(2, 1, 0)), Ok(()));
            for wrong in [burn(2, 0, 0), burn(3, 2, 0), burn(2, 1, -5)] {
                assert!(check(&now, &wrong).is_err());
            }
            c.attributes.edge = 1;
            assert_eq!(check(&computed(&c), &burn(1, 0, 0)), Ok(()));
            // Other attributes don't burn.
            let body = LedgerEvent::AttributeImproved {
                attribute: "body".to_string(),
                from: 3,
                to: 2,
                karma_cost: 0,
            };
            assert!(check(&computed(&c), &body).is_err());
        }
    }

    #[test]
    fn magic_stops_at_six_and_the_grade_of_initiation() {
        for edition in [Edition::SR4, Edition::SR5] {
            let mut c = base(edition);
            let raise = |karma_cost| LedgerEvent::AttributeImproved {
                attribute: "magic".to_string(),
                from: 6,
                to: 7,
                karma_cost,
            };
            assert!(check(&computed(&c), &raise(35)).is_err(), "mundane");
            c.magic_tradition = Some(MagicTradition::Magician);
            c.attributes.magic = Some(6);
            assert!(check(&computed(&c), &raise(35)).unwrap_err().contains('6'));
            c.purchases.initiations = vec![Default::default()];
            let now = computed(&c);
            assert_eq!(check(&now, &raise(35)), Ok(()));
            assert!(check(&now, &raise(5)).is_err());
        }
    }

    #[test]
    fn resonance_stops_at_six_and_the_grade_of_submersion() {
        for edition in [Edition::SR4, Edition::SR5] {
            let mut c = base(edition);
            let raise = |karma_cost| LedgerEvent::AttributeImproved {
                attribute: "resonance".to_string(),
                from: 6,
                to: 7,
                karma_cost,
            };
            assert!(check(&computed(&c), &raise(35)).is_err(), "mundane");
            c.magic_tradition = Some(MagicTradition::Technomancer);
            c.attributes.resonance = Some(6);
            assert!(check(&computed(&c), &raise(35)).unwrap_err().contains('6'));
            c.purchases.submersions = vec![Default::default()];
            let now = computed(&c);
            assert_eq!(check(&now, &raise(35)), Ok(()));
            assert!(check(&now, &raise(5)).is_err());
        }
    }

    #[test]
    fn a_grade_needs_as_much_magic_or_resonance() {
        for edition in [Edition::SR4, Edition::SR5] {
            for (event, talent) in [
                ("Initiated", MagicTradition::Magician),
                ("Submerged", MagicTradition::Technomancer),
            ] {
                let grade = |n: u8, karma: i32| -> LedgerEvent {
                    let event = json!({event: {"new_grade": n, "karma_cost": karma}});
                    serde_json::from_value(event).unwrap()
                };
                let mut c = base(edition);
                assert!(check(&computed(&c), &grade(1, 13)).is_err(), "mundane");
                c.magic_tradition = Some(talent);
                match talent {
                    MagicTradition::Technomancer => c.attributes.resonance = Some(1),
                    _ => c.attributes.magic = Some(1),
                }
                let check = |c: &CharacterBase, event: &LedgerEvent| {
                    let mut now = computed(c);
                    now.resonance = resonance::of(&now);
                    check(&now, event)
                };
                assert_eq!(check(&c, &grade(1, 13)), Ok(()));
                assert!(check(&c, &grade(1, 5)).unwrap_err().contains("13 karma"));
                assert!(check(&c, &grade(2, 16)).unwrap_err().contains("grade 1"));
                // A lesson beyond the one that is free is paid for on its own.
                assert!(check(&c, &grade(1, 28)).is_err());
                c.purchases.initiations = vec![Default::default()];
                c.purchases.submersions = vec![Default::default()];
                assert!(check(&c, &grade(2, 16)).unwrap_err().contains("at least 2"));
            }
        }
    }

    #[test]
    fn groups_break_by_each_editions_rules() {
        let mut c = base(Edition::SR5);
        c.skill_groups = vec![SkillGroup {
            name: "Firearms".to_string(),
            skills: vec!["Pistols".to_string(), "Longarms".to_string()],
            rating: 2,
            ..Default::default()
        }];
        let group = |c: &CharacterBase| find(&computed(c).learning.groups, "Firearms").clone();
        assert_eq!((group(&c).from, group(&c).karma), (2, 15));
        c.skills = vec![skill("Pistols", 3, &[])];
        assert!(group(&c).blocked.contains("equal"));
        c.skills = vec![skill("Pistols", 3, &[]), skill("Longarms", 3, &[])];
        assert_eq!((&*group(&c).blocked, group(&c).karma), ("", 20));
        c.skills[0] = skill("Pistols", 3, &["Tasers"]);
        assert!(group(&c).blocked.contains("specialization"));
        // SR4 groups never come back.
        let breaks =
            |c: &CharacterBase| find(&computed(c).learning.skills, "Pistols").breaks.clone();
        c.skills.clear();
        assert_eq!(breaks(&c), "");
        c.edition = Edition::SR4;
        assert_eq!(breaks(&c), "Firearms");
        c.skills = vec![skill("Longarms", 3, &[])];
        assert_eq!(breaks(&c), "");
        c.skill_groups.clear();
        c.skills = vec![skill("Pistols", 3, &[]), skill("Longarms", 3, &[])];
        assert!(group(&c).blocked.contains("one by one"));
    }

    #[test]
    fn some_categories_cannot_be_learned_as_a_group() {
        let mut c = base(Edition::SR5);
        let bonus = json!({"skillgroupcategorydisable": "Social Active"});
        c.qualities = vec![quality("Uncouth", bonus)];
        let l = computed(&c).learning;
        assert_ne!(find(&l.groups, "Acting").blocked, "");
        assert_eq!(find(&l.skills, "Con").blocked, "");
    }

    #[test]
    fn magical_skills_need_the_talent() {
        let blocked = |c: &CharacterBase| {
            let l = computed(c).learning;
            ["Spellcasting", "Assensing"].map(|s| !find(&l.skills, s).blocked.is_empty())
        };
        let mut c = base(Edition::SR5);
        assert_eq!(blocked(&c), [true, true]);
        c.magic_tradition = Some(MagicTradition::Adept);
        assert_eq!(blocked(&c), [true, false]);
        c.magic_tradition = Some(MagicTradition::Magician);
        assert_eq!(blocked(&c), [false, false]);
        // A quality that names the talent decides.
        let mut aspected = quality("Aspected", json!({"unlockskills": "Sorcery,Conjuring"}));
        aspected.choice = "Conjuring".to_string();
        c.qualities = vec![aspected];
        assert_eq!(blocked(&c), [true, false]);
    }

    #[test]
    fn what_the_player_does_is_checked() {
        let mut c = base(Edition::SR5);
        c.skills = vec![skill("Pistols", 3, &["Tasers"])];
        let mut c = computed(&c);
        let raise = |to, karma_cost| LedgerEvent::SkillImproved {
            skill_name: "Pistols".to_string(),
            from: 3,
            to,
            karma_cost,
            linked_attribute: None,
            subject: String::new(),
        };
        assert_eq!(check(&c, &raise(4, 8)), Ok(()));
        assert!(check(&c, &raise(4, 1)).is_err());
        assert!(check(&c, &raise(5, 18)).is_err());
        let special = |name: &str, karma_cost| LedgerEvent::SpecializationLearned {
            skill_name: "Pistols".to_string(),
            knowledge: false,
            specialization: name.to_string(),
            karma_cost,
        };
        assert_eq!(check(&c, &special("Revolvers", 7)), Ok(()));
        assert!(check(&c, &special("Tasers", 7)).is_err());
        assert!(check(&c, &special("", 7)).is_err());
        let exotic = |subject: &str| {
            let mut skill = skill("Exotic Melee Weapon", 1, &[subject]);
            skill.exotic = true;
            let skill = Box::new(skill);
            let karma_cost = 2;
            LedgerEvent::SkillLearned { skill, karma_cost }
        };
        assert_eq!(check(&c, &exotic("Whip")), Ok(()));
        assert!(check(&c, &exotic("")).is_err());
        c.total_karma_earned = 7;
        assert!(check(&c, &raise(4, 8)).unwrap_err().contains("7 is left"));
    }

    #[test]
    fn one_native_language_or_two_for_the_bilingual() {
        let native = |name: &str| crate::model::skills::KnowledgeSkill {
            name: name.to_string(),
            native: true,
            ..Default::default()
        };
        let mut c = base(Edition::SR5);
        c.knowledge_skills = vec![native("English"), native("Sioux")];
        assert_eq!(creation_problems(&c.as_draft()).len(), 1);
        c.qualities = vec![quality("Bilingual", json!({"nativelanguagelimit": "1"}))];
        assert!(creation_problems(&c.as_draft()).is_empty());
    }
}
