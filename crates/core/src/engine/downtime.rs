//! How long it takes to get better at something, and what fits between two runs: SR4A p. 270,
//! SR5 core p. 103-107, SR6 core p. 68. All of it is advice: nothing here stops anyone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::learning::{Learning, Raise};
use crate::ledger::{accounts, events::LedgerEvent};
use crate::model::said::Said;
use crate::model::{character::ComputedCharacter, edition::Edition};
use crate::{say, say_n};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, PartialEq)]
enum Time {
    /// So many of them.
    Takes(f64, Unit),
    /// It depends on a test.
    Test(Said),
    /// It needs none.
    AtOnce,
    /// The book doesn't say.
    Unknown,
}

/// What is trained.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Physical,
    Mental,
    /// Magic and the like.
    Special,
    Edge,
    Skill,
    Group,
    Specialization,
    Expertise,
    Spell,
    Form,
    Quality,
    Initiation,
    Submersion,
    Transhumanism,
}

impl Kind {
    fn attribute(name: &str) -> Kind {
        match name.trim_start_matches("animal_") {
            "body" | "agility" | "reaction" | "strength" => Kind::Physical,
            "willpower" | "logic" | "intuition" | "charisma" => Kind::Mental,
            "edge" => Kind::Edge,
            _ => Kind::Special,
        }
    }

    fn is_attribute(self) -> bool {
        matches!(self, Kind::Physical | Kind::Mental | Kind::Special)
    }

    /// SR5: nothing else can be learned at the same time (p. 105).
    fn alone(self) -> bool {
        matches!(self, Kind::Group | Kind::Specialization)
    }
}

/// One step of getting better.
struct Step {
    kind: Kind,
    /// Which one: steps of the same follow each other.
    of: String,
    /// The new rating or grade.
    to: u8,
}

/// What an event trained. None: nothing, or it was a gift.
fn step(event: &LedgerEvent) -> Option<Step> {
    use LedgerEvent as E;
    let (kind, of, to, karma) = match event {
        E::AttributeImproved {
            attribute,
            to,
            karma_cost,
            ..
        } => (
            Kind::attribute(attribute),
            attribute.clone(),
            *to,
            karma_cost,
        ),
        E::SkillImproved {
            skill_name,
            subject,
            to,
            karma_cost,
            ..
        } => (
            Kind::Skill,
            format!("{skill_name}:{subject}"),
            *to,
            karma_cost,
        ),
        E::SkillLearned { skill, karma_cost } => (
            Kind::Skill,
            format!("{}:", skill.name),
            skill.rating,
            karma_cost,
        ),
        E::KnowledgeSkillLearned { skill, karma_cost } => (
            Kind::Skill,
            format!("?{}", skill.name),
            skill.rating,
            karma_cost,
        ),
        E::KnowledgeSkillImproved {
            skill_name,
            to,
            karma_cost,
            ..
        } => (Kind::Skill, format!("?{skill_name}"), *to, karma_cost),
        E::SkillGroupImproved {
            group_name,
            to,
            karma_cost,
            ..
        } => (Kind::Group, group_name.clone(), *to, karma_cost),
        E::SpecializationLearned {
            skill_name,
            specialization,
            karma_cost,
            ..
        } => (
            Kind::Specialization,
            format!("{skill_name}:{specialization}"),
            1,
            karma_cost,
        ),
        E::ExpertiseLearned {
            skill_name,
            specialization,
            karma_cost,
        } => (
            Kind::Expertise,
            format!("{skill_name}:{specialization}"),
            1,
            karma_cost,
        ),
        E::SpellLearned { spell, karma_cost } => (Kind::Spell, spell.name.clone(), 1, karma_cost),
        E::FormChanged { form, karma_cost } => (
            Kind::Form,
            form.name.clone(),
            form.rating.max(1),
            karma_cost,
        ),
        E::QualityAdded {
            quality_name,
            karma_cost,
            ..
        }
        | E::QualityRemoved {
            quality_name,
            karma_cost,
            ..
        } => (Kind::Quality, quality_name.clone(), 1, karma_cost),
        E::Initiated {
            new_grade,
            karma_cost,
            ..
        } => (Kind::Initiation, String::new(), *new_grade, karma_cost),
        E::Submerged {
            new_grade,
            karma_cost,
            ..
        } => (Kind::Submersion, String::new(), *new_grade, karma_cost),
        E::Transhumanized {
            new_grade,
            karma_cost,
        } => (Kind::Transhumanism, String::new(), *new_grade, karma_cost),
        _ => return None,
    };
    (*karma > 0).then_some(Step { kind, of, to })
}

