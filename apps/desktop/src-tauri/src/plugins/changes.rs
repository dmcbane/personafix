//! Changes that a plugin proposes. It says what it wants in a few plain kinds; the events, prices
//! and words for them are made here, so that the player reads what really happens.

use personafix_core::engine::learning::Raise;
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::said::{self, Arg, IntoArg, Said, k, skill_name, word};
use personafix_core::model::{character::ComputedCharacter, people::Week};
use personafix_core::say;
use serde::{Deserialize, Serialize};

use super::{is_line, odd};

pub const MOST_CHANGES: usize = 20;
const MOST_KARMA: i32 = 1000;
const MOST_NUYEN: i64 = 10_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Attribute,
    Skill,
    SkillGroup,
    Knowledge,
}

impl Kind {
    pub const ALL: [Kind; 4] = [
        Kind::Attribute,
        Kind::Skill,
        Kind::SkillGroup,
        Kind::Knowledge,
    ];

    pub fn list(self, c: &ComputedCharacter) -> &[Raise] {
        match self {
            Kind::Attribute => &c.learning.attributes,
            Kind::Skill => &c.learning.skills,
            Kind::SkillGroup => &c.learning.groups,
            Kind::Knowledge => &c.learning.knowledge,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub enum Change {
    /// Gained, or spent if it is less than 0.
    Karma {
        amount: i32,
        reason: String,
    },
    Nuyen {
        amount: i64,
        reason: String,
    },
    Run {
        name: String,
        #[serde(default)]
        date: String,
        #[serde(default)]
        notes: String,
    },
    /// The notes of a week in the calendar, instead of what is there.
    Week {
        year: i32,
        week: u8,
        notes: String,
    },
    /// One level more of something the character has.
    Raise {
        what: Kind,
        name: String,
        #[serde(default)]
        subject: String,
    },
}

/// A change in words: ours, and those the plugin has written.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Told {
    pub what: Said,
    pub quote: String,
}

fn short(text: &str) -> Result<&str, Said> {
    let text = text.trim();
    match !text.is_empty() && is_line(text, 100) {
        true => Ok(text),
        false => Err(say!("A change needs a short reason or name in one line")),
    }
}

fn notes(text: &str) -> Result<&str, Said> {
    match odd(text) || text.chars().count() > 2000 {
        true => Err(say!(
            "The notes are too long, or have characters that can't be shown"
        )),
        false => Ok(text),
    }
}

/// Whether so much can be gained, or is there to be spent.
fn amount(by: i64, most: i64, left: i64, nuyen: bool) -> Result<(), Said> {
    let too_much = !(-most..=most).contains(&by);
    Err(match by {
        0 if nuyen => say!("A change is about no nuyen at all"),
        0 => say!("A change is about no karma at all"),
        _ if too_much && nuyen => say!("One change can be about {n} nuyen at most", n = most),
        _ if too_much => say!("One change can be about {n} karma at most", n = most),
        _ if by > 0 || -by <= left => return Ok(()),
        _ if nuyen => say!("That costs {n} nuyen, and {left} is left", n = -by, left),
        _ => say!("That costs {n} karma, and {left} is left", n = -by, left),
    })
}

/// As the ledger calls attributes.
fn attribute(code: &str) -> Arg {
    let known = [
        k("body"),
        k("agility"),
        k("reaction"),
        k("strength"),
        k("willpower"),
        k("logic"),
        k("intuition"),
        k("charisma"),
        k("edge"),
        k("magic"),
        k("resonance"),
    ];
    match known.contains(&code) {
        true => word(code),
        false => code.into_arg(),
    }
}

impl Change {
    /// The event for a character as it is now, and what the player is told.
    pub fn event(&self, c: &ComputedCharacter) -> Result<(LedgerEvent, Told), Said> {
        let told = |what: Said, quote: &str| Told {
            what,
            quote: quote.to_string(),
        };
        Ok(match self {
            Change::Karma { amount: by, reason } => {
                let left = c.total_karma_earned - c.total_karma_spent;
                amount((*by).into(), MOST_KARMA.into(), left.into(), false)?;
                let reason = short(reason)?;
                let event = match *by > 0 {
                    true => LedgerEvent::KarmaReceived {
                        amount: *by,
                        reason: reason.to_string(),
                        run_id: None,
                    },
                    false => LedgerEvent::KarmaSpent {
                        amount: -by,
                        description: reason.to_string(),
                    },
                };
                (
                    event,
                    told(say!("{change} karma", change = format!("{by:+}")), reason),
                )
            }
            Change::Nuyen { amount: by, reason } => {
                amount(*by, MOST_NUYEN, c.nuyen, true)?;
                let reason = short(reason)?;
                let event = match *by > 0 {
                    true => LedgerEvent::NuyenReceived {
                        amount: *by,
                        reason: reason.to_string(),
                        run_id: None,
                    },
                    false => LedgerEvent::NuyenSpent {
                        amount: -by,
                        description: reason.to_string(),
                    },
                };
                (
                    event,
                    told(say!("{change} nuyen", change = format!("{by:+}")), reason),
                )
            }
            Change::Run {
                name,
                date,
                notes: text,
            } => {
                let (name, text) = (short(name)?, notes(text)?);
                if !is_line(date, 30) {
                    return Err(say!("The date of a run is too long or odd"));
                }
                let event = LedgerEvent::RunCompleted {
                    run_id: uuid::Uuid::new_v4().to_string(),
                    name: name.to_string(),
                    date: date.clone(),
                    notes: text.to_string(),
                };
                let parts = [name, date, text].into_iter().filter(|p| !p.is_empty());
                let quote = parts.collect::<Vec<_>>().join("\n");
                (event, told(say!("A run in the history"), &quote))
            }
            Change::Week {
                year,
                week,
                notes: text,
            } => {
                let text = notes(text)?;
                if !(1..=52).contains(week) || !(1..=9999).contains(year) {
                    return Err(say!("There is no such week"));
                }
                let mut there = c.people.calendar.iter();
                let there = there.any(|w| w.year == *year && w.week == *week);
                let what = match there {
                    false => say!("Week {week} of {year} in the calendar", week, year),
                    true => say!(
                        "Week {week} of {year} in the calendar, instead of what is written there",
                        week,
                        year
                    ),
                };
                let event = LedgerEvent::WeekSaved {
                    week: Week {
                        year: *year,
                        week: *week,
                        notes: text.to_string(),
                    },
                };
                (event, told(what, text))
            }
            Change::Raise {
                what,
                name,
                subject,
            } => {
                let mut all = what.list(c).iter();
                let found = all.find(|r| r.name == *name && r.subject == *subject && r.from > 0);
                let r =
                    found.ok_or_else(|| say!("The character doesn't have what is to be raised"))?;
                let to = r.from.saturating_add(1);
                let event = match what {
                    Kind::Attribute => LedgerEvent::AttributeImproved {
                        attribute: r.name.clone(),
                        from: r.from,
                        to,
                        karma_cost: r.karma,
                    },
                    Kind::Skill => LedgerEvent::SkillImproved {
                        skill_name: r.name.clone(),
                        from: r.from,
                        to,
                        karma_cost: r.karma,
                        linked_attribute: Some(r.attribute.clone()),
                        subject: r.subject.clone(),
                    },
                    Kind::SkillGroup => LedgerEvent::SkillGroupImproved {
                        group_name: r.name.clone(),
                        members: r.members.clone(),
                        from: r.from,
                        to,
                        karma_cost: r.karma,
                    },
                    Kind::Knowledge => LedgerEvent::KnowledgeSkillImproved {
                        skill_name: r.name.clone(),
                        from: r.from,
                        to,
                        karma_cost: r.karma,
                    },
                };
                let mut name = match what {
                    Kind::Attribute => attribute(&r.name),
                    Kind::Skill => skill_name(&r.name),
                    Kind::SkillGroup => said::name("skills/skillgroups", &r.name),
                    Kind::Knowledge => (&r.name).into_arg(),
                };
                if !r.subject.is_empty() {
                    name = say!("{name} ({subject})", name, subject = &r.subject).into_arg();
                }
                let (from, n) = (r.from, r.karma);
                let what = match r.breaks.as_str() {
                    "" => say!(
                        "{name} from {from} to {to}, for {n} karma",
                        name,
                        from,
                        to,
                        n
                    ),
                    group => say!(
                        "{name} from {from} to {to}, for {n} karma. This breaks the {group} group \
                         for good",
                        name,
                        from,
                        to,
                        n,
                        group = said::name("skills/skillgroups", group)
                    ),
                };
                (event, told(what, ""))
            }
        })
    }
}
