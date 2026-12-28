//! What others think of a character, whom it knows, and its calendar.

pub mod contacts;
pub mod heat;
pub mod reputation;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::downtime::Downtime;
use crate::engine::effects::EffectKind;
use crate::engine::habits::HabitSheet;
use crate::engine::sr6_arts::paths::{self, StepTaken};
use crate::ledger::events::LedgerEvent;
use crate::model::said::{Said, name};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    contacts::Contact,
    edition::Edition,
    people::{Standing, Week},
    qualities::Quality,
};
use crate::say;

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
    /// Nuyen that comes in every month, from a job or a trust fund.
    #[serde(default)]
    pub income: i32,
    /// What was learned since the last run. None: no run was written down.
    #[serde(default)]
    pub downtime: Option<Downtime>,
    /// SR6: favours of this month and week, by contact. Empty without a calendar.
    #[serde(default)]
    pub favors: BTreeMap<String, Favors>,
    /// SR6: what more Connection takes, by the id of the contact.
    #[serde(default)]
    pub helping: BTreeMap<String, contacts::Helping>,
    /// SR6: what groups ask for every month, by their id.
    #[serde(default)]
    pub dues: BTreeMap<String, contacts::Dues>,
    /// SR4 and SR5: what can hook it, or has.
    #[serde(default)]
    pub habits: Vec<HabitSheet>,
}

/// SR6: what became of a contact's favours lately (Companion p. 173-175).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Favors {
    /// Asked for this month. More than Loyalty is too many.
    pub used: i32,
    /// Bought this week. There is one a week.
    pub bought: i32,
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
    /// Favours of contacts, with the week it was.
    pub favors: Vec<(String, (i32, u8), Favors)>,
}

/// Which of the year's twelve months a week is in.
fn month((year, week): (i32, u8)) -> (i32, u8) {
    // 13 weeks are three of them.
    (year, (week.clamp(1, 52) - 1) * 3 / 13)
}

impl Career {
    /// The latest week there is. Notes on earlier ones can be changed at any time.
    pub fn now(&self) -> Option<(i32, u8)> {
        self.weeks.keys().next_back().copied()
    }

    /// A contact changed. Favours that became Loyalty weren't asked for.
    pub fn contact(&mut self, old: &Contact, new: &Contact) {
        let Some(now) = self.now() else {
            return;
        };
        let more = new.favors.saturating_sub(old.favors);
        let lately = Favors {
            used: if new.loyalty > old.loyalty {
                0
            } else {
                (-more).max(0)
            },
            // Those that come with more Connection weren't bought.
            bought: if new.connection > old.connection {
                0
            } else {
                more.max(0)
            },
        };
        if lately != Favors::default() {
            self.favors.push((new.id.clone(), now, lately));
        }
    }

    /// Of this month and this week.
    fn favors_now(&self) -> BTreeMap<String, Favors> {
        let mut out: BTreeMap<String, Favors> = BTreeMap::new();
        let Some(now) = self.now() else {
            return out;
        };
        for (id, week, one) in &self.favors {
            let sum = out.entry(id.clone()).or_default();
            if month(*week) == month(now) {
                sum.used += one.used;
            }
            if *week == now {
                sum.bought += one.bought;
            }
        }
        out
    }

    fn change(&mut self, what: Standing, faction: &str, by: i32) {
        let total = self.changes.entry((what, faction.to_string())).or_default();
        *total = total.saturating_add(by);
        // Nobody is hunted less than not at all.
        if what == Standing::Heat {
            *total = (*total).max(0);
        }
    }

    /// SR6: heat that reaches a multiple of 10 with one faction is heard of by all others that
    /// there are scores for (Companion p. 191). It goes no further than that.
    fn spread(&mut self, faction: &str, before: i32) {
        let key = (Standing::Heat, faction.to_string());
        let now = self.changes.get(&key).copied().unwrap_or(0);
        let reached = now.div_euclid(10) - before.div_euclid(10);
        if faction.is_empty() || reached <= 0 {
            return;
        }
        let named = self.changes.keys().map(|(_, name)| name.clone());
        let others: BTreeSet<String> = named.filter(|n| !n.is_empty() && n != faction).collect();
        for other in others {
            self.change(Standing::Heat, &other, reached);
        }
    }

    /// What a step of a quality path does to heat.
    pub fn step(&mut self, step: &StepTaken) -> Result<(), Said> {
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
                what,
                by,
                faction,
                spreads,
                ..
            } => {
                let key = (*what, faction.clone());
                let before = self.changes.get(&key).copied().unwrap_or(0);
                self.change(*what, faction, *by);
                if *spreads && *what == Standing::Heat {
                    self.spread(faction, before);
                }
            }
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
    let favors = career.favors_now();
    let sixth = c.base.edition == Edition::SR6;
    let contacts = || c.base.contacts.iter().filter(|_| sixth);
    let helping = contacts().filter_map(|c| Some((c.id.clone(), contacts::helping(c)?)));
    let helping = helping.collect();
    let groups = contacts().filter(|c| c.group);
    let dues = groups.map(|c| (c.id.clone(), contacts::dues(c))).collect();
    let calendar = career.weeks.into_iter();
    let calendar = calendar.map(|((year, week), notes)| Week { year, week, notes });
    People {
        can_burn: reputation::can_burn(&scores),
        scores,
        career_karma: career.karma,
        calendar: calendar.collect(),
        contact_karma: contacts::karma_in_play(c.base.rules()),
        exchange: c.base.rules().exchange(),
        income: income(c),
        downtime: None,
        favors,
        helping,
        dues,
        habits: vec![],
    }
}

