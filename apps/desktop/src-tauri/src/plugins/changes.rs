//! Changes that a plugin proposes. It says what it wants in a few plain kinds; the events, prices
//! and words for them are made here, so that the player reads what really happens.

use personafix_core::engine::learning::Raise;
use personafix_core::ledger::{accounts, events::LedgerEvent};
use personafix_core::model::said::{self, Arg, IntoArg, Said, k, skill_name, word};
use personafix_core::model::{
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    people::Week,
    skills::{KnowledgeSkill, Skill, Specialization},
};
use personafix_core::say;
use personafix_data::{DataError, propose, shop::Order};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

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
    /// A skill the character doesn't have, at its first level.
    Learn {
        /// `Skill` or `Knowledge`.
        what: Kind,
        name: String,
        /// What an exotic skill is for, or the category of a knowledge skill.
        #[serde(default)]
        subject: String,
    },
    /// Something of the game data, at the app's price.
    Buy {
        /// Its kind in the game data, such as "gear/gears".
        what: String,
        name: String,
        #[serde(default)]
        rating: u8,
        #[serde(default = "one")]
        quantity: u32,
        #[serde(default)]
        grade: String,
        #[serde(default)]
        choice: String,
    },
    Quality {
        name: String,
        #[serde(default)]
        level: u8,
        #[serde(default)]
        choice: String,
    },
    Spell {
        name: String,
        #[serde(default)]
        choice: String,
    },
    /// Boxes more, or healed if less than 0.
    Damage {
        #[serde(default)]
        physical: i32,
        #[serde(default)]
        stun: i32,
    },
}

fn one() -> u32 {
    1
}

/// A change in words: ours, and those the plugin has written.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Told {
    pub what: Said,
    pub quote: String,
}

impl Told {
    /// What comes along with a change.
    pub fn with_it(what: Said) -> Told {
        Told {
            what,
            quote: String::new(),
        }
    }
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

fn signed(by: i32) -> String {
    match by {
        0 => "0".to_string(),
        by => format!("{by:+}"),
    }
}

/// Boxes after a change. Physical damage can go past the monitor by the Body.
fn boxes(now: u32, by: i32, most: i32) -> Result<u32, Said> {
    let after = i64::from(now) + i64::from(by);
    match u32::try_from(after) {
        Err(_) => Err(say!("There are only {now} boxes to heal", now)),
        Ok(after) if by > 0 && i64::from(after) > i64::from(most) => {
            Err(say!("There is no room for that much damage"))
        }
        Ok(after) => Ok(after),
    }
}

fn learned(
    c: &ComputedCharacter,
    what: Kind,
    name: &str,
    subject: &str,
) -> Result<(LedgerEvent, Told), Said> {
    let (name, subject) = (short(name)?, subject.trim());
    if !is_line(subject, 100) {
        return Err(say!("A change needs a short reason or name in one line"));
    }
    let gone = || say!("{name} can't be learned", name = skill_name(name));
    let (event, karma) = match what {
        Kind::Skill => {
            let mut all = c.learning.skills.iter();
            let r = all.find(|r| r.name == name && r.from == 0 && r.subject.is_empty());
            let r = r.ok_or_else(gone)?;
            if r.exotic == subject.is_empty() {
                return Err(match r.exotic {
                    true => say!("{name}: say what it is for", name = skill_name(name)),
                    false => say!("{name} isn't for one thing only", name = skill_name(name)),
                });
            }
            let mut groups = c.learning.groups.iter();
            let group = groups.find(|g| g.members.iter().any(|m| m == name));
            let special = (!subject.is_empty()).then(|| Specialization {
                name: subject.to_string(),
                bonus: 2,
                ..Default::default()
            });
            let skill = Skill {
                id: match subject {
                    "" => name.to_string(),
                    _ => format!("{name}:{subject}"),
                },
                name: name.to_string(),
                linked_attribute: r.attribute.clone(),
                group: group.map(|g| g.name.clone()),
                rating: 1,
                specializations: special.into_iter().collect(),
                category: r.category.clone(),
                exotic: r.exotic,
                ..Default::default()
            };
            let event = LedgerEvent::SkillLearned {
                skill: Box::new(skill),
                karma_cost: r.karma,
            };
            (event, r.karma)
        }
        Kind::Knowledge => {
            let mut all = c.learning.new_knowledge.iter();
            let r = all.find(|r| r.category == subject).ok_or_else(gone)?;
            let skill = KnowledgeSkill {
                name: name.to_string(),
                category: r.category.clone(),
                rating: 1,
                ..Default::default()
            };
            let event = LedgerEvent::KnowledgeSkillLearned {
                skill: Box::new(skill),
                karma_cost: r.karma,
            };
            (event, r.karma)
        }
        Kind::Attribute | Kind::SkillGroup => return Err(gone()),
    };
    let what = say!(
        "Learn {name}, for {n} karma",
        name = skill_name(name),
        n = karma
    );
    let quote = subject.to_string();
    Ok((event, Told { what, quote }))
}

/// Karma and nuyen that all of them take.
fn price(events: &[LedgerEvent]) -> (i32, i64) {
    events
        .iter()
        .map(accounts::change)
        .fold((0, 0), |sum, by| (sum.0 - by.karma, sum.1 - by.nuyen))
}

impl Change {
    /// What a purchase brings, and what the player is told. `career`: in play.
    pub async fn buy(
        &self,
        game: &SqlitePool,
        draft: &CharacterDraft,
        career: bool,
        new_id: propose::NewId<'_>,
    ) -> Result<(Vec<LedgerEvent>, Told), DataError> {
        let Change::Buy {
            what,
            name,
            rating,
            quantity,
            grade,
            choice,
        } = self
        else {
            return Err(say!("There is nothing to buy").into());
        };
        let order = Order {
            rating: *rating,
            quantity: f64::from(*quantity),
            grade: (!grade.is_empty()).then(|| grade.clone()),
            choice: choice.clone(),
            career,
            ..Order::of(what, name)
        };
        let events = propose::goods(game, draft, order, new_id).await?;
        let mut parts = vec![choice.clone()];
        if let LedgerEvent::ItemAcquired { item, .. } = &events[0] {
            parts.extend(item.grade.as_ref().map(|g| g.name.clone()));
            if item.rating > 0 {
                parts.push(item.rating.to_string());
            }
        }
        parts.retain(|p| !p.is_empty());
        let what = say!(
            "Buy {quantity} × {name}, for {n} nuyen",
            quantity = *quantity,
            name = said::name(what, name),
            n = price(&events).1
        );
        let quote = parts.join(", ");
        Ok((events, Told { what, quote }))
    }

