//! The Infected who live on the Essence of others. It comes and goes, and Magic follows it (SR5:
//! core p. 396-397 and 401, Run Faster p. 139-141. SR4: core p. 294-295 and 298, Runner's
//! Companion p. 77 and 81, Running Wild p. 67-68). All amounts of Essence are in hundredths.
//!
//! SR5 only puts Magic out of reach, and has ways to it. In SR4 it is lost, and raised again as
//! usual. SR6 has its own rules, in `sr6_arts::infected`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::critter::POWER;
use super::effects::{Effect, EffectKind};
use super::essence;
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

/// The most Essence can add to an attribute (SR5 core p. 397). SR4 has no such limit.
const MOST_BOOST: u8 = 4;
/// Points of Essence that SR4 takes for each point of an attribute. Half of them come back.
const SR4_BOOST: i32 = 2;
/// Natural maximum of Essence.
const NATURAL: i32 = 600;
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
    /// Attributes with Essence in them, by code. They last for 12 hours. SR5 has taken the
    /// Essence for them already, SR4 takes it when they end.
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
    /// Points of Essence for each.
    pub boost_cost: i32,
    /// Only one attribute can be boosted at a time.
    pub one_boost: bool,
    /// Lost Magic can be reached again. Else it has to be raised as usual.
    pub reconnects: bool,
    /// How many of them until a point of Essence goes.
    pub months: i32,
    /// How long it lives without any Essence.
    pub days: i32,
}

pub fn drains(base: &CharacterBase) -> bool {
    let power = |name: &str| {
        let mut all = base.items.iter();
        all.any(|i| i.kind == POWER && i.name == name)
    };
    base.edition != Edition::SR6 && power("Essence Drain") && power("Essence Loss")
}

fn normal(base: &CharacterBase) -> i32 {
    base.essence().essence.0
}

/// Essence with what was drained and lost.
pub fn essence(base: &CharacterBase) -> i32 {
    normal(base) + base.purchases.fed.essence
}

/// How many times its natural maximum it can hold, and how many months a point lasts. (Run Faster
/// p. 139-140, Running Wild p. 67-68, Runner's Companion p. 81)
fn kind(base: &CharacterBase) -> (i32, i32) {
    let is = |kind: &str| {
        let mut qualities = base.qualities.iter();
        base.metatype.to_string().contains(kind) || qualities.any(|q| q.name.contains(kind))
    };
    match base.edition {
        _ if is("Mutaqua") => (3, 2),
        Edition::SR4 if is("Nosferatu") => (3, 6),
        _ if is("Nosferatu") => (3, 4),
        _ => (2, 1),
    }
}

/// As many times the natural maximum, less what is gone for good (SR5 core p. 397, Run Faster
/// p. 141, Runner's Companion p. 77). What the infection took isn't.
fn most(base: &CharacterBase) -> i32 {
    let gone = base.attributes.essence + essence::by_nature(base) - normal(base);
    kind(base).0 * NATURAL - gone
}

/// Magic without what can't be reached. For many of them it only comes with the infection.
fn own_magic(base: &CharacterBase) -> u8 {
    let base = &*natural_magic::filled(base);
    let value = base.attributes.magic.unwrap_or(0);
    let grades = base.purchases.initiations.len();
    let loss = base.essence().magic_loss;
    if base.edition == Edition::SR4 {
        let usual = || value.saturating_sub(loss);
        return base.rules().after_loss(value, grades, loss, usual);
    }
    let build = base.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR5));
    let start = special_start(base, &build).unwrap_or(value);
    let usual = || special_after_loss(value, start, loss);
    base.rules().after_loss(value, grades, loss, usual)
}

/// Essence and the grade of initiation.
fn most_magic(base: &CharacterBase) -> i32 {
    essence(base).max(0) / POINT + base.purchases.initiations.len() as i32
}

/// The highest value that Magic can be raised to now, written as it is without what is lost or out
/// of reach. None: it isn't about Essence.
pub fn highest_magic(base: &CharacterBase) -> Option<i32> {
    let written = i32::from(natural_magic::filled(base).attributes.magic?);
    let reached = i32::from(own_magic(base).saturating_sub(base.purchases.fed.shut));
    drains(base).then(|| most_magic(base) + written - reached)
}

