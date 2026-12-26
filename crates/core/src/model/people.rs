//! What a character's career leaves behind: entries of its accounts, its calendar and its standing.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Karma or nuyen gained (positive) or spent (negative).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Entry {
    /// "2079-03-01" or with a time after it. Empty: when it was written down.
    pub date: String,
    pub reason: String,
    pub karma: i32,
    pub nuyen: i64,
    /// Given back, so it isn't earned.
    pub refund: bool,
    /// Counts as earned in any case.
    pub earned: bool,
}

/// What others think of the character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Standing {
    StreetCred,
    Notoriety,
    PublicAwareness,
    Astral,
    Wild,
    /// SR6.
    Reputation,
    /// SR6: how hard the law and others look for the character.
    Heat,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Week {
    pub year: i32,
    /// 1 to 52.
    pub week: u8,
    pub notes: String,
}
