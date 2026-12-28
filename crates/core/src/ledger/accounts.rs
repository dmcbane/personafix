//! Karma and nuyen in the order they came and went, and taking the last entry back.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::events::LedgerEvent;
use crate::engine::allies::AllyStep;
use crate::engine::feeding::FeedStep;
use crate::engine::habits::HabitStep;
use crate::engine::quickening::QuickenStep;
use crate::model::said::{Said, k, name, word};
use crate::say;

const QUALITY: &str = "qualities/qualities";

/// What the app itself writes as the reason of a change. It is stored in English; anything else is
/// the player's own words. `src/store/reasons.ts` has the same list.
const OWN_REASONS: [&str; 57] = [
    k("Run reward"),
    k("Monthly income"),
    k("Gear"),
    k("Sold"),
    k("Lost or given away"),
    k("Left behind"),
    k("Forgotten"),
    k("Used up"),
    k("New contact"),
    k("Better contact"),
    k("Contact changed"),
    k("Working for the Man"),
    k("Working for the people"),
    k("Left over from creation"),
    k("Comes with a quality"),
    k("Left with what brought it"),
    k("Carried over from Chummer"),
    k("A favour"),
    k("Asked for a favour"),
    k("More Loyalty for favours"),
    k("Better connected"),
    k("Group dues"),
    k("Obligations not met"),
    k("Too many favours"),
    k("Left the group"),
    k("Unnoticed work"),
    k("After the session"),
    k("Bribes against heat"),
    k("Lay low for a month"),
    k("Better reputation"),
    k("Drained"),
    k("Lost over time"),
    k("Lost for good"),
    k("Lost to the infection"),
    k("Rejected by the body"),
    k("Immunosuppressants for a month"),
    k("Back in the Resonance"),
    k("Broken down"),
    k("Left"),
    k("Used"),
    k("A bargain kept"),
    k("A bargain not kept"),
    k("A con nobody noticed"),
    k("A quick con that came out"),
    k("A long con that came out"),
    k("Another week of that con"),
    k("Threatened a member"),
    k("Hurt a member"),
    k("Killed a member, and they know"),
    k("Helped its goals"),
    k("Set its goals back"),
    k("Vouched for a contact"),
    k("Introduced by a faction"),
    k("A good word for the street"),
    k("A good word against the rumours"),
    k("Asked for a service"),
    k("Got the service"),
];

/// "Starting nuyen: Low lifestyle, rolled 8 on 3d6"
fn starting(reason: &str) -> Option<Said> {
    let rest = reason
        .strip_prefix("Starting nuyen: ")?
        .strip_suffix("d6")?;
    let (lifestyle, rolled) = rest.rsplit_once(" lifestyle, rolled ")?;
    let (n, dice) = rolled.split_once(" on ")?;
    let (n, dice): (u32, u32) = (n.parse().ok()?, dice.parse().ok()?);
    Some(say!(
        "Starting nuyen: {lifestyle} lifestyle, rolled {n} on {dice}d6",
        lifestyle = name("", lifestyle),
        n,
        dice
    ))
}

/// A reason as it was stored.
fn written(reason: &str) -> Said {
    if let Some(said) = starting(reason) {
        return said;
    }
    match OWN_REASONS.contains(&reason) {
        true => say!("{name}", name = word(reason)),
        false => Said::untranslated(reason),
    }
}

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
    pub reason: Said,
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
    pub what: Said,
    /// Why it can't be taken back. Empty: it can.
    pub blocked: Said,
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
        | E::Transhumanized { karma_cost, .. }
        | E::Awakened { karma_cost, .. }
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
        E::Fed {
            step: FeedStep::Reconnected { karma },
        } => (-karma, 0),
        E::Habit {
            step: HabitStep::Eased { karma_cost, .. },
        } => (-karma_cost, 0),
        E::Quickening {
            step: QuickenStep::Quickened { spell },
        } => (-spell.karma, 0),
        E::Ally {
            step: AllyStep::Bound { karma, .. },
        } => (-karma, 0),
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
        | E::Fed { .. }
        | E::Habit { .. }
        | E::Quickening { .. }
        | E::Ally { .. }
        | E::CyberzombieMade { .. }
        | E::StreetCredBurned { .. }
        | E::WeekSaved { .. }
        | E::WeekRemoved { .. }
        | E::HouseRulesChanged { .. }
        | E::Undone { .. } => (0, 0),
    };
    Change { karma, nuyen }
}