/// SR5: half as long again for those with someone to care for (p. 80 and 103).
fn slower(c: &ComputedCharacter) -> f64 {
    let mut all = c.base.qualities.iter();
    match c.base.edition == Edition::SR5 && all.any(|q| q.name.starts_with("Dependent (")) {
        true => 1.5,
        false => 1.0,
    }
}

fn time(c: &ComputedCharacter, kind: Kind, to: u8) -> Time {
    let new = f64::from(to);
    let a = &c.computed_attributes;
    let slow = slower(c);
    let takes = |n: f64, unit: Unit| Time::Takes(n * slow, unit);
    match (c.base.edition, kind) {
        (Edition::SR4, Kind::Skill | Kind::Group) => {
            let dice = i32::from(a.intuition) + i32::from(to) - 1;
            let hits = i32::from(to) * 2;
            Time::Test(match kind {
                Kind::Group => say!(
                    "Extended Test: Intuition + skill ({dice}), {hits} hits, 1 month a roll",
                    dice,
                    hits
                ),
                _ => say!(
                    "Extended Test: Intuition + skill ({dice}), {hits} hits, 1 week a roll",
                    dice,
                    hits
                ),
            })
        }
        (Edition::SR4, Kind::Spell) => Time::Test(say!(
            "Extended Test: Spellcasting + Intuition, 5 hits, 1 day a roll"
        )),
        (Edition::SR4, Kind::Form) if to <= 1 => Time::Test(say!(
            "Extended Test: Intuition + Resonance, 5 hits, 1 day a roll"
        )),
        (Edition::SR4, Kind::Form) => Time::Test(say!(
            "Extended Test: Intuition + Resonance, {hits} hits, 1 week a roll",
            hits = i32::from(to) * 2
        )),
        (Edition::SR4, _) => Time::Unknown,

        (Edition::SR5, Kind::Edge) => Time::AtOnce,
        (Edition::SR5, kind) if kind.is_attribute() => takes(new, Unit::Week),
        (Edition::SR5, Kind::Skill) => match to {
            0..=4 => takes(new, Unit::Day),
            5..=8 => takes(new, Unit::Week),
            _ => takes(new * 2.0, Unit::Week),
        },
        (Edition::SR5, Kind::Group) => takes(new * 2.0, Unit::Week),
        (Edition::SR5, Kind::Specialization) => takes(1.0, Unit::Month),
        (Edition::SR5, Kind::Spell) => Time::Test(say!(
            "12 days, divided by the hits with Spellcasting, Ritual Spellcasting or Alchemy + Intuition"
        )),
        (Edition::SR5, Kind::Form) => Time::Test(say!(
            "12 days, divided by the hits with Software + Intuition"
        )),
        (Edition::SR5, Kind::Initiation) => Time::Test(say!(
            "Extended Test: Arcana + Intuition, {hits} hits, 1 month a roll",
            hits = i32::from(to)
        )),
        (Edition::SR5, _) => Time::Unknown,

        (Edition::SR6, Kind::Skill) => takes(new, Unit::Month),
        (Edition::SR6, Kind::Specialization) => takes(1.0, Unit::Month),
        (Edition::SR6, Kind::Expertise) => takes(2.0, Unit::Month),
        (Edition::SR6, Kind::Quality | Kind::Form | Kind::Transhumanism) => takes(1.0, Unit::Week),
        (Edition::SR6, Kind::Spell) => Time::Test(say!(
            "about 1 week: 12 days, divided by the hits with Sorcery or Enchanting + Intuition"
        )),
        (Edition::SR6, Kind::Initiation) => takes(new + 1.0, Unit::Month),
        (Edition::SR6, Kind::Submersion) => takes(new + 1.0, Unit::Week),
        // Its skills are in no groups.
        (Edition::SR6, Kind::Group) => Time::Unknown,
        (Edition::SR6, _) => takes(new * 2.0, Unit::Month),
    }
}

