//! SR5: the Infected who live on the Essence of others. It comes and goes, and Magic follows it
//! (core p. 396-397 and 401, Run Faster p. 141). All amounts of Essence are in hundredths.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::critter::POWER;
use super::effects::{Effect, EffectKind};
use super::natural_magic;
use crate::ledger::events::LedgerEvent;
use crate::model::said::{Said, word};
use crate::model::{
    build::BuildSettings,
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
};
use crate::rules::sr5_karma::{special_after_loss, special_start};
use crate::say;

/// The most Essence can add to an attribute (core p. 397).
const MOST_BOOST: u8 = 4;
const POINT: i32 = 100;
const BOOSTED: [&str; 9] = [
    "BOD", "AGI", "REA", "STR", "WIL", "LOG", "INT", "CHA", "MAG",
];

/// What came of draining and losing Essence.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Fed {
    /// Above or below what the character has without it.
    pub essence: i32,
    /// Points of Magic that can't be reached until they are reconnected.
    pub shut: u8,
    /// Attributes with Essence in them, by code. They last for 12 hours.
    pub boosts: BTreeMap<String, u8>,
}

/// What the Infected do with Essence, besides draining it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum FeedStep {
    /// A point of Essence went into an attribute.
    Boosted { attribute: String },
    /// The 12 hours are over.
    BoostsOver,
    /// A point of Magic can be reached again. No karma: for a geas.
    Reconnected { karma: i32 },
}

/// How one of them is now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Feeding {
    pub now: i32,
    /// Without draining any. Draining beyond it is addictive.
    pub normal: i32,
    pub most: i32,
    /// Points of Magic that can't be reached.
    pub shut: u8,
    /// Karma for the next of them. None: Essence is too low, or none is missing.
    pub reconnect: Option<i32>,
    /// What can be boosted, and by how much it is.
    pub boosts: Vec<(String, u8)>,
    pub most_boost: u8,
    /// How long it lives without any Essence.
    pub days: i32,
}

pub fn drains(base: &CharacterBase) -> bool {
    let power = |name: &str| {
        let mut all = base.items.iter();
        all.any(|i| i.kind == POWER && i.name == name)
    };
    base.edition == Edition::SR5 && power("Essence Drain") && power("Essence Loss")
}

fn normal(base: &CharacterBase) -> i32 {
    base.essence().essence.0
}

/// Essence with what was drained and lost.
pub fn essence(base: &CharacterBase) -> i32 {
    normal(base) + base.purchases.fed.essence
}

/// Twice the natural maximum, less what is gone for good (core p. 397, Run Faster p. 141).
fn most(base: &CharacterBase) -> i32 {
    base.attributes.essence + normal(base)
}

/// Magic without what can't be reached. For many of them it only comes with the infection.
fn own_magic(base: &CharacterBase) -> u8 {
    let base = &*natural_magic::filled(base);
    let value = base.attributes.magic.unwrap_or(0);
    let build = base.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR5));
    let start = special_start(base, &build).unwrap_or(value);
    let loss = base.essence().magic_loss;
    let usual = || special_after_loss(value, start, loss);
    let grades = base.purchases.initiations.len();
    base.rules().after_loss(value, grades, loss, usual)
}

/// Essence and the grade of initiation.
fn most_magic(base: &CharacterBase) -> i32 {
    essence(base).max(0) / POINT + base.purchases.initiations.len() as i32
}

/// Magic above the maximum can't be reached from now on.
pub fn settle(base: &mut CharacterBase) {
    if base.purchases.fed == Fed::default() || !drains(base) {
        return;
    }
    let above = i32::from(own_magic(base)) - most_magic(base);
    let fed = &mut base.purchases.fed;
    fed.shut = fed.shut.max(above.clamp(0, 255) as u8);
}

fn only_infected() -> Said {
    say!("Only the Infected live on Essence")
}