fn drug(called: &str) -> crate::model::said::Arg {
    name(crate::engine::drugs::DRUG, called)
}

/// What an event was, in a few words.
pub fn reason(event: &LedgerEvent) -> Said {
    use LedgerEvent as E;
    let raised = |kind: &str, what: &str, from: &u8, to: &u8| {
        say!("{what} {from} → {to}", what = name(kind, what), from, to)
    };
    let or = |text: &str, other: Said| match text.is_empty() {
        true => other,
        false => written(text),
    };
    let called = |kind: &str, what: &str| say!("{name}", name = name(kind, what));
    match event {
        E::RunCompleted { name, .. } => say!("Run: {name}", name),
        E::KarmaReceived { reason, .. } | E::NuyenReceived { reason, .. } => written(reason),
        E::KarmaSpent { description, .. } | E::NuyenSpent { description, .. } => {
            written(description)
        }
        E::GearAcquired { item_name, .. } => say!("Bought {name}", name = name("", item_name)),
        E::GearLost { item_name, .. } => say!("Lost {name}", name = name("", item_name)),
        E::ContactAdded { name, .. } => say!("New contact: {name}", name),
        E::ContactChanged { .. } => say!("A contact changed"),
        E::ContactLost { reason, .. } => or(reason, say!("Lost a contact")),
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
        } => raised("", skill_name, from, to),
        E::SkillLearned { skill, .. } => say!("Learned {name}", name = name("", &skill.name)),
        E::SkillGroupImproved {
            group_name,
            from,
            to,
            ..
        } => raised("skills/skillgroups", group_name, from, to),
        E::KnowledgeSkillLearned { skill, .. } => {
            say!("Learned {name}", name = name("", &skill.name))
        }
        E::SpecializationLearned {
            skill_name,
            specialization,
            ..
        }
        | E::ExpertiseLearned {
            skill_name,
            specialization,
            ..
        } => say!(
            "{name}: {specialization}",
            name = name("", skill_name),
            specialization = name("", specialization)
        ),
        E::AttributeImproved {
            attribute,
            from,
            to,
            ..
        } => say!("{what} {from} → {to}", what = word(attribute), from, to),
        E::Initiated { new_grade, .. } => say!("Initiation grade {new_grade}", new_grade),
        E::Submerged { new_grade, .. } => say!("Submersion grade {new_grade}", new_grade),
        E::Transhumanized { new_grade, .. } => {
            say!("Transhumanism grade {new_grade}", new_grade)
        }
        E::Awakened { .. } => say!("Awakened"),
        E::SpellLearned { spell, .. } => say!("Learned {name}", name = name("", &spell.name)),
        E::PowerChanged { power } => called("powers/powers", &power.name),
        E::PowerRemoved { power_name, .. } => {
            say!("Gave up {name}", name = name("powers/powers", power_name))
        }
        E::PowerPointsChanged { points, .. } => say!("Power points: {points}", points),
        E::GroupMembershipChanged { member: true, .. } => say!("Joined a group"),
        E::GroupMembershipChanged { .. } => say!("Left the group"),
        E::FormChanged { form, .. } => called("complexforms/complexforms", &form.name),
        E::QualityAdded { quality_name, .. } => called(QUALITY, quality_name),
        E::QualityRemoved { quality_name, .. } => {
            say!("Lost {name}", name = name(QUALITY, quality_name))
        }
        E::PathStepped { step } => called("", &step.name),
        E::Fed { step } => match step {
            FeedStep::Boosted { attribute } => {
                say!("Essence into {name}", name = word(attribute))
            }
            FeedStep::BoostsOver => say!("Essence boosts are over"),
            FeedStep::Reconnected { .. } => say!("Magic reconnected"),
        },
        E::Ally { step } => match step {
            AllyStep::Bound { ally, .. } => say!("Ally spirit: {name}", name = ally.name.as_str()),
            AllyStep::Lost { name, .. } => {
                say!("Ally spirit lost: {name}", name = name.as_str())
            }
        },
        E::Quickening { step } => match step {
            QuickenStep::Quickened { spell } => {
                say!(
                    "Quickened {name}",
                    name = name("spells/spells", &spell.name)
                )
            }
            QuickenStep::Ended { name: spell, .. } => {
                say!(
                    "{name} isn't quickened any longer",
                    name = name("spells/spells", spell)
                )
            }
        },
        E::Habit { step } => match step {
            HabitStep::Used { substance } => say!("Used {name}", name = drug(&substance.name)),
            HabitStep::Dropped { substance } => {
                say!("{name} isn't followed any longer", name = drug(substance))
            }
            HabitStep::Tested {
                substance, failed, ..
            } => match failed {
                true => say!("Hooked on {name}", name = drug(&substance.name)),
                false => say!("Resisted {name}", name = drug(&substance.name)),
            },
            HabitStep::Withdrawal { substance, on } => match on {
                true => say!("Withdrawal: {name}", name = drug(substance)),
                false => say!("Withdrawal is over: {name}", name = drug(substance)),
            },
            HabitStep::StayedClean { substance, failed } => match failed {
                true => say!("Couldn't stay clean: {name}", name = drug(substance)),
                false => say!("Stayed clean: {name}", name = drug(substance)),
            },
            HabitStep::Eased { substance, .. } => {
                say!("One level less: {name}", name = drug(substance))
            }
            HabitStep::Belongs { substance, .. } => {
                say!("What {name} belongs to", name = drug(substance))
            }
        },
        E::CyberzombieMade { .. } => say!("Became a cyberzombie"),
        E::EssenceDrained { reason, .. } | E::EssenceLost { reason, .. } => {
            or(reason, say!("Essence"))
        }
        E::ItemAcquired { item, .. } => say!("Got {name}", name = name(&item.kind, &item.name)),
        E::ItemChanged {
            item_name, change, ..
        } => match change.months {
            Some(months) => say!(
                "{name}: paid for {months} ahead",
                name = name("", item_name),
                months
            ),
            None => called("", item_name),
        },
        E::ItemMoved { item_name, .. } => say!("Moved {name}", name = name("", item_name)),
        E::ItemRemoved {
            item_name, reason, ..
        } => say!(
            "{why}: {name}",
            why = or(reason, say!("Lost")),
            name = name("", item_name)
        ),
        E::ConditionChanged { .. } => say!("Damage or Edge"),
        E::HouseRulesChanged { .. } => say!("Other house rules"),
        E::ContactSaved {
            contact, reason, ..
        } => say!(
            "{why}: {name}",
            why = or(reason, say!("Contact")),
            name = contact.name.as_str()
        ),
        E::EntryRecorded { entry } => written(&entry.reason),
        E::ReputationChanged { reason, .. } => or(reason, say!("Reputation")),
        E::StreetCredBurned { points } => say!("Burned {points} street cred", points),
        E::WeekSaved { week } => say!(
            "Calendar: week {week} of {year}",
            week = week.week,
            year = week.year
        ),
        E::WeekRemoved { year, week } => {
            say!("Calendar: without week {week} of {year}", week, year)
        }
        E::Undone { what, .. } => say!("Taken back: {what}", what),
    }
}