/// SR6: knowledge and languages have no ratings to train.
fn knowledge(c: &ComputedCharacter, to: u8) -> Time {
    match c.base.edition {
        Edition::SR6 => time(c, Kind::Specialization, 1),
        _ => time(c, Kind::Skill, to),
    }
}

fn of_step(c: &ComputedCharacter, step: &Step) -> Time {
    match step.kind == Kind::Skill && step.of.starts_with('?') {
        true => knowledge(c, step.to),
        false => time(c, step.kind, step.to),
    }
}

fn count(n: f64, unit: Unit) -> Said {
    if n.fract() != 0.0 {
        return match unit {
            Unit::Day => say!("{n} days", n),
            Unit::Week => say!("{n} weeks", n),
            Unit::Month => say!("{n} months", n),
        };
    }
    let n = n as i32;
    match unit {
        Unit::Day => say_n!(n, "{n} day", "{n} days"),
        Unit::Week => say_n!(n, "{n} week", "{n} weeks"),
        Unit::Month => say_n!(n, "{n} month", "{n} months"),
    }
}

impl Time {
    fn said(&self) -> Said {
        match self {
            Time::Takes(n, unit) => count(*n, *unit),
            Time::Test(said) => said.clone(),
            Time::AtOnce => say!("no time"),
            Time::Unknown => say!("the book gives no time"),
        }
    }

    /// In days, with 30 to the month.
    fn days(&self) -> f64 {
        match self {
            Time::Takes(n, Unit::Day) => *n,
            Time::Takes(n, Unit::Week) => n * 7.0,
            Time::Takes(n, Unit::Month) => n * 30.0,
            _ => 0.0,
        }
    }
}

/// How long the things take that have no rating to raise.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Times {
    pub spell: Said,
    pub form: Said,
    /// The next grade of initiation or submersion.
    pub initiation: Said,
    pub submersion: Said,
    pub quality: Said,
    /// A new knowledge skill.
    pub knowledge: Said,
}

/// Says with everything that can be learned how long it takes.
pub fn write(c: &ComputedCharacter, learning: &mut Learning) {
    let special = time(c, Kind::Specialization, 1).said();
    let expert = time(c, Kind::Expertise, 1).said();
    let set = |raise: &mut Raise, time: Time| {
        if raise.blocked.is_empty() {
            raise.takes = time.said();
        }
        if raise.specialization.is_some() {
            raise.special_takes = special.clone();
        }
        if raise.expertise.is_some() {
            raise.expert_takes = expert.clone();
        }
    };
    for raise in &mut learning.attributes {
        let kind = Kind::attribute(&raise.name);
        set(raise, time(c, kind, raise.from.saturating_add(1)));
    }
    for raise in &mut learning.skills {
        set(raise, time(c, Kind::Skill, raise.from.saturating_add(1)));
    }
    for raise in &mut learning.groups {
        set(raise, time(c, Kind::Group, raise.from.saturating_add(1)));
    }
    for raise in &mut learning.knowledge {
        set(raise, knowledge(c, raise.from.saturating_add(1)));
    }
    let next = |kind: Kind, grade: u8| time(c, kind, grade.saturating_add(1)).said();
    learning.times = Times {
        spell: next(Kind::Spell, 0),
        form: next(Kind::Form, 0),
        initiation: next(Kind::Initiation, c.initiation_grade),
        submersion: next(Kind::Submersion, c.submersion_grade),
        quality: next(Kind::Quality, 0),
        knowledge: knowledge(c, 1).said(),
    };
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Trained {
    pub what: Said,
    pub takes: Said,
}

/// What was learned since the last run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Downtime {
    /// The run it follows.
    pub run: String,
    pub trained: Vec<Trained>,
    /// SR5: how long all of it takes at least. Empty: nothing that has a time.
    pub least: Said,
    /// Where it is more than the book lets anyone learn at once.
    pub notes: Vec<Said>,
}

