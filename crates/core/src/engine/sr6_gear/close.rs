//! Grappling and patching someone up (core rulebook p. 111 and 119).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{arms::User, data::rules, essence::cost};
use crate::engine::pools::{Pool, Pools};
use crate::model::said::{self, Said};
use crate::model::{
    attributes::Attributes, character::CharacterBase, items::OwnedItem, rule_table::Rule,
};
use crate::say;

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
    /// An optional rule: how skill with implants treats someone. None: it isn't in use.
    #[serde(default)]
    pub ports: Option<Sr6Ports>,
    /// An optional rule: Essence in bioware makes nothing harder, in hundredths.
    #[serde(default)]
    pub bioware: Option<i32>,
}

/// Treating the implants instead of the flesh (Companion p. 145).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Ports {
    /// With the better of the two specializations. None: the character can't try.
    pub pool: Option<i32>,
    /// Hits that the character needs as a patient.
    pub threshold: i32,
}

/// What specializes in implants.
const PORTS: [&str; 2] = ["Biotechnology", "Cybertechnology"];

pub fn healing(base: &CharacterBase, now: &Attributes, pools: &Pools) -> Sr6Healing {
    let skill = pools.skills.iter().find(|s| s.name == "Biotech");
    let pool = skill.and_then(|s| s.pool);
    let rules = base.rules();
    let essence = now.essence;
    let ware = || base.items.iter().filter(|i| i.is_ware());
    let grown = ware().filter(|i| i.kind.starts_with("bioware/"));
    let grown = grown.map(|i| cost(i).unwrap_or(0));
    let bioware = rules.on(Rule::BiowareHeals).then(|| grown.sum::<i32>());
    let ports = rules.on(Rule::HealingPorts).then(|| {
        let own = skill.into_iter().flat_map(|s| &s.specializations);
        let own = own.filter(|s| PORTS.contains(&s.name.as_str()));
        let more = own.map(|s| i32::from(s.bonus)).max().unwrap_or(0);
        Sr6Ports {
            pool: pool.map(|p| p + more),
            threshold: essence.max(0) / 100,
        }
    });
    Sr6Healing {
        pool,
        logic: now.logic.into(),
        threshold: threshold(essence.saturating_add(bioware.unwrap_or(0))),
        // Who trained for it can have augmentations and all Essence.
        natural: essence >= 600 && (base.purchases.sr6.transhuman == 0 || ware().next().is_none()),
        ports,
        bioware,
    }
}

/// 5 - Essence, by core rulebook p. 119. A part of a hit doesn't count: the example in the Companion
/// (p. 145) takes 1.5 for 1.
pub fn threshold(essence: i32) -> i32 {
    ((500 - essence.max(0)) / 100).max(0)
}

/// Where someone lives changes how they heal (Companion p. 145). The best place counts.
pub fn rest(base: &CharacterBase, pools: &mut Pools) {
    if !base.rules().on(Rule::LifestyleHealing) {
        return;
    }
    let homes = base.items.iter();
    let homes = homes.filter(|i| i.file() == "lifestyles" && i.in_use());
    let dice = |home: &OwnedItem| rules(home).ok()?.healing_dice;
    let Some(dice) = homes.filter_map(dice).max() else {
        return;
    };
    let healing = |t: &&mut Pool| t.name.starts_with("Healing:");
    for test in pools.tests.iter_mut().filter(healing) {
        test.bonus += dice;
        test.value = (test.value + dice).max(0);
    }
}

/// Homes that don't say how someone heals there, if that matters.
pub fn untold(base: &CharacterBase) -> Vec<Said> {
    if !base.rules().on(Rule::LifestyleHealing) {
        return vec![];
    }
    let homes = base.items.iter();
    let homes = homes.filter(|i| i.file() == "lifestyles" && i.in_use());
    // What can't be read is reported with everything else about it.
    let silent = homes.filter(|i| rules(i).is_ok_and(|r| r.healing_dice.is_none()));
    let note = |i: &OwnedItem| {
        say!(
            "{name}: the game data doesn't say how it changes healing",
            name = said::name(&i.kind, &i.name)
        )
    };
    silent.map(note).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn less_essence_needs_more_hits() {
        let all = [600, 500, 499, 400, 301, 20, 0].map(threshold);
        assert_eq!(all, [0, 0, 0, 1, 1, 4, 5]);
        // Companion p. 145
        assert_eq!(threshold(100 + 250), 1);
    }
}
