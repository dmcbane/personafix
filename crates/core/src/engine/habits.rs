//! Substance abuse in play: when an Addiction Test is due, what failing it does, and withdrawal.
//! SR5 core p. 77-78 and 414-415; SR4A p. 93 and 256-257, where the gamemaster says when.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::drugs;
use super::effects::{Effect, EffectKind};
use super::sr6_habits;
use crate::ledger::events::{ItemChange, LedgerEvent};
use crate::model::said::Said;
use crate::model::{
    attributes::RacialLimits,
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::{self, OwnedItem},
    qualities::Quality,
};
use crate::say;

const PHYSICAL: [&str; 4] = ["BOD", "AGI", "REA", "STR"];
const MENTAL: [&str; 4] = ["WIL", "LOG", "INT", "CHA"];
/// From bad to worst.
const LEVELS: [&str; 4] = [
    "Addiction (Mild)",
    "Addiction (Moderate)",
    "Addiction (Severe)",
    "Addiction (Burnout)",
];

/// Something one can get hooked on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Substance {
    pub name: String,
    /// SR5: the higher it is, the sooner a test is due. SR4 has none.
    pub rating: u8,
    pub threshold: u8,
    /// Which tests it takes. Neither: nobody said yet.
    pub physical: bool,
    pub mental: bool,
}

/// What became of one of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Habit {
    pub substance: Substance,
    /// The week the clock started in, and that of the last use. None: there was no calendar.
    pub first: Option<i32>,
    pub last: Option<i32>,
    /// SR5: the week from which it has been clean: the last use, or a failed test after that.
    pub clean: Option<i32>,
    /// SR5: clean for long enough, and passed the test. The addiction can be bought off.
    pub beaten: bool,
    pub withdrawal: bool,
    /// The addiction it belongs to, if that goes by another name. Empty: by its own.
    pub quality: String,
    /// SR6: the weeks of the doses and tests that still count. None: there was no calendar.
    pub doses: Vec<Option<i32>>,
    pub tests: Vec<Option<i32>>,
    /// SR6: a dose came soon after another, and nobody rolled for it yet.
    pub due: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum HabitStep {
    /// Used something that isn't a drug one takes from the list.
    Used { substance: Substance },
    /// It isn't followed any longer.
    Dropped { substance: String },
    /// An Addiction Test. A failed one brings the addiction, or the next level of it.
    Tested {
        substance: Substance,
        failed: bool,
        quality: Option<Box<Quality>>,
        /// At the worst level there is: the attribute that pays, by code. Else empty.
        #[serde(default)]
        attribute: String,
    },
    /// A craving that wasn't resisted, or one that was satisfied.
    Withdrawal { substance: String, on: bool },
    /// SR5: the test after weeks without. A failed one starts them anew.
    StayedClean { substance: String, failed: bool },
    /// SR6: karma for one level less, or for all of them, after days without.
    Eased { substance: String, karma_cost: i32 },
    /// Which addiction it belongs to, by the quality's id.
    Belongs { substance: String, quality: String },
}

/// One of them as it is now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HabitSheet {
    pub substance: Substance,
    /// The id of the addiction. Empty: not addicted.
    pub quality: String,
    /// The next one that a failed test brings. Empty: it can't get worse, and costs an attribute.
    pub worse: String,
    /// SR5: weeks until a test is due, 0 or less if it is. None: no calendar, or SR4.
    pub due_in: Option<i32>,
    /// It falls for each week without.
    pub threshold: i32,
    /// Dice for resisting a craving, by how bad the addiction is.
    pub craving: i32,
    /// SR5: weeks from one craving to the next. 0: they come every day.
    pub every: Option<i32>,
    pub withdrawal: bool,
    /// Dice withdrawal takes, or would.
    pub penalty: i32,
    /// SR5: weeks to go until a test allows buying it off, 0 or less if it does.
    pub clean_in: Option<i32>,
    /// SR5: that test was passed.
    pub beaten: bool,
    /// SR5, at the worst level: which attribute a failed test takes. Both: a coin says.
    pub pays: Vec<String>,
    /// SR6: dice against addiction.
    pub dice: Option<i32>,
    /// SR6: days without to be rid of it, and for one level less.
    pub days: Option<(i32, i32)>,
}