/// None: no run was written down, so nobody knows when the last one was.
pub fn of(c: &ComputedCharacter, events: &[LedgerEvent]) -> Option<Downtime> {
    let all = accounts::effective(events);
    let last = |e: &LedgerEvent| matches!(e, LedgerEvent::RunCompleted { .. });
    let at = all.iter().rposition(|(_, e)| last(e))?;
    let LedgerEvent::RunCompleted { name, .. } = all[at].1 else {
        return None;
    };
    let since = all[at + 1..].iter();
    let steps: Vec<_> = since.filter_map(|(_, e)| Some((step(e)?, *e))).collect();
    let trained = steps.iter().map(|(step, event)| Trained {
        what: accounts::reason(event),
        takes: of_step(c, step).said(),
    });
    let steps_only: Vec<&Step> = steps.iter().map(|(s, _)| s).collect();
    Some(Downtime {
        run: name.clone(),
        trained: trained.collect(),
        least: match c.base.edition {
            Edition::SR5 => least(c, &steps_only),
            _ => Said::default(),
        },
        notes: notes(c, &steps),
    })
}

/// Steps of one follow each other, different ones go side by side, and some let nothing else
/// be learned meanwhile.
fn least(c: &ComputedCharacter, steps: &[&Step]) -> Said {
    let mut each: BTreeMap<(Kind, &str), f64> = BTreeMap::new();
    for step in steps {
        *each.entry((step.kind, &step.of)).or_default() += of_step(c, step).days();
    }
    let alone: f64 = each
        .iter()
        .filter(|((k, _), _)| k.alone())
        .map(|(_, d)| d)
        .sum();
    let together = each.iter().filter(|((k, _), _)| !k.alone());
    let days = alone + together.map(|(_, d)| *d).fold(0.0, f64::max);
    match days {
        d if d <= 0.0 => Said::default(),
        d if d < 7.0 => count(d, Unit::Day),
        d => count((d / 7.0 * 10.0).ceil() / 10.0, Unit::Week),
    }
}

fn notes(c: &ComputedCharacter, steps: &[(Step, &LedgerEvent)]) -> Vec<Said> {
    // How often each was raised, with the last time it was.
    let mut each: BTreeMap<(Kind, &str), (i32, &LedgerEvent)> = BTreeMap::new();
    for (step, event) in steps {
        let entry = each.entry((step.kind, &step.of)).or_insert((0, event));
        *entry = (entry.0 + 1, event);
    }
    let number = |is: &dyn Fn(Kind) -> bool| each.keys().filter(|(k, _)| is(*k)).count() as i32;
    let mut out = vec![];
    let mut too_often = |most: &dyn Fn(Kind) -> Option<i32>| {
        for ((kind, _), (times, event)) in &each {
            if let Some(most) = most(*kind).filter(|most| times > most) {
                out.push(say!(
                    "{what}: at most {most} at a time between two runs",
                    what = accounts::reason(event),
                    most
                ));
            }
        }
    };
    match c.base.edition {
        Edition::SR4 => {
            too_often(&|kind| match kind {
                Kind::Quality | Kind::Initiation | Kind::Submersion | Kind::Transhumanism => None,
                _ => Some(1),
            });
            let new = steps.iter().filter(|(_, e)| is_new(e)).count();
            if new > 1 || (new == 1 && steps.len() > 1) {
                out.push(say!(
                    "One new skill, specialization, spell or complex form is all that fits between two runs, and nothing else beside it"
                ));
            }
        }
        Edition::SR5 => {
            too_often(&|kind| match kind {
                Kind::Skill => Some(3),
                Kind::Group => Some(1),
                kind if kind.is_attribute() => Some(2),
                _ => None,
            });
            let skills = number(&|k| k == Kind::Skill);
            let attributes = number(&Kind::is_attribute);
            let twice = [Kind::Physical, Kind::Mental, Kind::Special];
            let twice = twice.into_iter().any(|kind| number(&|k| k == kind) > 1);
            let logic = i32::from(c.computed_attributes.logic);
            let most = (logic + 1) / 2;
            if twice || attributes > 2 || (attributes > 0 && skills > 0 && attributes + skills > 2)
            {
                out.push(say!(
                    "Between two runs there is time for one Physical and one Mental attribute, or for one attribute and one skill"
                ));
            } else if attributes == 0 && skills > most {
                out.push(say!(
                    "Between two runs there is time for {most} skills: half of Logic",
                    most
                ));
            }
        }
        Edition::SR6 => {}
    }
    out
}