/// Events that stand alone. Others can be part of something bigger, such as a grade of initiation
/// with what it teaches, and would leave half of it behind.
fn stands_alone(event: &LedgerEvent) -> bool {
    use LedgerEvent as E;
    match event {
        E::RunCompleted { .. }
        | E::KarmaReceived { .. }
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
        | E::Fed { .. }
        | E::Habit { .. }
        | E::Quickening { .. }
        | E::Ally { .. }
        | E::CyberzombieMade { .. }
        | E::Transhumanized { .. }
        | E::Awakened { .. }
        | E::StreetCredBurned { .. }
        | E::WeekSaved { .. }
        | E::WeekRemoved { .. } => true,
        // What a quality brought goes with the quality.
        E::ContactSaved { contact, .. } => contact.brought_by.is_empty(),
        E::ItemChanged { change, .. } => {
            // A drug taken by mistake would count.
            change.months.is_some() || change.active == Some(true) || change.doses.is_some()
        }
        // What brings something else is followed by it, so it isn't last.
        E::SkillImproved { karma_cost, .. }
        | E::KnowledgeSkillImproved { karma_cost, .. }
        | E::KnowledgeSkillLearned { karma_cost, .. }
        | E::SpecializationLearned { karma_cost, .. } => *karma_cost > 0,
        // Burned Edge costs nothing, but comes alone.
        E::AttributeImproved {
            from,
            to,
            karma_cost,
            ..
        } => *karma_cost > 0 || to < from,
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
        true => Said::default(),
        false => say!("It can have brought other changes, which would stay behind"),
    };
    Some(LastEntry {
        position,
        what: reason(event),
        blocked,
    })
}