/// Fame raises only what work pays.
fn income(c: &ComputedCharacter) -> i32 {
    let of = |kind| c.effects.iter().filter(move |e| e.kind == kind);
    let fame = of(EffectKind::Wages).map(|e| e.value).fold(1.0, f64::max);
    let each = of(EffectKind::Income).map(|e| match e.name.as_str() {
        "job" => e.value * fame,
        _ => e.value,
    });
    each.sum::<f64>() as i32
}

/// Contacts that qualities ask for, and augmentations an ex-convict would have lost in prison.
pub fn problems(base: &CharacterBase) -> Vec<Said> {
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
            say!(
                "{why}: {what} is restricted or forbidden, so it would have been taken out",
                why = name("qualities/qualities", &quality.name),
                what = name(&i.kind, &i.name)
            )
        }));
    }
    out
}

/// Refuses what the rules don't allow. None: it is something else.
pub fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let dear = |nuyen: &i64| {
        say!(
            "That costs {nuyen}¥, and {left}¥ is left",
            nuyen,
            left = c.nuyen
        )
    };
    match event {
        LedgerEvent::ContactSaved {
            contact,
            karma,
            nuyen,
            ..
        } => {
            contacts::check(c, contact, *karma)?;
            contacts::check_helping(c, contact, *karma, *nuyen)?;
            if *nuyen < 0 || *nuyen > c.nuyen.max(0) {
                return Err(dear(nuyen));
            }
            Ok(Some(*karma))
        }
        LedgerEvent::ContactLost { contact_id, .. } => {
            let mut all = c.base.contacts.iter();
            match all.find(|contact| contact.id == *contact_id) {
                None => Err(say!("There is no such contact")),
                Some(contact) if contacts::is_brought(&c.base, contact) => Err(say!(
                    "{name} comes with a quality",
                    name = contact.name.as_str()
                )),
                Some(_) => Ok(None),
            }
        }
        LedgerEvent::StreetCredBurned { points } => match c.people.can_burn {
            true if *points == reputation::BURN => Ok(None),
            true => Err(say!(
                "Street cred is burned {points} points at a time",
                points = reputation::BURN
            )),
            false => Err(say!("There isn't enough street cred to burn")),
        },
        LedgerEvent::ReputationChanged {
            what,
            by,
            karma,
            nuyen,
            helper,
            faction,
            spent,
            ..
        } => {
            if *karma < 0 || *nuyen < 0 || *nuyen > c.nuyen.max(0) {
                return Err(dear(nuyen));
            }
            let helps = |k: &&Contact| k.id == *helper && k.loyalty > 1;
            if !helper.is_empty() && !c.base.contacts.iter().any(|k| helps(&k)) {
                return Err(say!("That contact has no Loyalty to spare"));
            }
            let fits = match (what, c.base.edition) {
                (Standing::StreetCred | Standing::Notoriety | Standing::PublicAwareness, e) => {
                    e != Edition::SR6
                }
                (Standing::Astral | Standing::Wild, e) => e == Edition::SR5,
                (Standing::Reputation, Edition::SR5) if faction.is_empty() => {
                    return Err(say!("Say which faction it is"));
                }
                (Standing::Reputation, e) => e != Edition::SR4,
                (Standing::Heat, e) => e == Edition::SR6,
            };
            if fits && *spent {
                reputation::spend(c, *what, faction, *by)?;
            }
            match fits {
                false => Err(say!("This edition doesn't have that")),
                true if *by == 0 => Err(say!("Say by how much it changes")),
                true => Ok(Some(*karma)),
            }
        }
        LedgerEvent::PathStepped { step } => {
            let called = || name("", &step.name);
            let more = heat::price(&step.data, reputation::heat(c))?;
            let more =
                more.ok_or_else(|| say!("{name}: not with this much Heat", name = called()))?;
            let least = paths::step(&step.data, &step.name)?.nuyen_at_least;
            match least.saturating_add(more) {
                least if step.nuyen < least => Err(say!(
                    "{name}: it takes {least} nuyen or more",
                    name = called(),
                    least
                )),
                _ => Ok(None),
            }
        }
        LedgerEvent::WeekSaved { week } if !(1..=52).contains(&week.week) => {
            Err(say!("A year has 52 weeks"))
        }
        LedgerEvent::EntryRecorded { entry } => {
            if entry.karma == 0 && entry.nuyen == 0 {
                return Err(say!("Say how much it was"));
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}