    /// The events for a character as it is now, and what the player is told. `game`: where names
    /// are looked up.
    pub async fn events(
        &self,
        game: Option<&SqlitePool>,
        c: &ComputedCharacter,
    ) -> Result<(Vec<LedgerEvent>, Told), DataError> {
        let mut new_id = || uuid::Uuid::new_v4().to_string();
        let data = || game.ok_or_else(|| DataError::from(say!("There is no game data")));
        let (events, what, quote) = match self {
            Change::Buy { .. } => {
                let (events, told) = self
                    .buy(data()?, &c.base.as_draft(), true, &mut new_id)
                    .await?;
                let n = price(&events).1;
                if n > c.nuyen {
                    let left = c.nuyen;
                    return Err(say!("That costs {n} nuyen, and {left} is left", n, left).into());
                }
                return Ok((events, told));
            }
            Change::Quality {
                name,
                level,
                choice,
            } => {
                let new = propose::quality(data()?, c, name, *level, choice, &mut new_id).await?;
                let events = vec![new];
                let n = price(&events).0;
                let left = c.total_karma_earned - c.total_karma_spent;
                // SR6 has rules for that, and allows some debts.
                if c.base.edition != Edition::SR6 && n > 0 && n > left {
                    let why = say!(
                        "That costs {karma} karma, and {left} is left",
                        karma = n,
                        left
                    );
                    return Err(why.into());
                }
                let label = match &events[0] {
                    LedgerEvent::QualityAdded {
                        quality: Some(q), ..
                    } => q.said().into_arg(),
                    _ => name.into_arg(),
                };
                let what = say!("Quality: {name}, for {n} karma", name = label, n);
                (events, what, String::new())
            }
            Change::Spell { name, choice } => {
                let events = vec![propose::spell(data()?, c, name, choice, &mut new_id).await?];
                let n = price(&events).0;
                let name = said::name("spells/spells", name);
                let what = say!("Learn {name}, for {n} karma", name, n);
                (events, what, choice.clone())
            }
            _ => {
                let (event, told) = self.event(c)?;
                return Ok((vec![event], told));
            }
        };
        Ok((events, Told { what, quote }))
    }

    /// Those that need no game data.
    fn event(&self, c: &ComputedCharacter) -> Result<(LedgerEvent, Told), Said> {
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
            Change::Learn {
                what,
                name,
                subject,
            } => learned(c, *what, name, subject)?,
            Change::Damage { physical, stun } => {
                if (*physical, *stun) == (0, 0) {
                    return Err(say!("A change is about no damage at all"));
                }
                let body = i32::from(c.computed_attributes.body);
                let room = i32::from(c.physical_condition_monitor) + body;
                let mut now = c.condition.clone();
                now.physical = boxes(now.physical, *physical, room)?;
                now.stun = boxes(now.stun, *stun, c.stun_condition_monitor.into())?;
                let what = say!(
                    "Damage: {physical} physical, {stun} stun",
                    physical = signed(*physical),
                    stun = signed(*stun)
                );
                let now = Box::new(now);
                (LedgerEvent::ConditionChanged { now }, told(what, ""))
            }
            Change::Buy { .. } | Change::Quality { .. } | Change::Spell { .. } => {
                return Err(say!("There is no game data"));
            }
        })
    }
}