/// Refuses to take back anything but the last entry.
pub fn check(events: &[LedgerEvent], new: &LedgerEvent) -> Result<(), Said> {
    let LedgerEvent::Undone { position, .. } = new else {
        return Ok(());
    };
    match last(events) {
        Some(last) if last.position == *position && last.blocked.is_empty() => Ok(()),
        Some(last) if last.position == *position => Err(say!(
            "{what} can't be taken back. {why}",
            what = last.what,
            why = last.blocked
        )),
        _ => Err(say!("Only the last entry can be taken back")),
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

    #[test]
    fn burned_edge_can_be_taken_back() {
        let edge = |from, to| LedgerEvent::AttributeImproved {
            attribute: "edge".to_string(),
            from,
            to,
            karma_cost: 0,
        };
        assert!(stands_alone(&edge(3, 2)));
        // One for nothing can belong to something bigger.
        assert!(!stands_alone(&edge(2, 3)));
    }

    #[test]
    fn reasons_of_the_app_can_be_translated_and_the_players_own_stay() {
        let said = |text: &str| {
            reason(&LedgerEvent::KarmaReceived {
                amount: 1,
                reason: text.to_string(),
                run_id: None,
            })
        };
        assert_eq!(said("Run reward"), "Run reward");
        assert_eq!(said("Run reward").args()["name"], word("Run reward"));
        assert_eq!(said("For the cat"), "For the cat");
        assert!(said("For the cat").args().is_empty());
        let start = "Starting nuyen: Low lifestyle, rolled 8 on 3d6";
        assert_eq!(said(start), start);
        assert_eq!(said(start).args()["lifestyle"], name("", "Low"));
        let own = "Starting nuyen: Low lifestyle, rolled badly on 3d6";
        assert!(said(own).args().is_empty());
    }

    #[test]
    fn the_app_and_the_rules_know_the_same_reasons() {
        let there = include_str!("../../../../apps/desktop/src/store/reasons.ts");
        let there = there.lines().filter_map(|l| l.trim().strip_prefix("k(\""));
        let there: Vec<&str> = there.filter_map(|l| l.strip_suffix("\"),")).collect();
        assert_eq!(there, OWN_REASONS);
    }
}