fn level(quality: &Quality) -> Option<usize> {
    LEVELS.iter().position(|l| *l == quality.name)
}

fn addiction<'a>(base: &'a CharacterBase, habit: &Habit) -> Option<&'a Quality> {
    let mut all = base.qualities.iter().filter(|q| level(q).is_some());
    all.find(|q| match habit.quality.is_empty() {
        true => q.choice.eq_ignore_ascii_case(&habit.substance.name),
        false => q.id == habit.quality,
    })
}

/// SR4, by an optional rule: doses it takes at once to do what one did (Arsenal p. 73).
pub(super) fn tolerance(base: &CharacterBase, drug: &str) -> Option<usize> {
    let mut all = base.qualities.iter();
    let worst = all.find_map(|q| level(q).filter(|_| q.choice.eq_ignore_ascii_case(drug)));
    worst.map(|level| level + 2)
}

/// What a drug says of itself, with a threshold of 0 if nobody did. None: it isn't one that can hook anybody.
fn substance(item: &OwnedItem, edition: Edition) -> Option<Substance> {
    let text = |field: &str| match &item.data[field] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    };
    if !drugs::is_drug(item) || text("category") == "Toxins" {
        return None;
    }
    let kind = text("addictiontype");
    let threshold: u8 = text("threshold").parse().unwrap_or(0);
    // In SR4 the gamemaster says what the data doesn't.
    if threshold == 0 && edition != Edition::SR4 {
        return None;
    }
    Some(Substance {
        name: item.name.clone(),
        rating: text("rating").parse().unwrap_or(0),
        threshold,
        physical: matches!(kind.as_str(), "Physiological" | "Both"),
        mental: matches!(kind.as_str(), "Psychological" | "Both"),
    })
}

/// Weeks as they follow each other, from year and week.
pub fn week((year, week): (i32, u8)) -> i32 {
    year.saturating_mul(52).saturating_add(week.into())
}

/// The threshold falls by one for each week without (p. 414).
fn threshold(habit: &Habit, now: Option<i32>) -> i32 {
    let without = now.zip(habit.last).map_or(0, |(now, last)| now - last);
    i32::from(habit.substance.threshold) - without.max(0)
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
    // Off the hook: it starts anew.
    if habit.first.is_none() || threshold(habit, now) <= 0 {
        habit.first = now;
    }
    habit.last = now;
    habit.clean = now;
    habit.beaten = false;
    habit.withdrawal = false;
    habit.substance = substance;
}

/// An item is about to change: taking a drug is using it.
pub fn taking(base: &mut CharacterBase, item_id: &str, change: &ItemChange, now: Option<i32>) {
    let another = change.doses.is_some();
    if change.active != Some(true) && !another {
        return;
    }
    if base.edition == Edition::SR6 {
        return sr6_habits::taking(base, item_id, now);
    }
    let item = items::find(&base.items, item_id).filter(|i| !i.active || another);
    if let Some(substance) = item.and_then(|i| substance(i, base.edition)) {
        used(base, substance, now);
    }
}

fn at_most(limits: &mut RacialLimits, code: &str) -> Option<&'static str> {
    let (range, name) = match code {
        "BOD" => (&mut limits.body, "body"),
        "WIL" => (&mut limits.willpower, "willpower"),
        _ => return None,
    };
    range.1 = range.1.saturating_sub(1);
    range.0 = range.0.min(range.1);
    Some(name)
}

/// Whichever of Body and Willpower is higher pays; of two that are the same, the one that fits.
fn pays(base: &CharacterBase, substance: &Substance) -> Vec<String> {
    let (body, will) = (base.attributes.body, base.attributes.willpower);
    let all: &[&str] = match body.cmp(&will) {
        std::cmp::Ordering::Greater => &["BOD"],
        std::cmp::Ordering::Less => &["WIL"],
        _ if substance.physical && !substance.mental => &["BOD"],
        _ if substance.mental && !substance.physical => &["WIL"],
        _ => &["BOD", "WIL"],
    };
    all.iter().map(|c| c.to_string()).collect()
}

pub(super) fn unknown(name: &str) -> Said {
    say!("{name} was never used", name)
}

