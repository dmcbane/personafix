//! What learning magic costs in play beyond spells and grades, and belonging to a magical group.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{magic, pools::attribute};
use crate::ledger::events::LedgerEvent;
use crate::model::said::Said;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    magic::MagicTradition,
    rule_table::Rule,
};
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MagicPrices {
    /// A metamagic, art or echo beyond one a grade.
    pub lesson: i32,
    pub enhancement: i32,
    /// Another power point of a mystic adept, in creation.
    pub power_point: i32,
    /// None: it can't be had in play.
    pub power_point_in_play: Option<i32>,
    pub join_group: i32,
    pub leave_group: i32,
}

/// Technomancers join a network for nothing.
fn group(base: &CharacterBase, rule: Rule) -> i32 {
    match base.attributes.magic {
        Some(_) => base.rules().get(rule),
        None => 0,
    }
}

/// Karma of a new character for the group it belongs to.
pub fn membership_karma(base: &CharacterBase) -> i32 {
    match base.purchases.group_member {
        true => group(base, Rule::JoinGroupKarma),
        false => 0,
    }
}

pub fn of(c: &ComputedCharacter) -> MagicPrices {
    let rules = c.base.rules();
    let power_point = rules.get(Rule::PowerPointKarma);
    MagicPrices {
        lesson: rules.get(Rule::MetamagicKarma),
        enhancement: rules.get(Rule::EnhancementKarma),
        power_point,
        // In SR4 it is a share of Magic, which costs nothing.
        power_point_in_play: match c.base.edition {
            Edition::SR4 => Some(0),
            // It is raised as any attribute.
            _ if rules.on(Rule::SecondMagic) => {
                Some(rules.get(Rule::AttributeKarma) * (magic::adept_points(c) + 1))
            }
            _ => rules.on(Rule::PowerPointsInPlay).then_some(power_point),
        },
        join_group: group(&c.base, Rule::JoinGroupKarma),
        leave_group: group(&c.base, Rule::LeaveGroupKarma),
    }
}

/// The price of a power point or of a group, if the rules allow it as the event says. None: the
/// event is about something else.
pub(super) fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let base = &c.base;
    let (what, right, says) = match event {
        LedgerEvent::PowerPointsChanged { points, karma_cost } => {
            if base.magic_tradition != Some(MagicTradition::MysticAdept) {
                return Err(say!("Only a mystic adept has power points to choose"));
            }
            let price = of(c).power_point_in_play;
            let price = price.ok_or_else(|| say!("Power points can only be bought in creation"))?;
            let have = magic::adept_points(c);
            if base.edition != Edition::SR4 && i32::from(*points) != have + 1 {
                return Err(say!(
                    "Power points go from {have} to {next}",
                    have,
                    next = have + 1
                ));
            }
            let most = match base.rules().on(Rule::SecondMagic) {
                true => magic::second_magic_most(base),
                false => attribute(c, "MAG"),
            };
            if i32::from(*points) > most {
                return Err(say!("There can't be more than {most}", most));
            }
            (
                say!("A power point costs {karma} karma", karma = price),
                price,
                *karma_cost,
            )
        }
        LedgerEvent::GroupMembershipChanged { member, karma_cost } => {
            if base.magic_tradition.is_none() {
                return Err(say!("Only the Awakened and technomancers join such groups"));
            }
            if *member == base.purchases.group_member {
                return Err(say!("That is so already"));
            }
            let prices = of(c);
            match member {
                true => {
                    let right = prices.join_group;
                    (
                        say!("Joining costs {karma} karma", karma = right),
                        right,
                        *karma_cost,
                    )
                }
                false => {
                    let right = prices.leave_group;
                    (
                        say!("Leaving costs {karma} karma", karma = right),
                        right,
                        *karma_cost,
                    )
                }
            }
        }
        _ => return Ok(None),
    };
    match says == right {
        true => Ok(Some(right)),
        false => Err(what),
    }
}
