//! How Edge comes and goes in SR6 at a table with optional rules (Companion p. 143-144).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::sr6_traits::play::Sr6Reminder;
use crate::model::{character::CharacterBase, rule_table::Rule};

/// Qualities for less than this give Edge that doesn't last.
const CHEAP: i32 = 8;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Edge {
    /// What can be gained in a round, or for a test.
    pub most: u32,
    pub per_test: bool,
    /// It is back with every scene.
    pub by_scene: bool,
    /// What is too much goes into the team's bank.
    pub bank: bool,
    /// A point can be a die instead, and a die a point.
    pub as_dice: bool,
    /// The optional Edge actions are in use.
    pub actions: bool,
}

pub fn of(base: &CharacterBase) -> Sr6Edge {
    let rules = base.rules();
    let per_test = rules.on(Rule::EdgePerTest);
    Sr6Edge {
        // Core rulebook p. 45
        most: if per_test { 3 } else { 2 },
        per_test,
        by_scene: rules.on(Rule::EdgeByScene),
        bank: rules.on(Rule::EdgeBank),
        as_dice: rules.on(Rule::EdgeAsDice),
        actions: rules.on(Rule::EdgeActions),
    }
}

/// Marks the Edge that cheap qualities give.
pub fn mark(base: &CharacterBase, all: &mut [Sr6Reminder]) {
    if !base.rules().on(Rule::CheapEdge) {
        return;
    }
    for reminder in all.iter_mut().filter(|r| r.edge > 0) {
        let mut qualities = base.qualities.iter();
        reminder.fleeting =
            qualities.any(|q| q.name == reminder.source && (1..CHEAP).contains(&q.cost));
    }
}