pub fn step(base: &mut CharacterBase, step: &HabitStep, now: Option<i32>) -> Result<(), Said> {
    if base.edition == Edition::SR6 {
        return sr6_habits::step(base, step, now);
    }
    let find = |base: &CharacterBase, name: &str| {
        let mut all = base.purchases.habits.iter();
        all.position(|h| h.substance.name == name)
    };
    match step {
        HabitStep::Used { substance } => {
            if substance.name.trim().is_empty() {
                return Err(say!("Name what it is"));
            }
            used(base, substance.clone(), now);
        }
        HabitStep::Dropped { substance } => {
            let at = find(base, substance).ok_or_else(|| unknown(substance))?;
            base.purchases.habits.remove(at);
        }
        HabitStep::Withdrawal { substance, on } => {
            let at = find(base, substance).ok_or_else(|| unknown(substance))?;
            if *on && addiction(base, &base.purchases.habits[at]).is_none() {
                return Err(say!("There is no addiction to {name}", name = substance));
            }
            base.purchases.habits[at].withdrawal = *on;
        }
        HabitStep::StayedClean { substance, failed } => {
            let at = find(base, substance).ok_or_else(|| unknown(substance))?;
            if addiction(base, &base.purchases.habits[at]).is_none() {
                return Err(say!("There is no addiction to {name}", name = substance));
            }
            let habit = &mut base.purchases.habits[at];
            habit.beaten = !failed;
            if *failed {
                habit.clean = now;
            }
        }
        HabitStep::Eased { .. } => return Err(say!("That belongs to SR6")),
        HabitStep::Belongs { substance, quality } => {
            let at = find(base, substance).ok_or_else(|| unknown(substance))?;
            let mut all = base.qualities.iter();
            if !quality.is_empty() && !all.any(|q| q.id == *quality && level(q).is_some()) {
                return Err(say!("There is no addiction to {name}", name = substance));
            }
            base.purchases.habits[at].quality.clone_from(quality);
        }
        HabitStep::Tested {
            substance,
            failed,
            quality,
            attribute,
        } => tested(base, substance, *failed, quality.as_deref(), attribute, now)?,
    }
    Ok(())
}

fn tested(
    base: &mut CharacterBase,
    substance: &Substance,
    failed: bool,
    quality: Option<&Quality>,
    attribute: &str,
    now: Option<i32>,
) -> Result<(), Said> {
    let mut all = base.purchases.habits.iter();
    let at = all.position(|h| h.substance.name == substance.name);
    let at = at.ok_or_else(|| unknown(&substance.name))?;
    let old = addiction(base, &base.purchases.habits[at]).cloned();
    if failed {
        let next = old.as_ref().and_then(level).map_or(0, |l| l + 1);
        match (LEVELS.get(next), quality) {
            (Some(name), Some(new)) if new.name == *name => {
                let place = old.as_ref();
                let place = place.and_then(|o| base.qualities.iter().position(|q| q.id == o.id));
                match place {
                    // It stays the same addiction.
                    Some(place) => {
                        let old = &base.qualities[place];
                        base.qualities[place] = Quality {
                            id: old.id.clone(),
                            choice: old.choice.clone(),
                            ..new.clone()
                        };
                    }
                    None => {
                        base.purchases.habits[at].quality.clone_from(&new.id);
                        base.qualities.push(new.clone());
                    }
                }
            }
            (Some(name), _) => {
                return Err(say!(
                    "A failed test brings {name}",
                    name = crate::model::said::name("qualities/qualities", *name)
                ));
            }
            (None, _) => {
                // SR4 leaves it to the gamemaster what else there is to lose.
                if base.edition == Edition::SR5 {
                    if !pays(base, substance).iter().any(|c| c == attribute) {
                        return Err(say!("The higher of Body and Willpower falls"));
                    }
                    match attribute {
                        "BOD" => base.attributes.body = base.attributes.body.saturating_sub(1),
                        _ => {
                            base.attributes.willpower = base.attributes.willpower.saturating_sub(1)
                        }
                    }
                    if let Some(limits) = &mut base.racial_limits {
                        at_most(limits, attribute);
                    }
                }
            }
        }
    }
    let habit = &mut base.purchases.habits[at];
    habit.substance = substance.clone();
    // The weeks are counted anew after a test.
    habit.first = now;
    Ok(())
}

