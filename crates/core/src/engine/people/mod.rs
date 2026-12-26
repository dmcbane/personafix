//! What others think of a character, whom it knows, and its calendar.

pub mod contacts;
pub mod heat;
pub mod reputation;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::sr6_arts::paths::{self, StepTaken};
use crate::ledger::events::LedgerEvent;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    contacts::Contact,
    edition::Edition,
    people::{Standing, Week},
    qualities::Quality,
};

pub use reputation::{Part, Score};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct People {
    pub scores: Vec<Score>,
    /// SR4 and SR5: there is enough street cred to burn some.
    pub can_burn: bool,
    /// Karma earned in play.
    pub career_karma: i32,
    /// In order of time.
    pub calendar: Vec<Week>,
    /// Karma for one more point of a contact's Connection or Loyalty. It can always be a reward.
    /// None: it can't be bought.
    pub contact_karma: Option<i32>,
    /// SR5: nuyen given for a point of karma by the Man, and asked for one by the people.
    #[serde(default)]
    pub exchange: Option<[i32; 2]>,
}

/// What the events of a career add up to.
#[derive(Debug, Default)]
pub struct Career {
    pub karma: i32,
    /// Street cred given up.
    pub burned: i32,
    /// By whom it is with; empty for everyone.
    pub changes: BTreeMap<(Standing, String), i32>,
    pub weeks: BTreeMap<(i32, u8), String>,
}

impl Career {
    fn change(&mut self, what: Standing, faction: &str, by: i32) {
        let total = self.changes.entry((what, faction.to_string())).or_default();
        *total = total.saturating_add(by);
        // Nobody is hunted less than not at all.
        if what == Standing::Heat {
            *total = (*total).max(0);
        }
    }

    /// What a step of a quality path does to heat.
    pub fn step(&mut self, step: &StepTaken) -> Result<(), String> {
        let now = self.changes.get(&(Standing::Heat, String::new()));
        match heat::change(&step.data, now.copied().unwrap_or(0))? {
            0 => {}
            by => self.change(Standing::Heat, "", by),
        }
        Ok(())
    }

    pub fn apply(&mut self, event: &LedgerEvent) {
        match event {
            LedgerEvent::ReputationChanged {
                what, by, faction, ..
            } => self.change(*what, faction, *by),
            LedgerEvent::StreetCredBurned { points } => {
                self.burned = self.burned.saturating_add(*points);
            }
            LedgerEvent::WeekSaved { week } => {
                self.weeks
                    .insert((week.year, week.week), week.notes.clone());
            }
            LedgerEvent::WeekRemoved { year, week } => {
                self.weeks.remove(&(*year, *week));
            }
            _ => {}
        }
    }
}

pub fn of(c: &ComputedCharacter, career: Career) -> People {
    let scores = reputation::of(c, &career);
    let calendar = career.weeks.into_iter();
    let calendar = calendar.map(|((year, week), notes)| Week { year, week, notes });
    People {
        can_burn: reputation::can_burn(&scores),
        scores,
        career_karma: career.karma,
        calendar: calendar.collect(),
        contact_karma: contacts::karma_in_play(c.base.rules()),
        exchange: c.base.rules().exchange(),
    }
}

/// Contacts that qualities ask for, and augmentations an ex-convict would have lost in prison.
pub fn problems(base: &CharacterBase) -> Vec<String> {
    if base.edition != Edition::SR5 {
        return vec![];
    }
    let mut out = contacts::missing(&base.contacts, &base.qualities);
    let served = |q: &&Quality| {
        q.data
            .as_ref()
            .is_some_and(|d| !d["bonus"]["excon"].is_null())
    };
    if let Some(quality) = base.qualities.iter().find(served) {
        let taken = base.items.iter().filter(|i| {
            let grade = i.grade.as_ref().is_some_and(|g| g.name != "None");
            i.file() == "cyberware" && grade && i.field("avail").ends_with(['R', 'F'])
        });
        out.extend(taken.map(|i| {
            let (what, why) = (&i.name, &quality.name);
            format!("{why}: {what} is restricted or forbidden, so it would have been taken out")
        }));
    }
    out
}

/// Refuses what the rules don't allow. None: it is something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, String> {
    match event {
        LedgerEvent::ContactSaved {
            contact,
            karma,
            nuyen,
            ..
        } => {
            contacts::check(c, contact, *karma)?;
            if *nuyen < 0 || *nuyen > c.nuyen.max(0) {
                return Err(format!("That costs {nuyen}¥, and {}¥ is left", c.nuyen));
            }
            Ok(Some(*karma))
        }
        LedgerEvent::ContactLost { contact_id, .. } => {
            let mut all = c.base.contacts.iter();
            match all.find(|contact| contact.id == *contact_id) {
                None => Err("There is no such contact".to_string()),
                Some(contact) if contacts::is_brought(&c.base, contact) => {
                    Err(format!("{} comes with a quality", contact.name))
                }
                Some(_) => Ok(None),
            }
        }
        LedgerEvent::StreetCredBurned { points } => match c.people.can_burn {
            true if *points == reputation::BURN => Ok(None),
            true => Err(format!(
                "Street cred is burned {} points at a time",
                reputation::BURN
            )),
            false => Err("There isn't enough street cred to burn".to_string()),
        },
        LedgerEvent::ReputationChanged {
            what,
            by,
            karma,
            nuyen,
            helper,
            ..
        } => {
            if *karma < 0 || *nuyen < 0 || *nuyen > c.nuyen.max(0) {
                return Err(format!("That costs {nuyen}¥, and {}¥ is left", c.nuyen));
            }
            let helps = |k: &&Contact| k.id == *helper && k.loyalty > 1;
            if !helper.is_empty() && !c.base.contacts.iter().any(|k| helps(&k)) {
                return Err("That contact has no Loyalty to spare".to_string());
            }
            let fits = match (what, c.base.edition) {
                (Standing::StreetCred | Standing::Notoriety | Standing::PublicAwareness, e) => {
                    e != Edition::SR6
                }
                (Standing::Astral | Standing::Wild, e) => e == Edition::SR5,
                (Standing::Reputation | Standing::Heat, e) => e == Edition::SR6,
            };
            match fits {
                false => Err("This edition doesn't have that".to_string()),
                true if *by == 0 => Err("Say by how much it changes".to_string()),
                true => Ok(Some(*karma)),
            }
        }
        LedgerEvent::PathStepped { step } => {
            let name = &step.name;
            let more = heat::price(&step.data, reputation::heat(c))?;
            let more = more.ok_or(format!("{name}: not with this much Heat"))?;
            let least = paths::step(&step.data, name)?.nuyen_at_least;
            match least.saturating_add(more) {
                least if step.nuyen < least => {
                    Err(format!("{name}: it takes {least} nuyen or more"))
                }
                _ => Ok(None),
            }
        }
        LedgerEvent::WeekSaved { week } if !(1..=52).contains(&week.week) => {
            Err("A year has 52 weeks".to_string())
        }
        LedgerEvent::EntryRecorded { entry } => {
            if entry.karma == 0 && entry.nuyen == 0 {
                return Err("Say how much it was".to_string());
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}