/// SR4: something new, and not a better rating of what is there.
fn is_new(event: &LedgerEvent) -> bool {
    match event {
        LedgerEvent::SkillLearned { .. }
        | LedgerEvent::KnowledgeSkillLearned { .. }
        | LedgerEvent::SpecializationLearned { .. }
        | LedgerEvent::SpellLearned { .. } => true,
        LedgerEvent::SkillGroupImproved { from, .. } => *from == 0,
        LedgerEvent::FormChanged { form, .. } => form.rating <= 1,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::projection::project;
    use crate::model::character::CharacterBase;
    use crate::model::qualities::Quality;
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};

    fn sheet(c: &CharacterBase, events: &[LedgerEvent]) -> ComputedCharacter {
        let rules: &dyn CharacterRules = match c.edition {
            Edition::SR4 => &SR4Rules,
            Edition::SR5 => &SR5Rules,
            Edition::SR6 => &SR6Rules,
        };
        project(c, events, rules)
    }

    fn after(c: &CharacterBase, events: &[LedgerEvent]) -> Downtime {
        let found = sheet(c, events);
        found.people.downtime.expect("a run was written down")
    }

    fn run() -> LedgerEvent {
        LedgerEvent::RunCompleted {
            run_id: "r".to_string(),
            name: "The vault".to_string(),
            date: String::new(),
            notes: String::new(),
        }
    }

    fn attribute(name: &str, to: u8) -> LedgerEvent {
        LedgerEvent::AttributeImproved {
            attribute: name.to_string(),
            from: to - 1,
            to,
            karma_cost: 5,
        }
    }

    fn skill(name: &str, to: u8) -> LedgerEvent {
        LedgerEvent::SkillImproved {
            skill_name: name.to_string(),
            from: to - 1,
            to,
            karma_cost: 2,
            linked_attribute: Some("AGI".to_string()),
            subject: String::new(),
        }
    }

    fn group(to: u8) -> LedgerEvent {
        LedgerEvent::SkillGroupImproved {
            group_name: "Juggling".to_string(),
            members: vec![],
            from: to - 1,
            to,
            karma_cost: 5,
        }
    }

    fn special(name: &str) -> LedgerEvent {
        LedgerEvent::SpecializationLearned {
            skill_name: name.to_string(),
            knowledge: false,
            specialization: "Balls".to_string(),
            karma_cost: 7,
        }
    }

    fn takes(c: &CharacterBase, event: LedgerEvent) -> String {
        after(c, &[run(), event]).trained[0].takes.to_string()
    }

    #[test]
    fn sr5_p107_times_by_new_rating() {
        let c = base(Edition::SR5);
        assert_eq!(takes(&c, attribute("strength", 4)), "4 weeks");
        assert_eq!(takes(&c, attribute("edge", 4)), "no time");
        assert_eq!(takes(&c, skill("Juggling", 1)), "1 day");
        assert_eq!(takes(&c, skill("Juggling", 4)), "4 days");
        assert_eq!(takes(&c, skill("Juggling", 5)), "5 weeks");
        assert_eq!(takes(&c, skill("Juggling", 9)), "18 weeks");
        assert_eq!(takes(&c, group(3)), "6 weeks");
        assert_eq!(takes(&c, special("Juggling")), "1 month");
    }

    #[test]
    fn sr5_p80_and_p103_dependents_make_it_half_as_long_again() {
        let mut c = base(Edition::SR5);
        c.qualities = vec![Quality {
            id: "q".to_string(),
            name: "Dependent (Nuisance)".to_string(),
            ..Default::default()
        }];
        assert_eq!(takes(&c, attribute("strength", 5)), "7.5 weeks");
        assert_eq!(takes(&c, skill("Juggling", 2)), "3 days");
    }

    #[test]
    fn sr5_p105_different_things_side_by_side_and_some_alone() {
        let c = base(Edition::SR5);
        let least = |events: &[LedgerEvent]| {
            let all = [&[run()], events].concat();
            after(&c, &all).least.to_string()
        };
        // Two skills at once take as long as the longer one.
        assert_eq!(
            least(&[skill("Juggling", 3), skill("Riddles", 3)]),
            "3 days"
        );
        // Steps of one follow each other.
        assert_eq!(
            least(&[skill("Juggling", 2), skill("Juggling", 3)]),
            "5 days"
        );
        // Groups and specializations let nothing else be learned.
        assert_eq!(least(&[group(1), attribute("strength", 3)]), "5 weeks");
        assert_eq!(least(&[]), "");
    }

    #[test]
    fn sr5_p105_what_is_too_much_for_one_downtime() {
        let c = base(Edition::SR5);
        let notes = |events: &[LedgerEvent]| {
            let all = [&[run()], events].concat();
            after(&c, &all).notes.len()
        };
        assert_eq!(notes(&[attribute("strength", 3), attribute("logic", 3)]), 0);
        assert_eq!(notes(&[attribute("strength", 3), skill("Juggling", 3)]), 0);
        assert_eq!(notes(&[attribute("strength", 3), attribute("body", 3)]), 1);
        let three = [
            attribute("strength", 3),
            skill("Juggling", 3),
            skill("Riddles", 3),
        ];
        assert_eq!(notes(&three), 1);
        // Edge can be raised at any time.
        let edge = [
            attribute("edge", 3),
            attribute("edge", 4),
            attribute("edge", 5),
        ];
        assert_eq!(notes(&edge), 0);
        let steps = |to: u8| (1..=to).map(|n| skill("Juggling", n)).collect::<Vec<_>>();
        assert_eq!((notes(&steps(3)), notes(&steps(4))), (0, 1));
        let steps = [2, 3, 4].map(|n| attribute("strength", n));
        assert_eq!((notes(&steps[..2]), notes(&steps)), (0, 1));
        assert_eq!((notes(&[group(1)]), notes(&[group(1), group(2)])), (0, 1));
        // Only skills: half of Logic, rounded up.
        let mut c = base(Edition::SR5);
        c.attributes.logic = 3;
        let all = ["Juggling", "Riddles", "Whistling"].map(|n| skill(n, 1));
        let after = |n: usize| after(&c, &[&[run()], &all[..n]].concat()).notes.len();
        assert_eq!((after(2), after(3)), (0, 1));
    }

    #[test]
    fn it_counts_from_the_last_run_and_only_what_still_stands() {
        let c = base(Edition::SR5);
        let none = sheet(&c, &[skill("Juggling", 1)]);
        assert_eq!(none.people.downtime, None);
        let two = after(
            &c,
            &[run(), skill("Juggling", 1), run(), skill("Riddles", 1)],
        );
        assert_eq!((two.run.as_str(), two.trained.len()), ("The vault", 1));
        let undone = |position| LedgerEvent::Undone {
            position,
            what: String::new(),
        };
        let back = after(&c, &[run(), skill("Juggling", 1), undone(1)]);
        assert_eq!(back.trained, []);
        // A run written down by mistake.
        let back = after(&c, &[run(), skill("Juggling", 1), run(), undone(2)]);
        assert_eq!(back.trained.len(), 1);
    }

    #[test]
    fn sr4_p270_a_test_with_twice_the_new_rating() {
        let mut c = base(Edition::SR4);
        c.attributes.intuition = 4;
        let said = takes(&c, skill("Juggling", 3));
        assert_eq!(
            said,
            "Extended Test: Intuition + skill (6), 6 hits, 1 week a roll"
        );
        assert!(takes(&c, group(2)).ends_with("4 hits, 1 month a roll"));
        assert_eq!(
            takes(&c, attribute("strength", 3)),
            "the book gives no time"
        );
        let notes = |events: &[LedgerEvent]| {
            let all = [&[run()], events].concat();
            after(&c, &all).notes.len()
        };
        assert_eq!(notes(&[skill("Juggling", 3), attribute("body", 3)]), 0);
        assert_eq!(notes(&[skill("Juggling", 3), skill("Juggling", 4)]), 1);
        assert_eq!(notes(&[special("Juggling")]), 0);
        assert_eq!(notes(&[special("Juggling"), special("Riddles")]), 1);
        assert_eq!(notes(&[special("Juggling"), attribute("body", 3)]), 1);
    }

    #[test]
    fn sr6_p68_months_by_new_rank() {
        let c = base(Edition::SR6);
        assert_eq!(takes(&c, skill("Juggling", 3)), "3 months");
        assert_eq!(takes(&c, attribute("strength", 3)), "6 months");
        assert_eq!(takes(&c, special("Juggling")), "1 month");
        let expert = LedgerEvent::ExpertiseLearned {
            skill_name: "Juggling".to_string(),
            specialization: "Balls".to_string(),
            karma_cost: 5,
        };
        assert_eq!(takes(&c, expert), "2 months");
    }
}
