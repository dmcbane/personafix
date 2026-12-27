//! Matrix initiative and actions. p. 175-184. Which actions there are comes from the game data.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    data::{ATTACK, ATTRIBUTES, DATA_PROCESSING, FIREWALL, MatrixEffect, Offered},
    devices::{Sr6Persona, less},
    rigging::RIG,
};
use crate::engine::{
    pools::{SkillFacts, SkillPool},
    sr6::{self, attribute},
    sr6_gear::bonuses::MOST_DICE,
};
use crate::model::said::{self, Said, k};
use crate::model::{attributes::Attributes, character::ComputedCharacter, skills::Specialization};
use crate::say;

/// An entry's `action`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct ActionFacts {
    /// Filled in from the entry itself.
    pub name: String,
    pub page: String,
    pub legal: bool,
    /// Kinds of access it can be done with.
    pub access: Vec<String>,
    /// "": no test.
    pub skill: String,
    /// Its code, such as "LOG".
    pub attribute: String,
    pub threshold: Option<i32>,
    /// What a persona defends with, and what devices and hosts do.
    pub defense: String,
    pub other_defense: String,
    /// What the test is against, if that isn't a persona's.
    pub against: String,
    /// Minor, Major or Extended.
    pub time: String,
    /// Between the rolls of an extended test.
    pub every: String,
    /// "attack" or "sleaze" (p. 178).
    pub link: String,
    /// "attack": half of Attack and the net hits. "flat": 1 and the net hits.
    pub damage: String,
    /// A Minor action for those with "quick perception".
    pub quick: bool,
    /// What the character needs for it.
    pub needs: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Action {
    pub name: String,
    pub page: String,
    pub legal: bool,
    pub access: Vec<String>,
    /// What is rolled. "": no test.
    pub test: String,
    /// None: the character can't try it, or there is no test.
    pub pool: Option<i32>,
    /// Dice lost to the link with the lower of Attack and Sleaze. `pool` counts them.
    pub less: i32,
    pub specializations: Vec<Specialization>,
    /// Running programs that can be used with it.
    pub helps: Vec<Sr6Help>,
    pub threshold: Option<i32>,
    pub defense: String,
    pub other_defense: String,
    pub time: String,
    pub every: String,
    /// Before the net hits.
    pub damage: Option<i32>,
    /// What is missing.
    pub needs: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Help {
    pub name: String,
    pub dice: i32,
    /// Dice lost to its link with the lower of Attack and Sleaze. They are lost only once, however
    /// many programs are used (p. 178).
    pub less: i32,
    pub edge: bool,
    /// What else it does. "": nothing.
    pub note: String,
    /// Using it raises the Overwatch Score by 1.
    pub hacking: bool,
}

/// Dice that the persona defends itself with, and against which actions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6MatrixDefense {
    pub name: String,
    pub value: i32,
    pub against: Vec<String>,
    pub note: Said,
}

/// A way of being in the Matrix.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6MatrixMode {
    pub name: String,
    pub initiative: i32,
    pub dice: i32,
    pub minor_actions: i32,
    /// What is missing.
    pub needs: Vec<String>,
}

/// Someone in the Matrix.
pub struct Surfer<'a> {
    pub character: &'a ComputedCharacter,
    pub skills: &'a [SkillFacts],
    pub persona: &'a Sr6Persona,
    pub effects: &'a [(String, MatrixEffect)],
    pub gives: &'a BTreeSet<String>,
    /// Initiative dice that implants add in VR.
    pub vr_dice: i32,
    /// Of the best device it goes in with, or what a living persona has instead.
    pub device_rating: i32,
}

/// Whether a program that is `offered` can be used with it.
fn suits(offered: Offered, fact: &ActionFacts) -> bool {
    let defended = [&fact.defense, &fact.other_defense, &fact.against];
    match offered {
        Offered::None => false,
        Offered::Any => !fact.skill.is_empty(),
        Offered::Illegal => !fact.legal && defended.iter().any(|d| !d.is_empty()),
        Offered::Damage => !fact.damage.is_empty(),
    }
}

