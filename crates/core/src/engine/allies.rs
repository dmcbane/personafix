//! Ally spirits and what they cost: Street Magic p. 103-105, Street Grimoire p. 200-202.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    said::{Said, name},
};
use crate::say;

/// The spirit that isn't one of a tradition, and the SR4 metamagic that calls it.
pub const ALLY: &str = "Ally Spirit";
const CONJURATION: &str = "Ally Conjuration";

/// Every ally has them, besides the one that lets it act in the world.
const POWERS: [&str; 5] = [
    "Astral Form",
    "Banishing Resistance",
    "Realistic Form",
    "Sapience",
    "Sense Link",
];
const SKILLS: [&str; 4] = ["Assensing", "Astral Combat", "Perception", "Unarmed Combat"];
const CONJURING: [&str; 4] = ["Banishing", "Binding", "Summoning", "Conjuring"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AllySpell {
    pub name: String,
    /// Its conjurer knew it, which makes it cheaper.
    pub known: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Ally {
    pub id: String,
    pub name: String,
    pub force: u8,
    /// Its conjurer's when it was called.
    pub edge: u8,
    /// The power that lets it act in the world.
    pub way: String,
    /// Forms besides the first.
    pub forms: u8,
    /// With what they are for. Not those that every ally has.
    pub powers: Vec<String>,
    pub skills: Vec<String>,
    pub spells: Vec<AllySpell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum AllyStep {
    /// Called, or changed by another ritual if there is one with its id.
    Bound { ally: Box<Ally>, karma: i32 },
    /// It went free, or is gone.
    Lost { id: String, name: String },
}

/// What a character's allies are like.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Allies {
    /// The character can call one.
    pub can: bool,
    /// The ways one can act in the world.
    pub ways: Vec<String>,
    /// What every ally has.
    pub powers: Vec<String>,
    pub skills: Vec<String>,
}

fn ways(edition: Edition) -> &'static [&'static str] {
    match edition {
        Edition::SR4 => &["Materialization", "Inhabitation"],
        _ => &["Materialization", "Inhabitation", "Possession"],
    }
}

fn skills(edition: Edition) -> Vec<String> {
    let dodge = (edition == Edition::SR4).then_some("Dodge");
    let all = SKILLS.into_iter().chain(dodge);
    all.map(str::to_string).collect()
}

pub fn of(c: &ComputedCharacter) -> Allies {
    let edition = c.base.edition;
    let words = |all: &[&str]| all.iter().map(|w| w.to_string()).collect();
    Allies {
        can: can(c),
        ways: words(ways(edition)),
        powers: words(&POWERS),
        skills: skills(edition),
    }
}

/// SR4 needs a metamagic and SR5 a ritual, and both an initiate.
fn can(c: &ComputedCharacter) -> bool {
    let knows = match c.base.edition {
        Edition::SR4 => c.base.items.iter().any(|i| i.name == CONJURATION),
        Edition::SR5 => c.base.spells.iter().any(|s| {
            let data = s.data.as_ref();
            data.is_some_and(|d| d["bonus"]["addspirit"]["spirit"] == ALLY)
        }),
        Edition::SR6 => false,
    };
    knows && !c.base.purchases.initiations.is_empty()
}

/// Powers beyond one for each point of Force.
fn paid_powers(ally: &Ally) -> i32 {
    (ally.powers.len() as i32 - i32::from(ally.force)).max(0)
}

/// Karma for a new ally, or for what a ritual adds to the one from `before`.
pub fn price(edition: Edition, before: Option<&Ally>, ally: &Ally) -> Result<i32, Said> {
    if ally.force == 0 || !ways(edition).contains(&ally.way.as_str()) {
        return Err(say!("An ally needs a Force and a way to act in the world"));
    }
    let doubled = |all: &[String]| all.iter().collect::<BTreeSet<_>>().len() < all.len();
    let spells: Vec<String> = ally.spells.iter().map(|s| s.name.clone()).collect();
    if doubled(&ally.powers) || doubled(&ally.skills) || doubled(&spells) {
        return Err(say!("An ally has each power, skill and spell once"));
    }
    let every = skills(edition);
    let every = |s: &&String| every.contains(s) || CONJURING.contains(&s.as_str());
    if let Some(skill) = ally.skills.iter().find(every) {
        return Err(say!(
            "An ally can't be given {name}",
            name = name("skills/skills", skill)
        ));
    }
    let nothing = Ally::default();
    let old = before.unwrap_or(&nothing);
    let kept = |old: &[String], new: &[String]| old.iter().all(|o| new.contains(o));
    let same_way = before.is_none_or(|b| b.way == ally.way);
    let spells_kept = old.spells.iter().all(|o| ally.spells.contains(o));
    if ally.force < old.force
        || ally.forms < old.forms
        || !same_way
        || !spells_kept
        || !kept(&old.powers, &ally.powers)
        || !kept(&old.skills, &ally.skills)
    {
        return Err(say!("A ritual only adds to an ally"));
    }
    let each = if before.is_some() { 16 } else { 8 };
    let spell = |s: &AllySpell| if s.known { 3 } else { 5 };
    let all = |ally: &Ally| ally.spells.iter().map(spell).sum::<i32>();
    Ok(each * i32::from(ally.force - old.force)
        + 2 * i32::from(ally.forms - old.forms)
        + 5 * (paid_powers(ally) - paid_powers(old)).max(0)
        + 5 * (ally.skills.len() - old.skills.len()) as i32
        + all(ally)
        - all(old))
}

/// Does what the event says, and gives the karma it takes.
pub fn step(base: &mut CharacterBase, step: &AllyStep) -> Result<i32, Said> {
    let all = &mut base.purchases.allies;
    match step {
        AllyStep::Bound { ally, karma } => {
            match all.iter_mut().find(|a| a.id == ally.id) {
                Some(old) => *old = ally.as_ref().clone(),
                None => all.push(ally.as_ref().clone()),
            }
            Ok(*karma)
        }
        AllyStep::Lost { id, name } => {
            let before = all.len();
            all.retain(|a| a.id != *id);
            match all.len() < before {
                true => Ok(0),
                false => Err(say!("There is no ally {name}", name = name.as_str())),
            }
        }
    }
}

/// The price, if the rules allow it. None: it is about something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let LedgerEvent::Ally { step: taken } = event else {
        return Ok(None);
    };
    if let AllyStep::Bound { ally, karma } = taken {
        if !can(c) {
            return Err(say!("Only an initiate who learned it can call an ally"));
        }
        let mut old = c.base.purchases.allies.iter();
        let old = old.find(|a| a.id == ally.id);
        let new = |s: &&AllySpell| old.is_none_or(|o| !o.spells.contains(s));
        for spell in ally.spells.iter().filter(new) {
            let known = c.base.spells.iter().any(|s| s.name == spell.name);
            if spell.known != known {
                return Err(say!(
                    "What {name} costs an ally depends on whether its conjurer knows it",
                    name = name("spells/spells", &spell.name)
                ));
            }
        }
        let right = price(c.base.edition, old, ally)?;
        if right != *karma {
            return Err(say!("That ally costs {karma} karma", karma = right));
        }
    }
    step(&mut c.base.clone(), taken).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{learning, sheet::tests::base};
    use crate::ledger::projection::project;
    use crate::model::{items::OwnedItem, magic::Spell};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn words(all: &[&str]) -> Vec<String> {
        all.iter().map(|w| w.to_string()).collect()
    }

    fn ally() -> Ally {
        Ally {
            id: "a".to_string(),
            name: "Fluff".to_string(),
            force: 2,
            way: "Materialization".to_string(),
            forms: 1,
            powers: words(&["Purr", "Pounce", "Nap"]),
            skills: words(&["Baking"]),
            spells: vec![
                AllySpell {
                    name: "Glow".to_string(),
                    known: true,
                },
                AllySpell {
                    name: "Hum".to_string(),
                    known: false,
                },
            ],
            ..Default::default()
        }
    }

    /// Street Magic p. 103-104, Street Grimoire p. 201.
    #[test]
    fn a_new_ally_costs_what_it_can() {
        for edition in [Edition::SR4, Edition::SR5] {
            // Force 2 x 8, a form for 2, one power too many for 5, a skill for 5, spells for 3 and 5.
            assert_eq!(price(edition, None, &ally()), Ok(16 + 2 + 5 + 5 + 3 + 5));
            let with = |change: fn(&mut Ally)| {
                let mut a = ally();
                change(&mut a);
                price(edition, None, &a)
            };
            assert!(with(|a| a.force = 0).is_err());
            assert!(with(|a| a.skills.push("Binding".to_string())).is_err());
            assert!(with(|a| a.skills.push("Assensing".to_string())).is_err());
            assert!(with(|a| a.powers.push("Nap".to_string())).is_err());
            let possession = with(|a| a.way = "Possession".to_string());
            assert_eq!(possession.is_ok(), edition == Edition::SR5);
        }
    }

    /// Street Magic p. 105, Street Grimoire p. 202: a point of Force costs 16 then.
    #[test]
    fn a_ritual_adds_to_an_ally() {
        let old = ally();
        let mut new = ally();
        new.force = 3;
        // The third power is one of the three that come with the Force now.
        assert_eq!(price(Edition::SR5, Some(&old), &new), Ok(16));
        new.powers.push("Hiss".to_string());
        new.forms = 2;
        assert_eq!(price(Edition::SR5, Some(&old), &new), Ok(16 + 2));
        new.skills.clear();
        assert!(price(Edition::SR5, Some(&old), &new).is_err());
        assert_eq!(price(Edition::SR5, Some(&old), &old), Ok(0));
    }

    fn conjurer(edition: Edition) -> CharacterBase {
        let mut c = base(edition);
        c.attributes.magic = Some(5);
        c.purchases.initiations = vec![Default::default()];
        let spell = |name: &str, bonus: serde_json::Value| {
            let data = json!({"name": name, "category": "Illusion", "type": "M", "range": "LOS",
                "damage": "0", "duration": "S", "dv": "F-2", "bonus": bonus});
            Spell::new(name.to_string(), data).unwrap()
        };
        c.spells = vec![spell("Glow", json!({}))];
        match edition {
            Edition::SR4 => c.items.push(OwnedItem {
                kind: "metamagic/metamagics".to_string(),
                name: CONJURATION.to_string(),
                ..Default::default()
            }),
            _ => {
                let calls = json!({"addspirit": {"spirit": ALLY}});
                c.spells.push(spell("Calling", calls));
            }
        }
        c
    }

    #[test]
    fn initiates_who_learned_it_call_change_and_lose_allies() {
        for edition in [Edition::SR4, Edition::SR5] {
            let rules: &dyn CharacterRules = match edition {
                Edition::SR4 => &SR4Rules,
                _ => &SR5Rules,
            };
            let start = conjurer(edition);
            let bound = |ally: Ally, karma| LedgerEvent::Ally {
                step: AllyStep::Bound {
                    ally: Box::new(ally),
                    karma,
                },
            };
            let mut events = vec![LedgerEvent::KarmaReceived {
                amount: 80,
                reason: "r".to_string(),
                run_id: None,
            }];
            let c = project(&start, &events, rules);
            assert_eq!(learning::check(&c, &bound(ally(), 36)), Ok(()), "{edition}");
            assert!(learning::check(&c, &bound(ally(), 35)).is_err());
            let mut wrong = ally();
            wrong.spells[1].known = true;
            assert!(learning::check(&c, &bound(wrong, 34)).is_err());
            let mut new = start.clone();
            new.purchases.initiations.clear();
            let new = project(&new, &events, rules);
            assert!(learning::check(&new, &bound(ally(), 36)).is_err());

            events.push(bound(ally(), 36));
            let mut stronger = ally();
            stronger.force = 3;
            let c = project(&start, &events, rules);
            assert_eq!(learning::check(&c, &bound(stronger.clone(), 16)), Ok(()));
            events.push(bound(stronger, 16));
            let c = project(&start, &events, rules);
            assert_eq!(c.base.purchases.allies.len(), 1);
            assert_eq!(c.total_karma_spent, 52);
            let lost = LedgerEvent::Ally {
                step: AllyStep::Lost {
                    id: "a".to_string(),
                    name: "Fluff".to_string(),
                },
            };
            assert_eq!(learning::check(&c, &lost), Ok(()));
            events.push(lost);
            let c = project(&start, &events, rules);
            assert!(c.base.purchases.allies.is_empty());
            assert_eq!(c.total_karma_spent, 52);
        }
    }
}
