//! Grappling and patching someone up (core rulebook p. 111 and 119).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::arms::User;
use crate::engine::pools::Pools;

/// Tests of a grapple. The first one is that of bare hands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Grapple {
    /// Close Combat + Strength: everything after the first hold.
    pub force: i32,
    /// Strength, with the net hits of the attack on top, and against one.
    pub strength: i32,
    /// Strength + Reaction, against being hurt.
    pub resist: i32,
    /// Body + Strength, against being brought down.
    pub stand: i32,
    /// Damage of bringing someone down, before the net hits.
    pub tackle: i32,
}

/// None: the character can't fight with bare hands.
pub fn grapple(user: &User) -> Option<Sr6Grapple> {
    let kind = "Unarmed Combat";
    let pool = user.pool("Close Combat", kind, kind)?;
    let a = user.attributes;
    let [body, agility, reaction, strength] =
        [a.body, a.agility, a.reaction, a.strength].map(i32::from);
    Some(Sr6Grapple {
        force: (pool - agility + strength).max(0),
        strength,
        resist: strength + reaction,
        stand: body + strength,
        tackle: body,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Healing {
    /// Biotech + Logic. None: the character can't try.
    pub pool: Option<i32>,
    /// What a medkit on its own adds its rating to.
    pub logic: i32,
    /// Hits that the character needs as a patient, by the Essence it has.
    pub threshold: i32,
    /// Nothing was ever put in: a hit more.
    pub natural: bool,
}

/// `essence` in hundredths.
pub fn healing(pools: &Pools, logic: u8, essence: i32) -> Sr6Healing {
    let skill = pools.skills.iter().find(|s| s.name == "Biotech");
    Sr6Healing {
        pool: skill.and_then(|s| s.pool),
        logic: logic.into(),
        threshold: threshold(essence),
        natural: essence >= 600,
    }
}

/// 5 - Essence, by core rulebook p. 119. The book doesn't say what part of a point does. There is no
/// half a hit, and any part that is lost costs a whole point of Magic too (p. 38), so it is a hit more.
pub fn threshold(essence: i32) -> i32 {
    (5 - essence.max(0) / 100).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn less_essence_needs_more_hits() {
        let all = [600, 500, 499, 400, 301, 20, 0].map(threshold);
        assert_eq!(all, [0, 0, 1, 1, 2, 5, 5]);
    }
}