impl Surfer<'_> {
    fn attributes(&self) -> &Attributes {
        &self.character.computed_attributes
    }

    fn matrix(&self, at: usize) -> i32 {
        self.persona.attributes[at].value
    }

    /// Dice for a skill with any attribute. None: it can't be tried.
    pub fn pool(&self, skill: &str, code: &str) -> Result<Option<i32>, Said> {
        let value = attribute(self.attributes(), code);
        let value = i32::from(value.ok_or_else(|| say!("no attribute '{code}'", code))?);
        let own = self
            .skill(skill)
            .ok_or_else(|| say!("no skill '{skill}'", skill))?;
        if own.rating > 0 {
            return Ok(Some(value + own.rating + own.bonus));
        }
        let fact = self.skills.iter().find(|f| f.name == skill);
        // p. 92
        let tries = fact.is_some_and(|f| f.defaults) && value > 1;
        Ok(tries.then_some(value - 1))
    }

    pub fn skill(&self, name: &str) -> Option<&SkillPool> {
        self.character.pools.skills.iter().find(|s| s.name == name)
    }

    /// Dice of a sum such as "Willpower + Firewall".
    fn sum(&self, text: &str) -> Result<i32, Said> {
        let part = |name: &str| {
            let own = sr6::ATTRIBUTES.iter().find(|a| a.2 == name);
            let own = own
                .and_then(|a| attribute(self.attributes(), a.0))
                .map(i32::from);
            let matrix = ATTRIBUTES.iter().position(|a| a.1 == name);
            let value = own.or(matrix.map(|at| self.matrix(at)));
            value.ok_or_else(|| say!("'{name}' in '{text}' isn't an attribute", name, text))
        };
        text.split(" + ").map(part).sum()
    }

    /// With this initiative rank in VR. Technomancers have no cold sim.
    pub fn modes(&self, rank: i32, cold: bool) -> Vec<Sr6MatrixMode> {
        let mode = |name: &str, initiative: i32, dice: i32, needs: &[&str]| {
            let missing = needs.iter().filter(|n| !self.gives.contains(**n));
            Sr6MatrixMode {
                name: name.to_string(),
                initiative,
                dice: dice.clamp(1, MOST_DICE),
                // p. 40
                minor_actions: (1 + dice).clamp(1, 5),
                needs: missing.map(|n| n.to_string()).collect(),
            }
        };
        let own = i32::from(self.character.initiative_dice);
        let mut out = vec![mode(k("AR"), self.character.initiative, own, &[])];
        if cold {
            let needs = [k("cold sim"), k("neural interface")];
            out.push(mode(k("Cold-sim VR"), rank, 2 + self.vr_dice, &needs));
        }
        let needs = [k("hot sim"), k("neural interface")];
        let more: i32 = self.effects.iter().map(|(_, e)| e.hot_sim_dice).sum();
        out.push(mode(k("Hot-sim VR"), rank, 3 + self.vr_dice + more, &needs));
        out
    }

    fn action(&self, fact: &ActionFacts) -> Result<Sr6Action, Said> {
        let less = less(self.persona, &fact.link);
        let any = !fact.skill.is_empty();
        let used = |e: &MatrixEffect| {
            let any = if any { e.any_dice } else { 0 };
            e.dice.get(&fact.name).copied().unwrap_or(0) + any
        };
        // The others always count.
        let (hacking, always): (Vec<_>, Vec<_>) = self.effects.iter().partition(|(_, e)| e.hacking);
        let always_dice: i32 = always.iter().map(|(_, e)| used(e)).sum();
        let hacking = hacking.into_iter().map(|(name, e)| (name, e, used(e)));
        let sometimes = |e: &MatrixEffect| match suits(e.offered, fact) {
            true => e.offered_dice,
            false => 0,
        };
        let helps = hacking.chain(always.iter().map(|(name, e)| (name, e, sometimes(e))));
        let helps = helps.filter(|(_, e, dice)| {
            *dice != 0 || e.edge.contains(&fact.name) || suits(e.offered, fact)
        });
        let helps = helps.map(|(name, e, dice)| Sr6Help {
            name: name.clone(),
            dice,
            // The action itself takes them already.
            less: match e.link == fact.link {
                true => 0,
                false => self::less(self.persona, &e.link),
            },
            edge: e.edge.contains(&fact.name),
            hacking: e.hacking,
            note: match suits(e.offered, fact) || e.any_dice != 0 {
                true => e.summary.clone(),
                false => String::new(),
            },
        });
        let helps = helps.collect();
        let (mut test, mut pool, mut specializations) = (String::new(), None, vec![]);
        if !fact.skill.is_empty() {
            let names = sr6::ATTRIBUTES.iter().find(|a| a.1 == fact.attribute);
            test = format!("{} + {}", fact.skill, names.map_or("", |a| a.2));
            pool = self.pool(&fact.skill, &fact.attribute)?;
            pool = pool.map(|p| (p + always_dice - less).max(0));
            let own = self.skill(&fact.skill);
            specializations = own.map(|s| s.specializations.clone()).unwrap_or_default();
        }
        let quick = fact.quick && self.gives.contains("quick perception");
        let damage = match fact.damage.as_str() {
            "" => None,
            "attack" => Some((self.matrix(ATTACK) + 1) / 2),
            "flat" => Some(1),
            other => return Err(say!("no damage '{other}'", other)),
        };
        let needs = fact.needs.iter().filter(|n| !self.gives.contains(*n));
        Ok(Sr6Action {
            name: fact.name.clone(),
            page: fact.page.clone(),
            legal: fact.legal,
            access: fact.access.clone(),
            test,
            pool,
            less,
            specializations,
            helps,
            threshold: fact.threshold,
            defense: match fact.defense.as_str() {
                "" => fact.against.clone(),
                defense => defense.to_string(),
            },
            other_defense: fact.other_defense.clone(),
            time: if quick { "Minor" } else { &fact.time }.to_string(),
            every: fact.every.clone(),
            damage,
            needs: needs.cloned().collect(),
            summary: fact.summary.clone(),
        })
    }

    /// What the character can do and what it defends with. The notes say what can't be read.
    pub fn actions(
        &self,
        facts: &[ActionFacts],
        notes: &mut Vec<Said>,
    ) -> (Vec<Sr6Action>, Vec<Sr6MatrixDefense>) {
        let mut actions = vec![];
        let mut defenses: Vec<Sr6MatrixDefense> = vec![];
        for fact in facts {
            match self.action(fact) {
                Ok(action) => actions.push(action),
                Err(e) => notes.push(say!(
                    "{name}: {problem}",
                    name = said::name("", &fact.name),
                    problem = e
                )),
            }
            if fact.defense.is_empty() {
                continue;
            }
            if let Some(known) = defenses.iter_mut().find(|d| d.name == fact.defense) {
                known.against.push(fact.name.clone());
                continue;
            }
            match self.sum(&fact.defense) {
                Ok(value) => defenses.push(Sr6MatrixDefense {
                    name: fact.defense.clone(),
                    value,
                    against: vec![fact.name.clone()],
                    ..Default::default()
                }),
                Err(e) => notes.push(say!(
                    "{name}: {problem}",
                    name = said::name("", &fact.name),
                    problem = e
                )),
            }
        }
        // p. 179
        let filters: i32 = self.effects.iter().map(|(_, e)| e.biofeedback).sum();
        let willpower = i32::from(self.attributes().willpower) + filters;
        let more: i32 = self.effects.iter().map(|(_, e)| e.more_damage).sum();
        let resist = |name: &str, value: i32, note: Said| Sr6MatrixDefense {
            name: name.to_string(),
            value,
            against: vec![],
            note,
        };
        let note = match more {
            0 => Said::default(),
            more => say!("and {more} more that can't be resisted", more),
        };
        defenses.push(resist(
            k("Resist Matrix damage"),
            self.matrix(FIREWALL),
            note,
        ));
        defenses.push(resist(k("Resist biofeedback"), willpower, Said::default()));
        // p. 198
        let rigger: i32 = self.effects.iter().map(|(_, e)| e.rigger_dice).sum();
        if rigger > 0 && self.gives.contains(RIG) {
            let name = k("Resist biofeedback, rigging in hot sim");
            defenses.push(resist(name, willpower + rigger, Said::default()));
        }
        // p. 184
        let tough = self.device_rating.max(i32::from(self.attributes().body));
        for (program, effect) in self.effects.iter().filter(|(_, e)| !e.resists.is_empty()) {
            let name = format!("Resist {} with {program}", effect.resists);
            defenses.push(resist(&name, tough, Said::default()));
        }
        (actions, defenses)
    }

    /// Initiative rank in VR with devices (p. 179).
    pub fn rank(&self) -> i32 {
        i32::from(self.attributes().intuition) + self.matrix(DATA_PROCESSING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        pools::Pools, sheet::tests::base, sr6_matrix::devices::Sr6MatrixAttribute,
    };
    use crate::model::edition::Edition;
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};

    fn surf<T>(
        ranks: i32,
        effects: &[(&str, MatrixEffect)],
        gives: &[&str],
        look: impl Fn(&Surfer) -> T,
    ) -> T {
        let mut base = base(Edition::SR6);
        (base.attributes.logic, base.attributes.intuition) = (5, 4);
        (base.attributes.willpower, base.attributes.reaction) = (2, 3);
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        c.pools = Pools {
            skills: vec![SkillPool {
                name: "Poking".to_string(),
                rating: ranks,
                ..Default::default()
            }],
            ..Default::default()
        };
        let named = ATTRIBUTES.iter().zip([5, 3, 6, 1]);
        let attributes = named.map(|((_, name), value)| Sr6MatrixAttribute {
            name: name.to_string(),
            base: value,
            value,
        });
        let effects: Vec<_> = effects
            .iter()
            .map(|(n, e)| (n.to_string(), e.clone()))
            .collect();
        look(&Surfer {
            character: &c,
            skills: &[SkillFacts {
                name: "Poking".to_string(),
                defaults: true,
                ..Default::default()
            }],
            persona: &Sr6Persona {
                attributes: attributes.collect(),
                ..Default::default()
            },
            effects: &effects,
            gives: &gives.iter().map(|g| g.to_string()).collect(),
            vr_dice: 1,
            device_rating: 4,
        })
    }

    fn poke() -> ActionFacts {
        ActionFacts {
            name: "Poke".to_string(),
            skill: "Poking".to_string(),
            attribute: "LOG".to_string(),
            time: "Major".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn initiative_by_the_way_of_being_there() {
        let modes = surf(1, &[], &["hot sim"], |s| s.modes(s.rank(), true));
        let numbers = modes
            .iter()
            .map(|m| (m.initiative, m.dice, m.minor_actions));
        assert_eq!(
            numbers.collect::<Vec<_>>(),
            [(7, 1, 2), (10, 3, 4), (10, 4, 5)]
        );
        assert_eq!(modes[1].needs, [k("cold sim"), k("neural interface")]);
        assert_eq!(modes[2].needs, ["neural interface"]);
    }

    #[test]
    fn dice_come_from_skill_link_and_programs() {
        let quiet = ActionFacts {
            link: "sleaze".to_string(),
            quick: true,
            ..poke()
        };
        let act = |ranks, fact: &ActionFacts, effects: &[(&str, MatrixEffect)], gives: &[&str]| {
            surf(ranks, effects, gives, |s| s.action(fact).unwrap())
        };
        let plain = act(3, &poke(), &[], &[]);
        assert_eq!(
            (plain.pool, plain.test.as_str()),
            (Some(8), "Poking + Logic")
        );
        let sneaky = act(3, &quiet, &[], &["quick perception"]);
        assert_eq!((sneaky.pool, sneaky.less), (Some(6), 2));
        assert_eq!(sneaky.time, "Minor");
        assert_eq!(act(0, &poke(), &[], &[]).pool, Some(4));

        let dice = |hacking| MatrixEffect {
            dice: [("Poke".to_string(), 2)].into(),
            hacking,
            ..Default::default()
        };
        let edge = MatrixEffect {
            edge: vec!["Poke".to_string()],
            hacking: true,
            link: "sleaze".to_string(),
            ..Default::default()
        };
        let all = [("Calm", dice(false)), ("Rude", dice(true)), ("Sly", edge)];
        let helped = act(3, &poke(), &all, &[]);
        assert_eq!(helped.pool, Some(10));
        let helps = helped
            .helps
            .iter()
            .map(|h| (h.name.as_str(), h.dice, h.less, h.edge));
        assert_eq!(
            helps.collect::<Vec<_>>(),
            [("Rude", 2, 0, false), ("Sly", 0, 2, true)]
        );
        // The action is linked to the same attribute, which counts once.
        let both = ActionFacts {
            link: "sleaze".to_string(),
            ..poke()
        };
        let both = act(3, &both, &all, &[]);
        assert_eq!((both.less, both.helps[1].less), (2, 0));
    }

    #[test]
    fn programs_are_offered_for_what_they_help_with() {
        let program = |offered, any_dice| MatrixEffect {
            offered,
            any_dice,
            hacking: true,
            summary: "more".to_string(),
            ..Default::default()
        };
        let all = [
            ("Every", program(Offered::Any, 0)),
            ("Rude", program(Offered::Illegal, 0)),
            ("Hurt", program(Offered::Damage, 0)),
            ("Fast", program(Offered::None, 2)),
        ];
        let names = |fact: &ActionFacts| {
            let action = surf(3, &all, &[], |s| s.action(fact).unwrap());
            assert!(action.helps.iter().all(|h| h.note == "more"));
            let names = action.helps.into_iter().map(|h| (h.name, h.dice));
            names.collect::<Vec<_>>()
        };
        let own = |names: &[(&str, i32)]| -> Vec<_> {
            names.iter().map(|(n, d)| (n.to_string(), *d)).collect()
        };
        assert_eq!(names(&poke()), own(&[("Every", 0), ("Fast", 2)]));
        let slap = ActionFacts {
            defense: "Willpower + Firewall".to_string(),
            damage: "flat".to_string(),
            ..poke()
        };
        let every = own(&[("Every", 0), ("Rude", 0), ("Hurt", 0), ("Fast", 2)]);
        assert_eq!(names(&slap), every);
        let legal = ActionFacts {
            legal: true,
            ..slap
        };
        assert_eq!(names(&legal).len(), 3);
        // Nothing is rolled.
        let quiet = ActionFacts {
            skill: String::new(),
            ..poke()
        };
        assert!(names(&quiet).is_empty());
    }

    #[test]
    fn programs_help_against_damage() {
        let effects = [
            (
                "Pillow",
                MatrixEffect {
                    resists: "falls".to_string(),
                    ..Default::default()
                },
            ),
            (
                "Double",
                MatrixEffect {
                    more_damage: 1,
                    rigger_dice: 2,
                    ..Default::default()
                },
            ),
        ];
        let defenses = |gives: &[&str]| {
            surf(1, &effects, gives, |s| s.actions(&[], &mut vec![]).1)
                .into_iter()
                .map(|d| (d.name, d.value, d.note.to_string()))
                .collect::<Vec<_>>()
        };
        let line = |name: &str, value, note: &str| (name.to_string(), value, note.to_string());
        let usual = [
            line(
                "Resist Matrix damage",
                1,
                "and 1 more that can't be resisted",
            ),
            line("Resist biofeedback", 2, ""),
        ];
        let pillow = line("Resist falls with Pillow", 4, "");
        assert_eq!(
            defenses(&[]),
            [&usual[..], std::slice::from_ref(&pillow)].concat()
        );
        let rig = line("Resist biofeedback, rigging in hot sim", 4, "");
        assert_eq!(defenses(&[RIG]), [&usual[..], &[rig, pillow]].concat());
    }

    #[test]
    fn defenses_are_gathered() {
        let slap = |name: &str, defense: &str| ActionFacts {
            name: name.to_string(),
            defense: defense.to_string(),
            damage: "attack".to_string(),
            ..poke()
        };
        let facts = [
            slap("Slap", "Willpower + Firewall"),
            slap("Kick", "Willpower + Firewall"),
            slap("Odd", "Willpower + Luck"),
            ActionFacts {
                skill: "Sulking".to_string(),
                ..poke()
            },
        ];
        let ((actions, defenses), notes) = surf(1, &[], &[], |s| {
            let mut notes = vec![];
            (s.actions(&facts, &mut notes), notes)
        });
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert_eq!(actions[0].damage, Some(3));
        assert_eq!((defenses[0].value, defenses[0].against.len()), (3, 2));
        assert_eq!((defenses[1].value, defenses[2].value), (1, 2));
    }
}
