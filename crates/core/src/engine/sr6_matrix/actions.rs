//! Matrix initiative and actions. p. 175-184. Which actions there are comes from the game data.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    data::{ATTACK, ATTRIBUTES, DATA_PROCESSING, FIREWALL, MatrixEffect},
    devices::{Sr6Persona, less},
};
use crate::engine::{
    pools::{SkillFacts, SkillPool},
    sr6::{self, attribute},
    sr6_gear::bonuses::MOST_DICE,
};
use crate::model::{attributes::Attributes, character::ComputedCharacter, skills::Specialization};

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
    /// More or fewer.
    pub dice: i32,
    pub edge: bool,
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
}

impl Surfer<'_> {
    fn attributes(&self) -> &Attributes {
        &self.character.computed_attributes
    }

    fn matrix(&self, at: usize) -> i32 {
        self.persona.attributes[at].value
    }

    /// Dice for a skill with any attribute. None: it can't be tried.
    pub fn pool(&self, skill: &str, code: &str) -> Result<Option<i32>, String> {
        let value = attribute(self.attributes(), code);
        let value = i32::from(value.ok_or_else(|| format!("no attribute '{code}'"))?);
        let own = self
            .skill(skill)
            .ok_or_else(|| format!("no skill '{skill}'"))?;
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
    fn sum(&self, text: &str) -> Result<i32, String> {
        let part = |name: &str| {
            let own = sr6::ATTRIBUTES.iter().find(|a| a.2 == name);
            let own = own
                .and_then(|a| attribute(self.attributes(), a.0))
                .map(i32::from);
            let matrix = ATTRIBUTES.iter().position(|a| a.1 == name);
            let value = own.or(matrix.map(|at| self.matrix(at)));
            value.ok_or_else(|| format!("'{name}' in '{text}' isn't an attribute"))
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
        let mut out = vec![mode("AR", self.character.initiative, own, &[])];
        if cold {
            let needs = ["cold sim", "neural interface"];
            out.push(mode("Cold-sim VR", rank, 2 + self.vr_dice, &needs));
        }
        let needs = ["hot sim", "neural interface"];
        let more: i32 = self.effects.iter().map(|(_, e)| e.hot_sim_dice).sum();
        out.push(mode("Hot-sim VR", rank, 3 + self.vr_dice + more, &needs));
        out
    }

    fn action(&self, fact: &ActionFacts) -> Result<Sr6Action, String> {
        let less = less(self.persona, &fact.link);
        let used = |e: &MatrixEffect| e.dice.get(&fact.name).copied().unwrap_or(0);
        // The others always count.
        let (hacking, always): (Vec<_>, Vec<_>) = self.effects.iter().partition(|(_, e)| e.hacking);
        let always_dice: i32 = always.iter().map(|(_, e)| used(e)).sum();
        let hacking = hacking.into_iter().map(|(name, e)| (name, e, used(e)));
        let helps = hacking.chain(always.iter().map(|(name, e)| (name, e, 0)));
        let helps = helps.filter(|(_, e, dice)| *dice != 0 || e.edge.contains(&fact.name));
        let helps = helps.map(|(name, e, dice)| Sr6Help {
            name: name.clone(),
            dice: dice - self::less(self.persona, &e.link),
            edge: e.edge.contains(&fact.name),
            hacking: e.hacking,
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
            other => return Err(format!("no damage '{other}'")),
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
        notes: &mut Vec<String>,
    ) -> (Vec<Sr6Action>, Vec<Sr6MatrixDefense>) {
        let mut actions = vec![];
        let mut defenses: Vec<Sr6MatrixDefense> = vec![];
        for fact in facts {
            match self.action(fact) {
                Ok(action) => actions.push(action),
                Err(e) => notes.push(format!("{}: {e}", fact.name)),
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
                }),
                Err(e) => notes.push(format!("{}: {e}", fact.name)),
            }
        }
        // p. 179
        let filters: i32 = self.effects.iter().map(|(_, e)| e.biofeedback).sum();
        let willpower = i32::from(self.attributes().willpower) + filters;
        for (name, value) in [
            ("Matrix damage", self.matrix(FIREWALL)),
            ("biofeedback", willpower),
        ] {
            defenses.push(Sr6MatrixDefense {
                name: format!("Resist {name}"),
                value,
                against: vec![],
            });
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
        assert_eq!(modes[1].needs, ["cold sim", "neural interface"]);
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
            .map(|h| (h.name.as_str(), h.dice, h.edge));
        assert_eq!(
            helps.collect::<Vec<_>>(),
            [("Rude", 2, false), ("Sly", -2, true)]
        );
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