/// Another amount of Essence, by draining it or by losing some.
pub fn drain(base: &mut CharacterBase, now: i32) -> Result<(), Said> {
    if !drains(base) {
        return Err(only_infected());
    }
    let most = most(base);
    if !(0..=most).contains(&now) {
        return Err(say!(
            "Essence goes from 0 to {most}",
            most = f64::from(most) / 100.0
        ));
    }
    let normal = normal(base);
    let beyond = |essence: i32| (essence - normal).max(0) / POINT;
    // Each point beyond the normal reconnects one of Magic (Run Faster p. 141).
    let back = beyond(now) - beyond(essence(base));
    let fed = &mut base.purchases.fed;
    fed.shut = fed.shut.saturating_sub(back.clamp(0, 255) as u8);
    fed.essence = now - normal;
    Ok(())
}

/// Karma for the next point of Magic: its new rating. None: there is none to be had.
fn reconnect_price(base: &CharacterBase) -> Option<i32> {
    let shut = i32::from(base.purchases.fed.shut);
    let next = i32::from(own_magic(base)) - shut + 1;
    (shut > 0 && next <= most_magic(base)).then_some(next)
}

/// The karma it takes.
pub fn step(base: &mut CharacterBase, step: &FeedStep) -> Result<i32, Said> {
    if !drains(base) {
        return Err(only_infected());
    }
    match step {
        FeedStep::Boosted { attribute } => {
            if !BOOSTED.contains(&attribute.as_str()) {
                return Err(say!(
                    "Essence can't raise {name}",
                    name = attribute.as_str()
                ));
            }
            if essence(base) < POINT {
                return Err(say!("There isn't a point of Essence left"));
            }
            let fed = &mut base.purchases.fed;
            let boost = fed.boosts.entry(attribute.clone()).or_default();
            if *boost >= MOST_BOOST {
                return Err(say!(
                    "{name} can't be boosted by more than {most}",
                    name = word(attribute),
                    most = i32::from(MOST_BOOST)
                ));
            }
            *boost += 1;
            fed.essence -= POINT;
            Ok(0)
        }
        FeedStep::BoostsOver => {
            base.purchases.fed.boosts.clear();
            Ok(0)
        }
        FeedStep::Reconnected { karma } => {
            let price = reconnect_price(base);
            let price = price.ok_or_else(|| say!("There is no Magic to reconnect now"))?;
            if ![0, price].contains(karma) {
                return Err(say!("That costs {price} karma, or a geas", price));
            }
            base.purchases.fed.shut -= 1;
            Ok(*karma)
        }
    }
}

/// Whether the rules allow it, and the karma it takes. None: it is about something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let mut base = c.base.clone();
    match event {
        LedgerEvent::EssenceDrained { now, .. } => drain(&mut base, *now).map(|()| Some(0)),
        LedgerEvent::Fed { step: taken } => step(&mut base, taken).map(Some),
        LedgerEvent::EssenceLost { amount, .. } => {
            let left = c.computed_attributes.essence;
            match (1..=left.max(0)).contains(amount) {
                true => Ok(Some(0)),
                false => Err(say!(
                    "There are only {left} points of Essence left",
                    left = f64::from(left) / 100.0
                )),
            }
        }
        _ => Ok(None),
    }
}

/// What the boosts do to attributes.
pub fn effects(base: &CharacterBase) -> Vec<Effect> {
    let boosts = base.purchases.fed.boosts.iter();
    boosts
        .map(|(code, n)| Effect::new(EffectKind::Attribute, code.as_str(), f64::from(*n)))
        .collect()
}

