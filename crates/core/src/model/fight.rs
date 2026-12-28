//! A fight as the game master keeps it. The order of actions is worked out in `src/fight.ts` of the
//! app, as everything about turns is.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    chase::Chase,
    host::{Host, Ic},
    opponent::Opponent,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Fight {
    /// The combat turn, or round in SR6. 0: it hasn't begun.
    pub round: u32,
    /// Always 1 in SR6.
    pub pass: u32,
    pub fighters: Vec<Fighter>,
    pub squads: Vec<Squad>,
    /// Characters of the campaign that the game master plays against the group. It outlasts the
    /// fight.
    pub foes: Vec<String>,
    /// Where the fight is in the Matrix.
    pub host: Option<Host>,
    pub chase: Option<Chase>,
}

/// Opponents that act as one group: they share their Edge and one roll for Initiative.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Squad {
    pub id: String,
    pub name: String,
    /// The Professional Rating.
    pub rating: u32,
    /// How many there were, with those who are gone.
    pub size: u32,
    pub edge_spent: u32,
    /// The round in which they last used Edge: once in each is all that SR6 allows.
    pub edge_round: u32,
}

/// Someone who takes part.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Fighter {
    pub id: String,
    pub name: String,
    /// On the other side.
    pub against: bool,
    /// One of the campaign's characters: its numbers and its damage are read from there, and those
    /// below aren't used.
    pub character: Option<String>,
    /// A copy that someone else has sent to a hub. It can only be read, so what counts here is
    /// typed by the game master.
    pub hub: Option<HubCopy>,
    /// Where a character of the campaign acts, such as in the Matrix. "": in the physical world.
    pub place: String,
    pub initiative: i32,
    /// Initiative Dice, or Initiative Passes in SR4.
    pub dice: u32,
    /// These three break a tie.
    pub edge: u32,
    pub reaction: u32,
    pub intuition: u32,
    pub physical_boxes: u32,
    /// 0: there is only one monitor.
    pub stun_boxes: u32,
    pub physical: u32,
    pub stun: u32,
    /// What the dice added to the initiative in this turn. None: not rolled yet.
    pub rolled: Option<i32>,
    /// In this pass.
    pub acted: bool,
    /// Out of the fight, though still in the list.
    pub out: bool,
    pub notes: String,
    /// The [`Squad`] it belongs to.
    pub squad: Option<String>,
    pub lieutenant: bool,
    /// Its own copy, which can be changed in the fight.
    pub block: Option<Opponent>,
    /// A program of the [`Host`]: its numbers follow from that.
    pub ic: Option<Ic>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct HubCopy {
    pub hub: String,
    pub id: String,
}