/// Whether the rules allow it. None: it is about something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    match event {
        LedgerEvent::Habit { step: taken } => {
            step(&mut c.base.clone(), taken, None)?;
            Ok(Some(match taken {
                HabitStep::Eased { karma_cost, .. } => *karma_cost,
                _ => 0,
            }))
        }
        _ => Ok(None),
    }
}

/// Dice that withdrawal takes from a test with these attributes. The worst one counts.
pub fn penalty(base: &CharacterBase, codes: &[&str]) -> i32 {
    if base.edition != Edition::SR5 {
        return 0;
    }
    let hit = |h: &&Habit| {
        (h.substance.physical && codes.iter().any(|c| PHYSICAL.contains(c)))
            || (h.substance.mental && codes.iter().any(|c| MENTAL.contains(c)))
    };
    let all = base.purchases.habits.iter().filter(|h| h.withdrawal);
    let all = all.filter(hit).filter_map(|h| level(addiction(base, h)?));
    all.map(taken).max().unwrap_or(0)
}

/// SR5: dice withdrawal takes at a level (p. 77-78).
fn taken(level: usize) -> i32 {
    [2, 4, 4, 6][level]
}

/// SR5: what a severe addiction does to social skills at all times (p. 78). The game data only
/// has it for the worst one.
pub fn effects(base: &CharacterBase) -> Vec<Effect> {
    let known = |q: &&Quality| {
        let bonus = q.data.as_ref().map(|d| &d["bonus"]["skillcategory"]);
        bonus.is_some_and(|b| !b.is_null())
    };
    let severe = base.qualities.iter().filter(|q| level(q) == Some(2));
    if base.edition != Edition::SR5
        || severe.clone().count() == 0
        || severe.clone().any(|q| known(&q))
    {
        return vec![];
    }
    let mut effect = Effect::new(EffectKind::SkillCategory, "Social Active", -2.0);
    effect.source = LEVELS[2].to_string();
    vec![effect]
}

