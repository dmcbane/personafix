//! SR6: tests against addiction, by an optional rule (Companion p. 154). Without it the
//! gamemaster decides, and nothing is counted.

use super::drugs;
use super::habits::{Habit, HabitSheet, HabitStep, Substance, unknown};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    items,
    qualities::Quality,
    rule_table::Rule,
    said::Said,
};
use crate::say;

/// What the game data calls it, without what it is about.
pub const ADDICTION: &str = "Addiction";
/// Core rulebook p. 74
const WORST: u8 = 6;
/// Karma for a level.
const LEVEL: i32 = 4;
/// Four dice are a hit when nobody rolls (core rulebook p. 36).
const BOUGHT: i32 = 4;

fn own<'a>(base: &'a CharacterBase, habit: &Habit) -> Option<&'a Quality> {
    let mut all = base.qualities.iter().filter(|q| q.name == ADDICTION);
    all.find(|q| match habit.quality.is_empty() {
        true => q.choice.eq_ignore_ascii_case(&habit.substance.name),
        false => q.id == habit.quality,
    })
}

/// Two weeks are this one and the last. Without a calendar everything is recent.
fn recent(then: Option<i32>, now: Option<i32>) -> bool {
    then.zip(now).is_none_or(|(then, now)| now - then < 2)
}

fn used(base: &mut CharacterBase, substance: Substance, now: Option<i32>) {
    let habits = &mut base.purchases.habits;
    let at = habits
        .iter()
        .position(|h| h.substance.name == substance.name);
    let at = at.unwrap_or_else(|| {
        habits.push(Habit::default());
        habits.len() - 1
    });
    let habit = &mut habits[at];
    habit.doses.retain(|then| recent(*then, now));
    habit.doses.push(now);
    habit.due |= habit.doses.len() > 1;
    habit.last = now;
    habit.substance = substance;
}

pub fn taking(base: &mut CharacterBase, item_id: &str, now: Option<i32>) {
    if !base.rules().on(Rule::AddictionTests) {
        return;
    }
    let item = items::find(&base.items, item_id).filter(|i| !i.active);
    let item = item.filter(|i| drugs::is_drug(i) && i.field("category") != "Toxins");
    let power = item.and_then(|i| Some((i, u8::try_from(i.data["power"].as_u64()?).ok()?)));
    if let Some((item, rating)) = power {
        let substance = Substance {
            name: item.name.clone(),
            rating,
            ..Default::default()
        };
        used(base, substance, now);
    }
}

pub fn step(base: &mut CharacterBase, step: &HabitStep, now: Option<i32>) -> Result<(), Said> {
    if !base.rules().on(Rule::AddictionTests) {
        return Err(say!("The house rules don't have tests against addiction"));
    }
    let find = |base: &CharacterBase, name: &str| {
        let mut all = base.purchases.habits.iter();
        let at = all.position(|h| h.substance.name == name);
        at.ok_or_else(|| unknown(name))
    };
    match step {
        HabitStep::Used { substance } if substance.name.trim().is_empty() => {
            return Err(say!("Name what it is"));
        }
        HabitStep::Used { substance } => used(base, substance.clone(), now),
        HabitStep::Dropped { substance } => {
            let at = find(base, substance)?;
            base.purchases.habits.remove(at);
        }
        HabitStep::Tested {
            substance,
            failed,
            quality,
            ..
        } => {
            let at = find(base, &substance.name)?;
            if *failed {
                hooked(base, at, quality.as_deref())?;
            }
            let habit = &mut base.purchases.habits[at];
            habit.tests.retain(|then| recent(*then, now));
            habit.tests.push(now);
            habit.due = false;
        }
        HabitStep::Eased {
            substance,
            karma_cost,
        } => {
            let at = find(base, substance)?;
            let id = own(base, &base.purchases.habits[at]).map(|q| q.id.clone());
            let id = id.ok_or_else(|| say!("There is no addiction to {name}", name = substance))?;
            let place = base.qualities.iter().position(|q| q.id == id);
            // It was found above.
            let place = place.ok_or_else(|| unknown(substance))?;
            let quality = &mut base.qualities[place];
            let level = quality.level.max(1);
            // One level, or all of them at once after twice the days.
            if *karma_cost == LEVEL * i32::from(level) {
                base.qualities.remove(place);
            } else if *karma_cost == LEVEL {
                at_level(quality, level - 1);
            } else {
                return Err(say!("A level less costs {karma} karma", karma = LEVEL));
            }
        }
        // The quality has a switch of its own for withdrawal.
        HabitStep::Withdrawal { .. }
        | HabitStep::StayedClean { .. }
        | HabitStep::Belongs { .. } => {
            return Err(say!("That belongs to SR4 and SR5"));
        }
    }
    Ok(())
}

