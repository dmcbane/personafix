//! SR4: pirated programs that nobody keeps up to date get worse with time (Unwired p. 109).

use serde_json::Value;

use super::habits;
use crate::model::{character::ComputedCharacter, items::OwnedItem};

/// Of a pirated program: the week in which it was up to date, or nothing without a calendar.
const PATCHED: &str = "patched";

pub fn is_pirated(program: &OwnedItem) -> bool {
    program.data.get(PATCHED).is_some()
}

/// Up to date again, or a legal copy that always is.
pub fn patch(program: &mut OwnedItem, pirated: bool, now: Option<i32>) {
    let Value::Object(data) = &mut program.data else {
        return;
    };
    if pirated {
        let week = now.map_or(String::new(), |now| now.to_string());
        data.insert(PATCHED.to_string(), Value::String(week));
    } else {
        data.remove(PATCHED);
    }
}

/// How much of its rating a program has lost by now. None: it is pirated, but there is no week to
/// count from. `fast`: hacking programs and malware lose a point every month, others every other.
pub fn lost(c: &ComputedCharacter, program: &OwnedItem, fast: bool) -> Option<i32> {
    if !is_pirated(program) {
        return Some(0);
    }
    let then: i32 = program.field(PATCHED).parse().ok()?;
    let now = c.people.calendar.last().map(|w| (w.year, w.week))?;
    // 13 weeks are three months.
    let months = (habits::week(now) - then).max(0) * 3 / 13;
    let lost = if fast { months } else { months / 2 };
    Some(lost.min(program.rating.max(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::{
        events::{ItemChange, LedgerEvent},
        projection::project,
    };
    use crate::model::{edition::Edition, people::Week};
    use crate::rules::sr4::SR4Rules;
    use serde_json::json;

    fn week(week: u8) -> LedgerEvent {
        let (year, notes) = (2085, String::new());
        LedgerEvent::WeekSaved {
            week: Week { year, week, notes },
        }
    }

    fn pirated(on: bool) -> LedgerEvent {
        let change = ItemChange {
            pirated: Some(on),
            ..Default::default()
        };
        LedgerEvent::ItemChanged {
            item_id: "tool".to_string(),
            item_name: "Tool".to_string(),
            change: Box::new(change),
            nuyen: 0,
            karma: 0,
        }
    }

    fn after(events: &[LedgerEvent], fast: bool) -> Option<i32> {
        let mut c = base(Edition::SR4);
        c.items = vec![OwnedItem {
            id: "tool".to_string(),
            rating: 4,
            data: json!({}),
            ..Default::default()
        }];
        let c = project(&c, events, &SR4Rules);
        lost(&c, &c.base.items[0], fast)
    }

    #[test]
    fn unwired_p109_pirated_programs_get_worse() {
        // A legal one doesn't.
        assert_eq!(after(&[week(1), week(40)], true), Some(0));
        let since = |now| [week(1), pirated(true), week(now)];
        // A month is a little more than four weeks.
        assert_eq!(after(&since(5), true), Some(0));
        assert_eq!(after(&since(6), true), Some(1));
        assert_eq!(after(&since(6), false), Some(0));
        assert_eq!(
            (after(&since(14), true), after(&since(14), false)),
            (Some(3), Some(1))
        );
        // Nothing is left of it at some time.
        assert_eq!(after(&since(50), true), Some(4));
        // Patched, or bought.
        let more = |last| [since(14).to_vec(), vec![last, week(15)]].concat();
        assert_eq!(after(&more(pirated(true)), true), Some(0));
        assert_eq!(after(&more(pirated(false)), true), Some(0));
    }

    #[test]
    fn without_a_calendar_nobody_can_say() {
        assert_eq!(after(&[pirated(true)], true), None);
        assert_eq!(after(&[pirated(true), week(9)], true), None);
    }
}