pub fn of(c: &ComputedCharacter, now: Option<i32>) -> Vec<HabitSheet> {
    let base = &c.base;
    if base.edition == Edition::SR6 {
        return sr6_habits::of(c, now);
    }
    let sr5 = base.edition == Edition::SR5;
    let one = |habit: &Habit| {
        let quality = addiction(base, habit);
        let level = quality.and_then(level);
        let rating = i32::from(habit.substance.rating);
        let left = threshold(habit, now);
        // Off the hook until it is used again.
        let clock = habit.first.filter(|_| sr5 && left > 0 && rating > 0);
        let since = |week: Option<i32>| now.zip(week).map(|(now, then)| now - then);
        let next = level.map_or(0, |l| l + 1);
        HabitSheet {
            substance: habit.substance.clone(),
            quality: quality.map(|q| q.id.clone()).unwrap_or_default(),
            worse: LEVELS.get(next).map(|l| l.to_string()).unwrap_or_default(),
            due_in: since(clock).map(|weeks| (11 - rating).max(1) - (weeks + 1)),
            threshold: match sr5 {
                true => left.max(0),
                false => habit.substance.threshold.into(),
            },
            craving: level.map_or(0, |l| match sr5 {
                true => -taken(l),
                false => [-2, -4, -6, -6][l],
            }),
            every: level.filter(|_| sr5).map(|l| [4, 2, 1, 0][l]),
            withdrawal: habit.withdrawal,
            penalty: level.filter(|_| sr5).map_or(0, taken),
            clean_in: level
                .filter(|_| sr5)
                .and_then(|_| Some(rating - since(habit.clean)?)),
            beaten: habit.beaten && quality.is_some(),
            pays: match next >= LEVELS.len() && sr5 {
                true => pays(base, &habit.substance),
                false => vec![],
            },
            ..Default::default()
        }
    };
    base.purchases.habits.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::events::ItemChange;
    use crate::ledger::projection::project;
    use crate::model::people::Week;
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn glow(rating: u8, threshold: u8) -> OwnedItem {
        OwnedItem {
            id: "glow".to_string(),
            kind: drugs::DRUG.to_string(),
            name: "Glow".to_string(),
            quantity: 9.0,
            data: json!({"category": "Drugs", "addictiontype": "Physiological",
                "rating": rating.to_string(), "threshold": threshold.to_string()}),
            ..Default::default()
        }
    }

    fn with(edition: Edition, rating: u8, threshold: u8) -> CharacterBase {
        let mut c = base(edition);
        c.items = vec![glow(rating, threshold)];
        c
    }

    fn week_is(week: u8) -> LedgerEvent {
        LedgerEvent::WeekSaved {
            week: Week {
                year: 2085,
                week,
                notes: String::new(),
            },
        }
    }

    fn active(on: bool) -> LedgerEvent {
        LedgerEvent::ItemChanged {
            item_id: "glow".to_string(),
            item_name: "Glow".to_string(),
            change: Box::new(ItemChange {
                active: Some(on),
                ..Default::default()
            }),
            nuyen: 0,
            karma: 0,
        }
    }

    fn take(week: u8) -> Vec<LedgerEvent> {
        vec![week_is(week), active(true), active(false)]
    }

    fn quality(name: &str) -> Quality {
        Quality {
            id: "hooked".to_string(),
            name: name.to_string(),
            choice: "Glow".to_string(),
            ..Default::default()
        }
    }

    fn tested(failed: bool, brings: &str, attribute: &str) -> LedgerEvent {
        let physical = Substance {
            name: "Glow".to_string(),
            rating: 8,
            threshold: 3,
            physical: true,
            mental: false,
        };
        LedgerEvent::Habit {
            step: HabitStep::Tested {
                substance: physical,
                failed,
                quality: (!brings.is_empty()).then(|| Box::new(quality(brings))),
                attribute: attribute.to_string(),
            },
        }
    }

    fn withdrawal(on: bool) -> LedgerEvent {
        LedgerEvent::Habit {
            step: HabitStep::Withdrawal {
                substance: "Glow".to_string(),
                on,
            },
        }
    }

    fn run(c: &CharacterBase, events: &[LedgerEvent]) -> ComputedCharacter {
        let found = match c.edition {
            Edition::SR4 => project(c, events, &SR4Rules),
            _ => project(c, events, &SR5Rules),
        };
        let bad = found
            .validation_errors
            .iter()
            .filter(|e| e.field == "ledger");
        let bad: Vec<_> = bad.collect();
        assert!(bad.is_empty(), "{bad:?}");
        found
    }

    fn sheet(c: &CharacterBase, events: &[LedgerEvent]) -> HabitSheet {
        run(c, events).people.habits.remove(0)
    }

    #[test]
    fn sr5_p414_a_test_is_due_after_eleven_less_the_rating_weeks() {
        let c = with(Edition::SR5, 8, 3);
        let after = |weeks: &[u8], now: u8| {
            let mut events: Vec<_> = weeks.iter().flat_map(|w| take(*w)).collect();
            events.push(week_is(now));
            let one = sheet(&c, &events);
            (one.due_in, one.threshold)
        };
        assert_eq!(after(&[1], 1), (Some(2), 3));
        assert_eq!(after(&[1, 2], 2), (Some(1), 3));
        assert_eq!(after(&[1, 2, 3], 3), (Some(0), 3));
        // It keeps ticking through a week without, but gets easier.
        assert_eq!(after(&[1, 2], 3), (Some(0), 2));
        // Using it again brings the threshold back.
        assert_eq!(after(&[1, 3], 3), (Some(0), 3));
        // Three weeks without: off the hook, and the next use starts anew.
        assert_eq!(after(&[1], 4), (None, 0));
        assert_eq!(after(&[1, 4], 4), (Some(2), 3));
        // Weeks nobody wrote down count too.
        assert_eq!(after(&[1, 9], 9), (Some(2), 3));
    }

    #[test]
    fn sr5_p414_a_single_dose_can_be_enough() {
        let c = with(Edition::SR5, 9, 3);
        let one = sheet(&c, &[take(1), vec![week_is(2)]].concat());
        assert_eq!((one.due_in, one.threshold), (Some(0), 2));
        let c = with(Edition::SR5, 12, 3);
        assert_eq!(sheet(&c, &take(1)).due_in, Some(0));
    }

    #[test]
    fn only_what_can_hook_is_followed_and_only_with_a_calendar_by_week() {
        let c = with(Edition::SR5, 8, 3);
        let none = sheet(&c, &[active(true)]);
        assert_eq!((none.due_in, none.threshold), (None, 3));
        let mut toxin = with(Edition::SR5, 8, 3);
        toxin.items[0].data["category"] = json!("Toxins");
        assert!(run(&toxin, &take(1)).people.habits.is_empty());
        let mut focus = with(Edition::SR5, 8, 3);
        focus.items[0].kind = "gear/gears".to_string();
        focus.items[0].data["category"] = json!("Foci");
        assert!(run(&focus, &take(1)).people.habits.is_empty());
        assert!(
            run(&with(Edition::SR5, 0, 0), &take(1))
                .people
                .habits
                .is_empty()
        );
    }

    #[test]
    fn sr5_p414_a_failed_test_brings_the_addiction_and_then_worse() {
        let c = with(Edition::SR5, 8, 3);
        let mut events = take(1);
        events.push(tested(false, "", ""));
        let passed = run(&c, &events);
        assert!(passed.base.qualities.is_empty());
        assert_eq!(passed.people.habits[0].due_in, Some(2)); // counted anew
        events.push(tested(true, "Addiction (Mild)", ""));
        let mild = run(&c, &events);
        assert_eq!(mild.base.qualities[0].name, "Addiction (Mild)");
        assert_eq!((mild.total_karma_earned, mild.total_karma_spent), (0, 0));
        assert_eq!(mild.people.habits[0].worse, "Addiction (Moderate)");
        // Not two levels at once.
        let wrong = tested(true, "Addiction (Severe)", "");
        assert!(check(&mild, &wrong).is_err());
        events.push(tested(true, "Addiction (Moderate)", ""));
        let worse = run(&c, &events);
        assert_eq!(worse.base.qualities.len(), 1);
        assert_eq!(worse.base.qualities[0].name, "Addiction (Moderate)");
        // All in one step, so it can be taken back.
        events.push(LedgerEvent::Undone {
            position: events.len() - 1,
            what: String::new(),
        });
        assert_eq!(run(&c, &events).base.qualities[0].name, "Addiction (Mild)");
    }

    #[test]
    fn sr5_p414_at_the_worst_level_it_costs_body_or_willpower_and_its_maximum() {
        let mut c = with(Edition::SR5, 8, 3);
        c.attributes.body = 4;
        c.attributes.willpower = 3;
        c.racial_limits = SR5Rules.racial_limits(&c.metatype);
        c.qualities = vec![quality("Addiction (Burnout)")];
        let most = c.racial_limits.as_ref().unwrap().body.1;
        let now = run(&c, &take(1));
        assert_eq!(now.people.habits[0].pays, ["BOD"]);
        assert!(check(&now, &tested(true, "", "WIL")).is_err());
        let after = run(&c, &[take(1), vec![tested(true, "", "BOD")]].concat());
        assert_eq!(after.base.attributes.body, 3);
        assert_eq!(after.base.racial_limits.as_ref().unwrap().body.1, most - 1);
        // Now they are the same, and the drug is of the body.
        assert_eq!(after.people.habits[0].pays, ["BOD"]);
    }

    #[test]
    fn sr5_p77_withdrawal_takes_dice_until_the_next_dose() {
        let mut c = with(Edition::SR5, 8, 3);
        c.qualities = vec![quality("Addiction (Moderate)")];
        let mut events = take(1);
        assert_eq!(penalty(&run(&c, &events).base, &["BOD"]), 0);
        events.push(withdrawal(true));
        let base = run(&c, &events).base;
        assert_eq!(penalty(&base, &["BOD", "WIL"]), 4);
        assert_eq!(penalty(&base, &["LOG", "WIL"]), 0); // it is of the body
        assert_eq!(penalty(&base, &["MAG"]), 0);
        events.extend(take(2));
        assert_eq!(penalty(&run(&c, &events).base, &["BOD"]), 0);
        // Once from each test, on the sheet too.
        let rolls = |events: &[LedgerEvent]| {
            let pools = crate::engine::pools::of(&run(&c, events), &[]);
            let of = |name: &str| pools.tests.iter().find(|t| t.name == name).unwrap().value;
            [of("Lift and carry"), of("Memory")]
        };
        let hurt = [take(1), vec![withdrawal(true)]].concat();
        let (before, after) = (rolls(&take(1)), rolls(&hurt));
        assert_eq!([(before[0] - 4).max(0), before[1]], after);
        // Nobody is in withdrawal without an addiction.
        let clean = run(&with(Edition::SR5, 8, 3), &take(1));
        assert!(check(&clean, &withdrawal(true)).is_err());
    }

    /// The dice of everything that is made up elsewhere from a skill and an attribute.
    fn dice(c: &ComputedCharacter) -> Vec<(String, i32)> {
        use crate::engine::{actions, arms, matrix, pools, resonance, vehicles};
        let fact = |name: &str, attribute: &str| pools::SkillFacts {
            name: name.to_string(),
            attribute: attribute.to_string(),
            defaults: true,
            ..Default::default()
        };
        let mut c = c.clone();
        let facts = [
            fact("Automatics", "AGI"),
            fact("Gunnery", "AGI"),
            fact("Pilot Ground Craft", "REA"),
            fact("Hacking", "LOG"),
            fact("Software", "LOG"),
        ];
        c.pools = pools::of(&c, &facts);
        c.arms = arms::of(&c, &Default::default());
        let act = |name: &str, dice: &str| matrix::Action {
            name: name.to_string(),
            dice: dice.to_string(),
            ..Default::default()
        };
        let matrix = matrix::Facts {
            actions: vec![act("Hack", "{LOG} + {Hacking}"), act("Edit", "{Software}")],
            ..Default::default()
        };
        let matrix = matrix::of(&c, &matrix);
        let sneak = actions::Listed {
            name: "Climb".to_string(),
            kind: "Complex".to_string(),
            dice: "{STR} + {Automatics}".to_string(),
            ..Default::default()
        };
        let mut out = vec![("gun".to_string(), c.arms.weapons[0].pool.unwrap())];
        out.extend(matrix.pools.iter().map(|p| (p.name.clone(), p.dice)));
        let done = actions::of(&c, &[sneak]);
        out.push(("climb".to_string(), done[0].ways[0].dice));
        for v in vehicles::of(&c, &Default::default()) {
            let all = v
                .pools
                .iter()
                .filter_map(|p| Some((p.name.to_string(), p.dice?)));
            out.extend(all);
        }
        let forms = resonance::of(&c).forms;
        out.push(("form".to_string(), forms[0].pool.unwrap()));
        out
    }

    #[test]
    fn sr5_p77_withdrawal_reaches_what_is_rolled_with_the_attribute() {
        let thing = |kind: &str, name: &str, data: Value| OwnedItem {
            id: name.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            quantity: 1.0,
            equipped: true,
            data,
            ..Default::default()
        };
        let change = |physical: bool| {
            let mut c = with(Edition::SR5, 8, 3);
            let kind = if physical {
                "Physiological"
            } else {
                "Psychological"
            };
            c.items[0].data["addictiontype"] = json!(kind);
            let a = &mut c.attributes;
            (a.body, a.agility, a.reaction, a.strength) = (6, 6, 6, 6);
            (a.logic, a.intuition, a.resonance) = (6, 6, Some(6));
            c.qualities = vec![quality("Addiction (Moderate)")];
            let gun =
                json!({"category": "Assault Rifles", "type": "Ranged", "useskill": "Automatics"});
            c.items.push(thing("weapons/weapons", "Gun", gun));
            let car = json!({"category": "Cars", "handling": "4/3", "body": "9", "armor": "9"});
            c.items.push(thing("vehicles/vehicles", "Car", car));
            c.complex_forms = vec![
                serde_json::from_value(json!({
                    "id": "f", "name": "F", "target": "", "duration": "", "fading": "L",
                    "source": "", "page": ""
                }))
                .unwrap(),
            ];
            let before = dice(&run(&c, &take(1)));
            let after = dice(&run(&c, &[take(1), vec![withdrawal(true)]].concat()));
            let changed = before.into_iter().zip(after);
            changed
                .map(|((name, was), (_, is))| (name, is - was))
                .collect::<Vec<_>>()
        };
        for (physical, mental) in change(true).into_iter().zip(change(false)) {
            let expected = match physical.0.as_str() {
                "gun" | "climb" | "Pilot Ground Craft" => (-4, 0),
                "Hack" | "Edit" => (0, -4),
                "Defense, driving" => (-4, -4),
                "Resist damage" | "form" => (0, 0),
                other => panic!("{other}"),
            };
            assert_eq!((physical.1, mental.1), expected, "{}", physical.0);
        }
    }

    #[test]
    fn sr5_p415_clean_for_as_many_weeks_as_the_rating() {
        let mut c = with(Edition::SR5, 8, 3);
        c.qualities = vec![quality("Addiction (Mild)")];
        let after = |week: u8| {
            let events = [take(1), vec![week_is(week)]].concat();
            sheet(&c, &events).clean_in
        };
        assert_eq!((after(3), after(9)), (Some(6), Some(0)));
        // A failed test starts the weeks anew, and makes nothing worse. A passed one ends it.
        let stayed = |failed| LedgerEvent::Habit {
            step: HabitStep::StayedClean {
                substance: "Glow".to_string(),
                failed,
            },
        };
        let mut events = [take(1), vec![week_is(9), stayed(true)]].concat();
        let failed = run(&c, &events);
        assert_eq!(failed.people.habits[0].clean_in, Some(8));
        assert_eq!(failed.base.qualities[0].name, "Addiction (Mild)");
        assert!(!failed.people.habits[0].beaten);
        events.extend([week_is(17), stayed(false)]);
        assert!(sheet(&c, &events).beaten);
        events.extend(take(18));
        assert!(!sheet(&c, &events).beaten);
        let clean = run(&with(Edition::SR5, 8, 3), &take(1));
        assert!(check(&clean, &stayed(false)).is_err());
    }

    #[test]
    fn sr5_p78_severe_shows_at_all_times() {
        let mut c = with(Edition::SR5, 8, 3);
        assert_eq!(effects(&c), []);
        c.qualities = vec![quality("Addiction (Severe)")];
        assert_eq!(effects(&c)[0].value, -2.0);
        // Data that has it itself.
        let own = json!({"bonus": {"skillcategory": {"name": "Social Active", "bonus": "-2"}}});
        c.qualities[0].data = Some(own);
        assert_eq!(effects(&c), []);
    }

    #[test]
    fn an_addiction_by_another_name() {
        let mut c = with(Edition::SR5, 8, 3);
        c.qualities = vec![Quality {
            choice: "Party drugs".to_string(),
            ..quality("Addiction (Mild)")
        }];
        let mut events = take(1);
        assert_eq!(sheet(&c, &events).quality, "");
        events.push(LedgerEvent::Habit {
            step: HabitStep::Belongs {
                substance: "Glow".to_string(),
                quality: "hooked".to_string(),
            },
        });
        assert_eq!(sheet(&c, &events).quality, "hooked");
        events.push(tested(true, "Addiction (Moderate)", ""));
        let worse = run(&c, &events);
        assert_eq!(worse.base.qualities[0].choice, "Party drugs");
    }

    #[test]
    fn sr4_p256_the_gamemaster_says_when() {
        let mut c = with(Edition::SR4, 0, 2);
        c.qualities = vec![quality("Addiction (Severe)")];
        let one = sheet(&c, &[take(1), vec![week_is(20)]].concat());
        assert_eq!((one.due_in, one.threshold), (None, 2));
        assert_eq!((one.craving, one.penalty), (-6, 0));
        // A drug whose threshold nobody wrote down.
        let mut open = with(Edition::SR4, 0, 0);
        open.items[0].data = json!({"category": "Drugs"});
        assert_eq!(sheet(&open, &take(1)).threshold, 0);
    }

    #[test]
    fn a_dose_taken_by_mistake_can_be_taken_back() {
        let c = with(Edition::SR5, 8, 3);
        let undone = LedgerEvent::Undone {
            position: 1,
            what: String::new(),
        };
        let after = run(&c, &[week_is(1), active(true), undone]);
        assert!(after.people.habits.is_empty() && !after.base.items[0].active);
    }
}