/// Magic above the maximum can't be reached from now on. In SR4 it is lost.
pub fn settle(base: &mut CharacterBase) {
    if base.purchases.fed == Fed::default() || !drains(base) {
        return;
    }
    if base.edition == Edition::SR4 {
        // A house rule can keep the first points from counting, so it is asked after each.
        while i32::from(own_magic(base)) > most_magic(base) {
            let now = natural_magic::filled(base).attributes.magic;
            base.attributes.magic = now.map(|m| m.saturating_sub(1));
        }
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
    (base.edition != Edition::SR4 && shut > 0 && next <= most_magic(base)).then_some(next)
}

/// The karma it takes.
pub fn step(base: &mut CharacterBase, step: &FeedStep) -> Result<i32, Said> {
    if !drains(base) {
        return Err(only_infected());
    }
    let sr4 = base.edition == Edition::SR4;
    match step {
        FeedStep::Boosted { attribute } => {
            if !BOOSTED.contains(&attribute.as_str()) {
                return Err(say!(
                    "Essence can't raise {name}",
                    name = attribute.as_str()
                ));
            }
            let now = essence(base);
            if now < POINT {
                return Err(say!("There isn't a point of Essence left"));
            }
            let fed = &mut base.purchases.fed;
            if sr4 && fed.boosts.keys().any(|other| other != attribute) {
                return Err(say!("Only one attribute can be boosted at a time"));
            }
            let has = fed.boosts.get(attribute).copied().unwrap_or(0);
            if sr4 && (i32::from(has) + 1) * SR4_BOOST * POINT > now {
                return Err(say!("A boost takes {n} points of Essence", n = SR4_BOOST));
            }
            let boost = fed.boosts.entry(attribute.clone()).or_default();
            if !sr4 && *boost >= MOST_BOOST {
                return Err(say!(
                    "{name} can't be boosted by more than {most}",
                    name = word(attribute),
                    most = i32::from(MOST_BOOST)
                ));
            }
            *boost += 1;
            if !sr4 {
                fed.essence -= POINT;
            }
            Ok(0)
        }
        FeedStep::BoostsOver => {
            let boosts = std::mem::take(&mut base.purchases.fed.boosts);
            if sr4 {
                let lost: i32 = boosts.values().map(|n| i32::from(*n) * POINT).sum();
                base.purchases.fed.essence -= lost.min(essence(base).max(0));
            }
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
    let sr4 = base.edition == Edition::SR4;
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
        most_boost: match sr4 {
            true => (essence(base).max(0) / (SR4_BOOST * POINT)) as u8,
            false => MOST_BOOST,
        },
        boost_cost: if sr4 { SR4_BOOST } else { 1 },
        one_boost: sr4,
        reconnects: !sr4,
        months: kind(base).1,
        days: i32::from(a.body) + i32::from(a.willpower),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::projection::project;
    use crate::model::magic::GradeStep;
    use crate::model::{attributes::Metatype, items::OwnedItem, rule_table::Rule};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules};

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

    /// As the quality of the game data does it: a point of Essence goes with the infection.
    fn sr4_infected(name: &str, magic: Option<u8>) -> CharacterBase {
        let mut c = infected(1);
        c.edition = Edition::SR4;
        c.attributes.magic = magic;
        c.purchases.special_start = None;
        c.qualities = vec![crate::model::qualities::Quality {
            id: "q".to_string(),
            name: name.to_string(),
            data: Some(serde_json::json!({"bonus": {
                "addattribute": {"name": "MAG", "min": "1", "max": "6", "aug": "6", "val": "1"},
                "enabletab": {"name": "critter"},
                "specificattribute": {"name": "ESS", "max": "-1", "val": "-1"}
            }})),
            ..Default::default()
        }];
        c
    }

    fn run4(c: &CharacterBase, events: &[LedgerEvent]) -> ComputedCharacter {
        let found = project(c, events, &SR4Rules);
        let bad = found.validation_errors.iter();
        let bad: Vec<_> = bad.filter(|e| e.field == "ledger").collect();
        assert!(bad.is_empty(), "{bad:?}");
        found
    }

    fn magic_to(from: u8, karma_cost: i32) -> LedgerEvent {
        LedgerEvent::AttributeImproved {
            attribute: "magic".to_string(),
            from,
            to: from + 1,
            karma_cost,
        }
    }

    fn raise_of_magic(c: &ComputedCharacter) -> crate::engine::learning::Raise {
        let all = crate::engine::learning::of(c, &[]).attributes;
        all.into_iter().find(|r| r.attribute == "MAG").unwrap()
    }

    #[test]
    fn rc_p77_essence_goes_from_six_to_twelve() {
        let c = sr4_infected("Thirst", None);
        let now = run4(&c, &[]);
        assert_eq!(state(&now), (500, Some(1)));
        let feeding = of(&now).unwrap();
        assert_eq!((feeding.normal, feeding.most), (500, 1200));
        assert!(check(&now, &drained(1200)).is_ok());
        assert!(check(&now, &drained(1201)).is_err());
        let lost = LedgerEvent::EssenceLost {
            amount: 100,
            reason: String::new(),
        };
        assert_eq!(of(&run4(&c, &[lost])).unwrap().most, 1100);
    }

    #[test]
    fn some_hold_three_times_as_much_and_lose_it_slower() {
        for (edition, name, most, months) in [
            (Edition::SR4, "Infected: Nosferatu", 1800, 6),
            (Edition::SR5, "Infected: Nosferatu", 1800, 4),
            (Edition::SR4, "Infected: Mutaqua", 1800, 2),
            (Edition::SR5, "Infected: Mutaqua", 1800, 2),
            (Edition::SR5, "Infected: Vampire (Human)", 1200, 1),
        ] {
            let feeding = match edition {
                Edition::SR4 => of(&run4(&sr4_infected(name, None), &[])),
                _ => {
                    let mut c = infected(1);
                    c.qualities = vec![crate::model::qualities::Quality {
                        name: name.to_string(),
                        ..Default::default()
                    }];
                    of(&run(&c, &[]))
                }
            };
            let feeding = feeding.unwrap();
            assert_eq!((feeding.most, feeding.months), (most, months), "{name}");
            // A critter is called that by its kind.
            let mut c = infected(1);
            c.edition = edition;
            c.metatype = Metatype::Other(name.trim_start_matches("Infected: ").to_string());
            assert_eq!(kind(&c), (most / 600, months), "{name}");
        }
    }

    #[test]
    fn rc_p77_magic_above_essence_is_lost_and_bought_again() {
        let c = sr4_infected("Thirst", Some(5));
        assert_eq!(state(&run4(&c, &[])), (500, Some(5)));
        let low = [drained(350)];
        assert_eq!(state(&run4(&c, &low)), (350, Some(3)));
        // No point beyond the normal gives any back, and no geas does.
        let full = run4(&c, &[drained(350), drained(1200)]);
        assert_eq!(state(&full), (1200, Some(3)));
        let feeding = of(&full).unwrap();
        assert_eq!((feeding.shut, feeding.reconnect), (0, None));
        for karma in [0, 4, 20] {
            assert!(check(&full, &fed(FeedStep::Reconnected { karma })).is_err());
        }
        // It costs what the new rating costs.
        let raise = raise_of_magic(&full);
        assert_eq!((raise.from, raise.karma), (3, 20));
        assert!(raise.blocked.is_empty(), "{:?}", raise.blocked);
        let back = run4(&c, &[drained(350), drained(1200), magic_to(3, 20)]);
        assert_eq!((state(&back).1, back.total_karma_spent), (Some(4), 20));
        // From nothing, for one whose Magic is only that of its nature.
        let c = sr4_infected("Thirst", None);
        let starved = run4(&c, &[drained(0)]);
        assert_eq!(state(&starved), (0, Some(0)));
        let fed_again = run4(&c, &[drained(0), drained(100)]);
        let raise = raise_of_magic(&fed_again);
        assert_eq!(
            (state(&fed_again).1, raise.from, raise.karma),
            (Some(0), 0, 5)
        );
        assert!(raise.blocked.is_empty(), "{:?}", raise.blocked);
        let back = run4(&c, &[drained(0), drained(100), magic_to(0, 5)]);
        assert_eq!(state(&back), (100, Some(1)));
    }

    #[test]
    fn sr4_magic_lost_to_augmentations_is_not_taken_a_second_time() {
        let mut c = sr4_infected("Thirst", Some(5));
        c.essence_hole = 100;
        assert_eq!(state(&run4(&c, &[])), (400, Some(4)));
        assert_eq!(state(&run4(&c, &[drained(600)])), (600, Some(4)));
        assert_eq!(state(&run4(&c, &[drained(200)])), (200, Some(2)));
    }

    /// With the house rule that lost Essence only lowers the maximum.
    #[test]
    fn sr4_magic_falls_at_once_when_losses_only_lower_the_maximum() {
        let mut c = sr4_infected("Thirst", Some(6));
        c.essence_hole = 200;
        let mut build = BuildSettings::standard(Edition::SR4);
        build.house.rules.insert(Rule::LossLowersMaximum, 1);
        c.build = Some(build);
        assert_eq!(state(&run4(&c, &[])), (300, Some(4)));
        let mut events = vec![drained(200)];
        assert_eq!(state(&run4(&c, &events)).1, Some(2));
        // Nothing that has nothing to do with it lowers it any further.
        for _ in 0..3 {
            events.push(drained(300));
            assert_eq!(state(&run4(&c, &events)).1, Some(2));
        }
    }

    #[test]
    fn sr4a_p295_two_points_boost_one_attribute_and_one_comes_back() {
        let c = sr4_infected("Thirst", Some(5));
        let boost = |code: &str| {
            fed(FeedStep::Boosted {
                attribute: code.to_string(),
            })
        };
        let plain = run4(&c, &[]);
        let strength = |c: &ComputedCharacter| c.computed_attributes.strength;
        let two = run4(&c, &[drained(900), boost("STR"), boost("STR")]);
        assert_eq!(strength(&two), strength(&plain) + 2);
        // The points are used, not lost, until the boost wears off.
        assert_eq!(state(&two), (900, Some(5)));
        assert!(check(&two, &boost("AGI")).is_err(), "only one attribute");
        assert!(check(&two, &boost("STR")).is_ok());
        let five = run4(&c, &[drained(500), boost("STR"), boost("STR")]);
        assert!(check(&five, &boost("STR")).is_err(), "six points of five");
        let over = run4(
            &c,
            &[
                drained(900),
                boost("STR"),
                boost("STR"),
                fed(FeedStep::BoostsOver),
            ],
        );
        assert_eq!((strength(&over), state(&over).0), (strength(&plain), 700));
        // Magic goes beyond what Essence allows, and falls with what is lost.
        let magic = run4(&c, &[boost("MAG"), boost("MAG")]);
        assert_eq!(state(&magic), (500, Some(7)));
        let after = run4(&c, &[boost("MAG"), boost("MAG"), fed(FeedStep::BoostsOver)]);
        assert_eq!(state(&after), (300, Some(3)));
    }

    /// What Essence doesn't carry would be lost at once.
    #[test]
    fn magic_can_be_raised_as_far_as_essence_goes() {
        let blocked = |c: &ComputedCharacter| !raise_of_magic(c).blocked.is_empty();
        let four = sr4_infected("Thirst", Some(3));
        assert!(!blocked(&run4(&four, &[])));
        assert!(blocked(&run4(&four, &[drained(350)])));
        let five = infected(3);
        assert!(!blocked(&run(&five, &[])));
        assert!(blocked(&run(&five, &[drained(350)])));
        // Drinking lifts it above six.
        let six = infected(6);
        assert!(blocked(&run(&six, &[])));
        assert!(!blocked(&run(&six, &[drained(700)])));
        // Implants have taken theirs already.
        let mut c = infected(6);
        c.essence_hole = 100;
        c.purchases.special_start = Some(6);
        assert!(blocked(&run(&c, &[])));
    }

    #[test]
    fn sr4_all_of_it_can_be_taken_back() {
        let c = sr4_infected("Thirst", None);
        let mut events = vec![drained(700)];
        let before = run4(&c, &events);
        let boost = fed(FeedStep::Boosted {
            attribute: "MAG".to_string(),
        });
        for step in [drained(0), boost, fed(FeedStep::BoostsOver)] {
            events.push(step);
            run4(&c, &events);
            events.push(LedgerEvent::Undone {
                position: events.len() - 1,
                what: String::new(),
            });
            let after = run4(&c, &events);
            assert_eq!(after.base.purchases.fed, before.base.purchases.fed);
            assert_eq!(state(&after), state(&before));
        }
    }
}
