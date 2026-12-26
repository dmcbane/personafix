//! Karma and nuyen in the order they came and went, and taking the last entry back.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::events::LedgerEvent;

/// What an event did to the character's karma and nuyen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Change {
    pub karma: i32,
    pub nuyen: i64,
}

/// One line of the accounts.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AccountLine {
    /// How many events came before it.
    pub position: usize,
    /// When it happened in the game if that is known, or else when it was written down.
    pub date: String,
    pub reason: String,
    pub karma: i32,
    pub nuyen: i64,
    pub refund: bool,
    /// Counts as earned whatever it is.
    pub earned: bool,
    /// What there was after it.
    pub karma_left: i32,
    pub nuyen_left: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Accounts {
    pub lines: Vec<AccountLine>,
    /// The last thing written down, if it can be taken back.
    pub last: Option<LastEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LastEntry {
    pub position: usize,
    pub what: String,
    /// Why it can't be taken back. Empty: it can.
    pub blocked: String,
}

pub fn change(event: &LedgerEvent) -> Change {
    use LedgerEvent as E;
    let (karma, nuyen) = match event {
        E::KarmaReceived { amount, .. } => (*amount, 0),
        E::KarmaSpent { amount, .. } => (-amount, 0),
        E::NuyenReceived { amount, .. } => (0, *amount),
        E::NuyenSpent { amount, .. } => (0, -amount),
        E::GearAcquired { cost, .. } => (0, -cost),
        E::SkillImproved { karma_cost, .. }
        | E::SkillLearned { karma_cost, .. }
        | E::SkillGroupImproved { karma_cost, .. }
        | E::KnowledgeSkillLearned { karma_cost, .. }
        | E::KnowledgeSkillImproved { karma_cost, .. }
        | E::SpecializationLearned { karma_cost, .. }
        | E::ExpertiseLearned { karma_cost, .. }
        | E::AttributeImproved { karma_cost, .. }
        | E::SpellLearned { karma_cost, .. }
        | E::PowerPointsChanged { karma_cost, .. }
        | E::GroupMembershipChanged { karma_cost, .. }
        | E::FormChanged { karma_cost, .. }
        | E::QualityAdded { karma_cost, .. }
        | E::QualityRemoved { karma_cost, .. } => (-karma_cost, 0),
        E::Initiated {
            karma_cost, nuyen, ..
        }
        | E::Submerged {
            karma_cost, nuyen, ..
        } => (-karma_cost, -nuyen),
        E::ItemAcquired { karma, nuyen, .. }
        | E::ItemChanged { karma, nuyen, .. }
        | E::ContactSaved { karma, nuyen, .. }
        | E::ReputationChanged { karma, nuyen, .. } => (-karma, -nuyen),
        E::PathStepped { step } => (-step.karma, -step.nuyen),
        E::ItemRemoved { nuyen, .. } => (0, *nuyen),
        E::EntryRecorded { entry } => (entry.karma, entry.nuyen),
        E::RunCompleted { .. }
        | E::GearLost { .. }
        | E::ContactAdded { .. }
        | E::ContactChanged { .. }
        | E::ContactLost { .. }
        | E::PowerChanged { .. }
        | E::PowerRemoved { .. }
        | E::ItemMoved { .. }
        | E::ConditionChanged { .. }
        | E::EssenceDrained { .. }
        | E::EssenceLost { .. }
        | E::CyberzombieMade { .. }
        | E::StreetCredBurned { .. }
        | E::WeekSaved { .. }
        | E::WeekRemoved { .. }
        | E::HouseRulesChanged { .. }
        | E::Undone { .. } => (0, 0),
    };
    Change { karma, nuyen }
}

/// What an event was, in a few words.
pub fn reason(event: &LedgerEvent) -> String {
    use LedgerEvent as E;
    let raised = |name: &str, from: &u8, to: &u8| format!("{name} {from} → {to}");
    let or = |text: &str, other: &str| match text.is_empty() {
        true => other.to_string(),
        false => text.to_string(),
    };
    match event {
        E::RunCompleted { name, .. } => format!("Run: {name}"),
        E::KarmaReceived { reason, .. } | E::NuyenReceived { reason, .. } => reason.clone(),
        E::KarmaSpent { description, .. } | E::NuyenSpent { description, .. } => {
            description.clone()
        }
        E::GearAcquired { item_name, .. } => format!("Bought {item_name}"),
        E::GearLost { item_name, .. } => format!("Lost {item_name}"),
        E::ContactAdded { name, .. } => format!("New contact: {name}"),
        E::ContactChanged { .. } => "A contact changed".to_string(),
        E::ContactLost { reason, .. } => or(reason, "Lost a contact"),
        E::SkillImproved {
            skill_name,
            from,
            to,
            ..
        }
        | E::KnowledgeSkillImproved {
            skill_name,
            from,
            to,
            ..
        } => raised(skill_name, from, to),
        E::SkillLearned { skill, .. } => format!("Learned {}", skill.name),
        E::SkillGroupImproved {
            group_name,
            from,
            to,
            ..
        } => raised(group_name, from, to),
        E::KnowledgeSkillLearned { skill, .. } => format!("Learned {}", skill.name),
        E::SpecializationLearned {
            skill_name,
            specialization,
            ..
        }
        | E::ExpertiseLearned {
            skill_name,
            specialization,
            ..
        } => format!("{skill_name}: {specialization}"),
        E::AttributeImproved {
            attribute,
            from,
            to,
            ..
        } => raised(attribute, from, to),
        E::Initiated { new_grade, .. } => format!("Initiation grade {new_grade}"),
        E::Submerged { new_grade, .. } => format!("Submersion grade {new_grade}"),
        E::SpellLearned { spell, .. } => format!("Learned {}", spell.name),
        E::PowerChanged { power } => power.name.clone(),
        E::PowerRemoved { power_name, .. } => format!("Gave up {power_name}"),
        E::PowerPointsChanged { points, .. } => format!("Power points: {points}"),
        E::GroupMembershipChanged { member: true, .. } => "Joined a group".to_string(),
        E::GroupMembershipChanged { .. } => "Left the group".to_string(),
        E::FormChanged { form, .. } => form.name.clone(),
        E::QualityAdded { quality_name, .. } => quality_name.clone(),
        E::QualityRemoved { quality_name, .. } => format!("Lost {quality_name}"),
        E::PathStepped { step } => step.name.clone(),
        E::CyberzombieMade { .. } => "Became a cyberzombie".to_string(),
        E::EssenceDrained { reason, .. } | E::EssenceLost { reason, .. } => or(reason, "Essence"),
        E::ItemAcquired { item, .. } => format!("Got {}", item.name),
        E::ItemChanged {
            item_name, change, ..
        } => match change.months {
            Some(months) => format!("{item_name}: paid for {months} ahead"),
            None => item_name.clone(),
        },
        E::ItemMoved { item_name, .. } => format!("Moved {item_name}"),
        E::ItemRemoved {
            item_name, reason, ..
        } => or(reason, "Lost") + ": " + item_name,
        E::ConditionChanged { .. } => "Damage or Edge".to_string(),
        E::HouseRulesChanged { .. } => "Other house rules".to_string(),
        E::ContactSaved {
            contact, reason, ..
        } => or(reason, "Contact") + ": " + &contact.name,
        E::EntryRecorded { entry } => entry.reason.clone(),
        E::ReputationChanged { reason, .. } => or(reason, "Reputation"),
        E::StreetCredBurned { points } => format!("Burned {points} street cred"),
        E::WeekSaved { week } => format!("Calendar: week {} of {}", week.week, week.year),
        E::WeekRemoved { year, week } => format!("Calendar: without week {week} of {year}"),
        E::Undone { what, .. } => format!("Taken back: {what}"),
    }
}

/// Events that stand alone. Others can be part of something bigger, such as a grade of initiation
/// with what it teaches, and would leave half of it behind.
fn stands_alone(event: &LedgerEvent) -> bool {
    use LedgerEvent as E;
    match event {
        E::KarmaReceived { .. }
        | E::KarmaSpent { .. }
        | E::NuyenReceived { .. }
        | E::NuyenSpent { .. }
        | E::EntryRecorded { .. }
        | E::ContactAdded { .. }
        | E::ContactChanged { .. }
        | E::ContactLost { .. }
        | E::ReputationChanged { .. }
        | E::HouseRulesChanged { .. }
        | E::PathStepped { .. }
        | E::EssenceDrained { .. }
        | E::EssenceLost { .. }
        | E::CyberzombieMade { .. }
        | E::StreetCredBurned { .. }
        | E::WeekSaved { .. }
        | E::WeekRemoved { .. } => true,
        // What a quality brought goes with the quality.
        E::ContactSaved { contact, .. } => contact.brought_by.is_empty(),
        E::ItemChanged { change, .. } => change.months.is_some(),
        // What brings something else is followed by it, so it isn't last.
        E::SkillImproved { karma_cost, .. }
        | E::KnowledgeSkillImproved { karma_cost, .. }
        | E::KnowledgeSkillLearned { karma_cost, .. }
        | E::SpecializationLearned { karma_cost, .. }
        | E::AttributeImproved { karma_cost, .. } => *karma_cost > 0,
        // One that was rebuilt for nothing.
        E::ItemAcquired { item, .. } if item.file() == "lifestyles" => true,
        E::ItemAcquired { nuyen, .. } | E::ItemRemoved { nuyen, .. } => *nuyen > 0,
        _ => false,
    }
}

/// Up to 0.54.0 the app logged each raise twice: the improvement, which carries its karma cost, and
/// then a separate karma expense. Ledgers can't be edited, so the second entry is recognised here.
fn repeats_improvement(event: &LedgerEvent, previous: Option<&LedgerEvent>) -> bool {
    let LedgerEvent::KarmaSpent {
        amount,
        description,
    } = event
    else {
        return false;
    };
    let (name, from, to, cost) = match previous {
        Some(LedgerEvent::SkillImproved {
            skill_name,
            from,
            to,
            karma_cost,
            ..
        }) => (skill_name, from, to, karma_cost),
        Some(LedgerEvent::AttributeImproved {
            attribute,
            from,
            to,
            karma_cost,
        }) => (attribute, from, to, karma_cost),
        _ => return false,
    };
    amount == cost && *description == format!("{name} {from} → {to}")
}

/// The events that count, with their positions: none that were taken back, and none written twice.
pub fn effective(events: &[LedgerEvent]) -> Vec<(usize, &LedgerEvent)> {
    let mut counts = vec![true; events.len()];
    for (i, event) in events.iter().enumerate() {
        if i > 0 && repeats_improvement(event, Some(&events[i - 1])) {
            counts[i] = false;
        }
        if let LedgerEvent::Undone { position, .. } = event
            && *position < i
            && stands_alone(&events[*position])
        {
            counts[*position] = false;
            counts[i] = false;
        }
    }
    let all = events.iter().enumerate();
    all.filter(|(i, _)| counts[*i]).collect()
}

/// The last thing the player did, which is the only one that can be taken back.
pub fn last(events: &[LedgerEvent]) -> Option<LastEntry> {
    let effective = effective(events);
    let mut all = effective.into_iter().rev();
    let (position, event) =
        all.find(|(_, e)| !matches!(e, LedgerEvent::ConditionChanged { .. }))?;
    let blocked = match stands_alone(event) {
        true => String::new(),
        false => "It can have brought other changes, which would stay behind".to_string(),
    };
    Some(LastEntry {
        position,
        what: reason(event),
        blocked,
    })
}

/// Refuses to take back anything but the last entry.
pub fn check(events: &[LedgerEvent], new: &LedgerEvent) -> Result<(), String> {
    let LedgerEvent::Undone { position, .. } = new else {
        return Ok(());
    };
    match last(events) {
        Some(last) if last.position == *position && last.blocked.is_empty() => Ok(()),
        Some(last) if last.position == *position => Err(format!(
            "{} can't be taken back. {}",
            last.what, last.blocked
        )),
        _ => Err("Only the last entry can be taken back".to_string()),
    }
}

/// `written` has the time each event was written down.
pub fn of(events: &[LedgerEvent], written: &[String]) -> Accounts {
    let mut out = Accounts {
        last: last(events),
        ..Default::default()
    };
    let (mut karma, mut nuyen) = (0, 0);
    for (position, event) in effective(events) {
        let change = change(event);
        if change == Change::default() {
            continue;
        }
        karma += change.karma;
        nuyen += change.nuyen;
        let entry = match event {
            LedgerEvent::EntryRecorded { entry } => entry.clone(),
            _ => Default::default(),
        };
        let written = written.get(position).cloned().unwrap_or_default();
        out.lines.push(AccountLine {
            position,
            date: match entry.date.is_empty() {
                true => written,
                false => entry.date,
            },
            reason: reason(event),
            karma: change.karma,
            nuyen: change.nuyen,
            refund: entry.refund,
            earned: entry.earned,
            karma_left: karma,
            nuyen_left: nuyen,
        });
    }
    out
}

/// Karma earned in play, which street cred comes from.
pub fn career_karma(events: &[LedgerEvent]) -> i32 {
    let earned = |event: &LedgerEvent| match event {
        LedgerEvent::EntryRecorded { entry } => {
            let counts = (entry.karma > 0 || entry.earned) && !entry.refund;
            if counts { entry.karma } else { 0 }
        }
        LedgerEvent::KarmaReceived { amount, .. } => (*amount).max(0),
        _ => 0,
    };
    effective(events).into_iter().map(|(_, e)| earned(e)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::people::Entry;

    fn entry(karma: i32, nuyen: i64) -> LedgerEvent {
        LedgerEvent::EntryRecorded {
            entry: Entry {
                karma,
                nuyen,
                reason: "Job".to_string(),
                date: "2079-01-05".to_string(),
                ..Default::default()
            },
        }
    }

    fn undo(position: usize) -> LedgerEvent {
        LedgerEvent::Undone {
            position,
            what: "Job".to_string(),
        }
    }

    #[test]
    fn the_last_entry_can_be_taken_back_one_after_the_other() {
        let mut events = vec![entry(5, 0), entry(0, 300)];
        assert!(check(&events, &undo(0)).is_err());
        check(&events, &undo(1)).unwrap();
        events.push(undo(1));
        assert_eq!(of(&events, &[]).lines.len(), 1);
        assert!(check(&events, &undo(1)).is_err());
        check(&events, &undo(0)).unwrap();
        events.push(undo(0));
        assert_eq!(of(&events, &[]), Accounts::default());
    }

    #[test]
    fn a_grade_of_initiation_is_not_taken_back_by_halves() {
        let events = [LedgerEvent::Initiated {
            new_grade: 1,
            karma_cost: 13,
            step: Default::default(),
            nuyen: 0,
        }];
        assert!(!last(&events).unwrap().blocked.is_empty());
        assert!(check(&events, &undo(0)).is_err());
        // Even if a file says so.
        let events = [events[0].clone(), undo(0)];
        assert_eq!(of(&events, &[]).lines[0].karma_left, -13);
    }

    #[test]
    fn lines_have_their_day_and_what_was_left() {
        let bought = LedgerEvent::NuyenSpent {
            amount: 100,
            description: "Bribe".to_string(),
        };
        let written = ["a", "b"].map(str::to_string);
        let lines = of(&[entry(5, 300), bought], &written).lines;
        assert_eq!(lines[0].date, "2079-01-05");
        assert_eq!(lines[1].date, "b");
        assert_eq!((lines[1].karma_left, lines[1].nuyen_left), (5, 200));
    }

    #[test]
    fn what_was_given_back_is_not_earned() {
        let refund = |karma| LedgerEvent::EntryRecorded {
            entry: Entry {
                karma,
                refund: true,
                ..Default::default()
            },
        };
        assert_eq!(career_karma(&[entry(5, 0), entry(-3, 0), refund(4)]), 5);
    }

    #[test]
    fn a_raise_written_twice_is_one_line_and_goes_as_one() {
        let raised = LedgerEvent::AttributeImproved {
            attribute: "body".to_string(),
            from: 3,
            to: 4,
            karma_cost: 20,
        };
        let again = LedgerEvent::KarmaSpent {
            amount: 20,
            description: "body 3 → 4".to_string(),
        };
        let mut events = vec![entry(30, 0), raised, again];
        assert_eq!(of(&events, &[]).lines.last().unwrap().karma_left, 10);
        events.push(undo(1));
        assert_eq!(of(&events, &[]).lines.last().unwrap().karma_left, 30);
    }
}
