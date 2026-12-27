//! Spells that sustain themselves for karma: SR4A p. 198, SR5 core p. 326.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::effects::EffectKind;
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    said::{Said, name},
};
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quickened {
    pub id: String,
    /// As the character's spells have it, or with what was picked for it.
    pub name: String,
    pub category: String,
    pub force: i32,
    /// Karma that was spent on it, which also protects it. None of it comes back.
    pub karma: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum QuickenStep {
    Quickened {
        spell: Quickened,
    },
    /// It was dispelled, or its caster let it go.
    Ended {
        id: String,
        name: String,
    },
}

/// Least and most karma for a spell of this Force. SR4 wants the Force, and takes as much again.
pub fn karma(edition: Edition, force: i32) -> Option<(i32, i32)> {
    match edition {
        Edition::SR4 => Some((force, 2 * force)),
        Edition::SR5 => Some((1, force)),
        Edition::SR6 => None,
    }
}

/// Does what the event says, and gives the karma it takes.
pub fn step(base: &mut CharacterBase, step: &QuickenStep) -> Result<i32, Said> {
    let all = &mut base.purchases.quickened;
    match step {
        QuickenStep::Quickened { spell } => {
            if all.iter().any(|q| q.id == spell.id) {
                return Err(say!(
                    "{name} is quickened already",
                    name = name("spells/spells", &spell.name)
                ));
            }
            all.push(spell.clone());
            Ok(spell.karma)
        }
        QuickenStep::Ended { id, name: called } => {
            let before = all.len();
            all.retain(|q| q.id != *id);
            match all.len() < before {
                true => Ok(0),
                false => Err(say!(
                    "{name} isn't quickened",
                    name = name("spells/spells", called)
                )),
            }
        }
    }
}

/// The price, if the rules allow it. None: it is about something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let LedgerEvent::Quickening { step: taken } = event else {
        return Ok(None);
    };
    if let QuickenStep::Quickened { spell } = taken {
        if !can(c) {
            return Err(say!("Only the metamagic Quickening does that"));
        }
        // "Increase [Attribute] (Body)" is known without what was picked.
        let known = |s: &&crate::model::magic::Spell| {
            let picked = spell.name.strip_prefix(s.name.as_str());
            !s.alchemical && picked.is_some_and(|p| p.is_empty() || p.starts_with(" ("))
        };
        if !c.base.spells.iter().any(|s| known(&s)) {
            return Err(say!(
                "The character doesn't know {name}",
                name = name("spells/spells", &spell.name)
            ));
        }
        let (least, most) = karma(c.base.edition, spell.force).unwrap_or_default();
        if spell.force < 1 || !(least..=most).contains(&spell.karma) {
            return Err(say!(
                "Quickening a spell of Force {force} takes {least} to {most} karma",
                force = spell.force,
                least,
                most
            ));
        }
    }
    step(&mut c.base.clone(), taken).map(Some)
}

/// Whether the character knows how.
pub fn can(c: &ComputedCharacter) -> bool {
    c.effects.iter().any(|e| e.kind == EffectKind::Quickening)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{learning, sheet::tests::base};
    use crate::ledger::projection::project;
    use crate::model::{condition::Condition, items::OwnedItem, magic::Spell};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn mage(edition: Edition, bonus: serde_json::Value) -> CharacterBase {
        let mut c = base(edition);
        c.attributes.magic = Some(5);
        c.items = vec![OwnedItem {
            id: "m".to_string(),
            kind: "metamagic/metamagics".to_string(),
            name: "Looping".to_string(),
            data: json!({ "bonus": bonus }),
            ..Default::default()
        }];
        let glow = json!({"name": "Glow", "category": "Illusion", "type": "M", "range": "LOS",
            "damage": "0", "duration": "S", "dv": "F-2"});
        c.spells = vec![Spell::new("s".to_string(), glow).unwrap()];
        c
    }

    fn quicken(force: i32, karma: i32) -> LedgerEvent {
        let spell = Quickened {
            id: "q".to_string(),
            name: "Glow".to_string(),
            category: "Illusion".to_string(),
            force,
            karma,
        };
        LedgerEvent::Quickening {
            step: QuickenStep::Quickened { spell },
        }
    }

    fn rules(edition: Edition) -> &'static dyn CharacterRules {
        match edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        }
    }

    /// SR5 core p. 326: 1 karma up to the Force. SR4A p. 198: the Force, and up to as much again.
    #[test]
    fn karma_goes_by_force() {
        let bonus = json!({"quickeningmetamagic": ""});
        let earned = |n| LedgerEvent::KarmaReceived {
            amount: n,
            reason: "r".to_string(),
            run_id: None,
        };
        for (edition, least, most) in [(Edition::SR4, 4, 8), (Edition::SR5, 1, 4)] {
            let c = project(&mage(edition, bonus.clone()), &[earned(30)], rules(edition));
            for karma in 0..12 {
                let right = (least..=most).contains(&karma);
                let allowed = learning::check(&c, &quicken(4, karma)).is_ok();
                assert_eq!(allowed, right, "{edition} {karma}");
            }
            assert!(learning::check(&c, &quicken(0, 0)).is_err());
            let poor = project(&mage(edition, bonus.clone()), &[], rules(edition));
            assert!(learning::check(&poor, &quicken(4, 4)).is_err());
            // Without the metamagic, or the spell.
            let c = project(&mage(edition, json!({})), &[earned(30)], rules(edition));
            assert!(learning::check(&c, &quicken(4, 4)).is_err());
            let mut other = mage(edition, bonus.clone());
            other.spells[0].alchemical = true;
            let c = project(&other, &[earned(30)], rules(edition));
            assert!(learning::check(&c, &quicken(4, 4)).is_err());
        }
    }

    #[test]
    fn it_lasts_until_it_ends_and_the_karma_is_gone() {
        let start = mage(Edition::SR5, json!({"quickeningmetamagic": ""}));
        let healed = LedgerEvent::ConditionChanged {
            now: Box::new(Condition::default()),
        };
        let mut events = vec![quicken(4, 3), healed];
        let c = project(&start, &events, &SR5Rules);
        assert_eq!(c.base.purchases.quickened.len(), 1);
        assert_eq!(c.total_karma_spent, 3);
        let end = LedgerEvent::Quickening {
            step: QuickenStep::Ended {
                id: "q".to_string(),
                name: "Glow".to_string(),
            },
        };
        assert_eq!(learning::check(&c, &end), Ok(()));
        events.push(end.clone());
        let c = project(&start, &events, &SR5Rules);
        assert!(c.base.purchases.quickened.is_empty());
        assert_eq!(c.total_karma_spent, 3);
        assert!(learning::check(&c, &end).is_err());
    }
}