/// Its price goes with the level.
fn at_level(quality: &mut Quality, level: u8) {
    let each = quality.cost / i32::from(quality.level.max(1));
    quality.level = level;
    quality.cost = each * i32::from(level);
}

fn hooked(base: &mut CharacterBase, at: usize, new: Option<&Quality>) -> Result<(), Said> {
    let habit = &base.purchases.habits[at];
    if let Some(id) = own(base, habit).map(|q| q.id.clone()) {
        let mut mine = base.qualities.iter_mut();
        if let Some(quality) = mine.find(|q| q.id == id) {
            at_level(quality, (quality.level.max(1) + 1).min(WORST));
        }
        return Ok(());
    }
    let new = new.filter(|q| q.name == ADDICTION && q.level == 1);
    let new = new.filter(|q| q.choice == habit.substance.name);
    let new = new.filter(|q| base.qualities.iter().all(|other| other.id != q.id));
    let new = new.ok_or_else(|| {
        say!(
            "A failed test brings {name}",
            name = crate::model::said::name("qualities/qualities", ADDICTION)
        )
    })?;
    base.qualities.push(new.clone());
    Ok(())
}

pub fn of(c: &ComputedCharacter, now: Option<i32>) -> Vec<HabitSheet> {
    let base = &c.base;
    if !base.rules().on(Rule::AddictionTests) {
        return vec![];
    }
    let a = &c.computed_attributes;
    let one = |habit: &Habit| {
        let quality = own(base, habit);
        let level = quality.map_or(0, |q| q.level);
        let power = i32::from(habit.substance.rating);
        let tests = habit.tests.iter().filter(|then| recent(**then, now));
        HabitSheet {
            substance: habit.substance.clone(),
            quality: quality.map(|q| q.id.clone()).unwrap_or_default(),
            worse: match level < WORST {
                true => ADDICTION.to_string(),
                false => String::new(),
            },
            due_in: habit.due.then_some(0),
            threshold: (power + tests.count() as i32) / BOUGHT,
            dice: Some(i32::from(a.body) + i32::from(a.willpower)),
            days: quality.map(|_| (power * 2, power)),
            ..Default::default()
        }
    };
    base.purchases.habits.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{sr6_learning, sr6_table};
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::{items::OwnedItem, people::Week};
    use crate::rules::sr6::SR6Rules;
    use serde_json::{Value, json};

    fn event(kind: &str, data: Value) -> LedgerEvent {
        serde_json::from_value(json!({kind: data})).unwrap()
    }

    fn week(week: u8) -> LedgerEvent {
        LedgerEvent::WeekSaved {
            week: Week {
                year: 2085,
                week,
                notes: String::new(),
            },
        }
    }

    fn active(on: bool) -> LedgerEvent {
        event(
            "ItemChanged",
            json!({"item_id": "fizz", "item_name": "Fizz", "change": {"active": on}, "nuyen": 0, "karma": 0}),
        )
    }

    fn habit(step: HabitStep) -> LedgerEvent {
        LedgerEvent::Habit { step }
    }

    fn fizz() -> Substance {
        Substance {
            name: "Fizz".to_string(),
            rating: 7,
            ..Default::default()
        }
    }

    fn tested(failed: bool, quality: Option<Quality>) -> LedgerEvent {
        habit(HabitStep::Tested {
            substance: fizz(),
            failed,
            quality: quality.map(Box::new),
            attribute: String::new(),
        })
    }

    fn hook() -> Quality {
        let mut quality = sr6_table::sample().qualities[0].clone();
        (quality.id, quality.name) = ("hook".to_string(), ADDICTION.to_string());
        (quality.level, quality.cost, quality.choice) = (1, -3, "Fizz".to_string());
        quality
    }

    fn someone(rule: bool) -> CharacterBase {
        let mut base = sr6_table::sample();
        let item: OwnedItem = serde_json::from_value(json!({"id": "fizz", "kind": "drugs/drugs",
            "name": "Fizz", "rating": 0, "quantity": 9.0, "children": [],
            "data": {"category": "Drugs", "power": 7}}))
        .unwrap();
        base.items = vec![item];
        if rule {
            let build = base.build.as_mut().unwrap();
            build.house.rules.insert(Rule::AddictionTests, 1);
        }
        base
    }

    fn now(events: &[LedgerEvent]) -> ComputedCharacter {
        project(&someone(true), events, &SR6Rules)
    }

    #[test]
    fn swc_p154_the_second_dose_in_two_weeks_asks_for_a_test() {
        let due = |events: &[LedgerEvent]| now(events).people.habits[0].due_in;
        let dose = [active(true), active(false)];
        let first = [&[week(1)][..], &dose].concat();
        assert_eq!(due(&first), None);
        assert_eq!(due(&[&first[..], &[week(2)], &dose].concat()), Some(0));
        assert_eq!(due(&[&first[..], &[week(3)], &dose].concat()), None);
        // Without a calendar nobody knows how long it was.
        assert_eq!(due(&[&dose[..], &dose].concat()), Some(0));
        // And without the rule nothing is counted.
        let c = project(&someone(false), &[&dose[..], &dose].concat(), &SR6Rules);
        assert!(c.people.habits.is_empty());
    }

    #[test]
    fn each_test_makes_the_next_harder_for_two_weeks() {
        let hits = |events: &[LedgerEvent]| now(events).people.habits[0].threshold;
        let start = [week(1), active(true)];
        assert_eq!(hits(&start), 1);
        let more = [&start[..], &[tested(false, None)]].concat();
        assert_eq!(hits(&more), 2);
        assert_eq!(hits(&[&more[..], &[week(3)]].concat()), 1);
        let c = now(&start);
        // Body 6 and Willpower 1.
        assert_eq!(c.people.habits[0].dice, Some(7));
    }

    #[test]
    fn a_failed_test_hooks_and_then_makes_it_worse() {
        let start = [active(true), active(false), active(true)];
        let level = |more: &[LedgerEvent]| {
            let c = now(&[&start[..], more].concat());
            let quality = c.base.qualities.iter().find(|q| q.name == ADDICTION);
            quality.map(|q| (q.level, q.cost))
        };
        assert_eq!(level(&[tested(true, None)]), None);
        assert_eq!(level(&[tested(true, Some(hook()))]), Some((1, -3)));
        let twice = [tested(true, Some(hook())), tested(true, None)];
        assert_eq!(level(&twice), Some((2, -6)));
        let worst = [&twice[..], &vec![tested(true, None); 6]].concat();
        assert_eq!(level(&worst), Some((6, -18)));
        let eased = |karma_cost| {
            habit(HabitStep::Eased {
                substance: "Fizz".to_string(),
                karma_cost,
            })
        };
        let c = now(&[&start[..], &twice, &[eased(4)]].concat());
        assert_eq!(
            (c.total_karma_spent, c.people.habits[0].days),
            (4, Some((14, 7)))
        );
        assert_eq!(level(&[&twice[..], &[eased(4)]].concat()), Some((1, -3)));
        assert_eq!(level(&[&twice[..], &[eased(4), eased(4)]].concat()), None);
        assert_eq!(level(&[&twice[..], &[eased(1)]].concat()), Some((2, -6)));
        // All of it at once.
        let c = now(&[&start[..], &twice, &[eased(8)]].concat());
        assert_eq!(c.total_karma_spent, 8);
        assert!(c.base.qualities.iter().all(|q| q.name != ADDICTION));
    }

    #[test]
    fn the_career_allows_what_the_rule_does() {
        let used = habit(HabitStep::Used { substance: fizz() });
        let eased = habit(HabitStep::Eased {
            substance: "Fizz".to_string(),
            karma_cost: 4,
        });
        let mut base = someone(true);
        base.qualities = vec![hook()];
        let poor = project(&base, std::slice::from_ref(&used), &SR6Rules);
        assert_eq!(sr6_learning::check(&poor, &used), Ok(()));
        assert!(sr6_learning::check(&poor, &eased).is_err());
        let earned = event("KarmaReceived", json!({"amount": 4, "reason": ""}));
        let rich = project(&base, &[used.clone(), earned], &SR6Rules);
        assert_eq!(sr6_learning::check(&rich, &eased), Ok(()));
        let without = project(&someone(false), &[], &SR6Rules);
        assert!(sr6_learning::check(&without, &used).is_err());
    }
}