pub fn of(c: &ComputedCharacter) -> Option<Feeding> {
    let base = &c.base;
    let a = &c.computed_attributes;
    drains(base).then(|| Feeding {
        now: essence(base),
        normal: normal(base),
        most: most(base),
        shut: base.purchases.fed.shut,
        reconnect: reconnect_price(base),
        boosts: BOOSTED
            .iter()
            .map(|code| {
                let boost = base.purchases.fed.boosts.get(*code);
                (code.to_string(), boost.copied().unwrap_or(0))
            })
            .collect(),
        most_boost: MOST_BOOST,
        days: i32::from(a.body) + i32::from(a.willpower),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::projection::project;
    use crate::model::items::OwnedItem;
    use crate::model::magic::GradeStep;
    use crate::rules::sr5::SR5Rules;

    fn infected(magic: u8) -> CharacterBase {
        let mut c = base(Edition::SR5);
        c.attributes.magic = Some(magic);
        c.purchases.special_start = Some(1);
        let power = |name: &str| OwnedItem {
            id: name.to_string(),
            kind: POWER.to_string(),
            name: name.to_string(),
            ..Default::default()
        };
        c.items = vec![power("Essence Drain"), power("Essence Loss")];
        c
    }

    fn run(c: &CharacterBase, events: &[LedgerEvent]) -> ComputedCharacter {
        let found = project(c, events, &SR5Rules);
        let bad = found.validation_errors.iter();
        let bad: Vec<_> = bad.filter(|e| e.field == "ledger").collect();
        assert!(bad.is_empty(), "{bad:?}");
        found
    }

    fn drained(now: i32) -> LedgerEvent {
        LedgerEvent::EssenceDrained {
            now,
            reason: String::new(),
        }
    }

    fn fed(step: FeedStep) -> LedgerEvent {
        LedgerEvent::Fed { step }
    }

    fn state(c: &ComputedCharacter) -> (i32, Option<u8>) {
        (c.computed_attributes.essence, c.computed_attributes.magic)
    }

    #[test]
    fn rf_p141_magic_is_no_higher_than_essence_and_stays_down() {
        let c = infected(5);
        assert_eq!(state(&run(&c, &[])), (600, Some(5)));
        assert_eq!(state(&run(&c, &[drained(350)])), (350, Some(3)));
        // It doesn't come back by itself.
        let back = run(&c, &[drained(350), drained(600)]);
        assert_eq!(state(&back), (600, Some(3)));
        let feeding = of(&back).unwrap();
        assert_eq!((feeding.shut, feeding.reconnect), (2, Some(4)));
        // Its grade counts on top.
        let mut c = infected(5);
        c.purchases.initiations = vec![GradeStep::default()];
        assert_eq!(state(&run(&c, &[drained(350)])).1, Some(4));
    }

    #[test]
    fn rf_p141_three_ways_to_reach_magic_again() {
        let c = infected(5);
        let low = [drained(300), drained(600)];
        let then = |more: LedgerEvent| {
            let mut all = low.to_vec();
            all.push(more);
            run(&c, &all)
        };
        let paid = then(fed(FeedStep::Reconnected { karma: 4 }));
        assert_eq!((state(&paid).1, paid.total_karma_spent), (Some(4), 4));
        assert_eq!(
            state(&then(fed(FeedStep::Reconnected { karma: 0 }))).1,
            Some(4)
        );
        // A point beyond the normal for each.
        assert_eq!(state(&then(drained(750))), (750, Some(4)));
        assert_eq!(state(&then(drained(800))), (800, Some(5)));
        let base = run(&c, &low);
        let check = |karma| check(&base, &fed(FeedStep::Reconnected { karma }));
        assert_eq!(check(4), Ok(Some(4)));
        assert!(check(3).is_err());
        let now = run(&c, &[drained(300)]);
        assert_eq!(of(&now).unwrap().reconnect, None); // Essence is still too low
    }

    #[test]
    fn sr5_p397_essence_goes_to_twice_the_natural_maximum() {
        let c = infected(1);
        assert_eq!(of(&run(&c, &[])).unwrap().most, 1200);
        let computed = run(&c, &[]);
        assert!(check(&computed, &drained(1200)).is_ok());
        assert!(check(&computed, &drained(1201)).is_err());
        assert!(check(&computed, &drained(-1)).is_err());
        // What is gone for good lowers it (Run Faster p. 141).
        let lost = LedgerEvent::EssenceLost {
            amount: 100,
            reason: String::new(),
        };
        let now = run(&c, &[drained(900), lost]);
        assert_eq!((of(&now).unwrap().most, of(&now).unwrap().now), (1100, 800));
        let plain = run(&base(Edition::SR5), &[]);
        assert!(check(&plain, &drained(500)).is_err());
        assert_eq!(of(&plain), None);
    }

    #[test]
    fn sr5_p397_essence_boosts_attributes_for_a_while() {
        let c = infected(5);
        let boost = |code: &str| {
            fed(FeedStep::Boosted {
                attribute: code.to_string(),
            })
        };
        let plain = run(&c, &[]);
        let two = run(
            &c,
            &[drained(1200), boost("STR"), boost("STR"), boost("MAG")],
        );
        assert_eq!(state(&two), (900, Some(6)));
        let strength = |c: &ComputedCharacter| c.computed_attributes.strength;
        assert_eq!(strength(&two), strength(&plain) + 2);
        let all = [
            drained(1200),
            boost("STR"),
            boost("STR"),
            boost("STR"),
            boost("STR"),
        ];
        let full = run(&c, &all);
        assert!(check(&full, &boost("STR")).is_err());
        assert!(check(&full, &boost("EDG")).is_err());
        let over = run(&c, &[drained(700), boost("STR"), fed(FeedStep::BoostsOver)]);
        assert_eq!((strength(&over), state(&over).0), (strength(&plain), 600));
        let empty = run(&c, &[drained(50)]);
        assert!(check(&empty, &boost("STR")).is_err());
    }

    #[test]
    fn augmentations_take_essence_from_what_was_drained_too() {
        let c = infected(5);
        let mut hurt = run(&c, &[drained(800)]).base;
        hurt.essence_hole = 100;
        assert_eq!((essence(&hurt), most(&hurt)), (700, 1100));
    }

    #[test]
    fn magic_lost_to_augmentations_is_not_taken_a_second_time() {
        let mut c = infected(5);
        c.essence_hole = 100;
        c.purchases.initiations = vec![GradeStep::default()];
        assert_eq!(state(&run(&c, &[])), (500, Some(4)));
        // Drinking a little leaves what Essence and the grade still carry.
        let more = run(&c, &[drained(600)]);
        assert_eq!(
            (state(&more), more.base.purchases.fed.shut),
            ((600, Some(4)), 0)
        );
        let low = run(&c, &[drained(200)]);
        assert_eq!(
            (state(&low), low.base.purchases.fed.shut),
            ((200, Some(3)), 1)
        );
    }

    /// Its Magic is written down nowhere: it comes with the infection.
    #[test]
    fn rf_p141_magic_by_nature_is_shut_too() {
        let mut c = infected(1);
        c.attributes.magic = None;
        c.purchases.special_start = None;
        c.qualities = vec![crate::model::qualities::Quality {
            id: "q".to_string(),
            name: "Thirst".to_string(),
            data: Some(serde_json::json!({"bonus": {
                "enableattribute": {"name": "MAG"}, "enabletab": {"name": "critter"}
            }})),
            ..Default::default()
        }];
        assert_eq!(state(&run(&c, &[])), (600, Some(1)));
        let starved = run(&c, &[drained(0)]);
        assert_eq!(state(&starved), (0, Some(0)));
        assert_eq!(of(&starved).unwrap().shut, 1);
        let fed_again = run(&c, &[drained(0), drained(100)]);
        assert_eq!(of(&fed_again).unwrap().reconnect, Some(1));
    }

    #[test]
    fn all_of_it_can_be_taken_back() {
        let c = infected(5);
        let lost = LedgerEvent::EssenceLost {
            amount: 100,
            reason: String::new(),
        };
        let boost = fed(FeedStep::Boosted {
            attribute: "STR".to_string(),
        });
        let mut events = vec![drained(300), drained(600)];
        let before = run(&c, &events);
        let steps = [
            drained(100),
            lost,
            boost,
            fed(FeedStep::BoostsOver),
            fed(FeedStep::Reconnected { karma: 4 }),
        ];
        for step in steps {
            events.push(step);
            assert_ne!(run(&c, &events).base.purchases.fed, Fed::default());
            events.push(LedgerEvent::Undone {
                position: events.len() - 1,
                what: String::new(),
            });
            let after = run(&c, &events);
            assert_eq!(after.base.purchases.fed, before.base.purchases.fed);
            assert_eq!(state(&after), state(&before));
            assert_eq!(after.total_karma_spent, 0);
        }
    }
}
