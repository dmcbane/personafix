//! What the book's text says about magical things, as far as it comes down to numbers: `magic` in
//! their data. What isn't known here is an error.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use super::{foci::Use, mentors::Mentor};
use crate::model::said::Said;
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct MagicRules {
    // -- Adept powers --
    /// Skills for which each level costs what the data says. The others take `points_otherwise`.
    pub skills_at_points: Vec<String>,
    /// Hundredths of a power point.
    pub points_otherwise: i32,
    /// Drain once it ends, for each level.
    pub drain_per_level: i32,
    /// Initiative while it lasts, for each level.
    pub initiative_per_level: i32,
    /// Magic and its level are rolled to use it.
    pub rolled: bool,
    // -- Spells --
    /// It covers an area, though its range doesn't say so.
    pub covers_area: bool,
    /// It can be cast on an area instead of someone.
    pub can_cover_area: bool,
    pub shift_area: bool,
    /// Drain for each net hit used beyond the first.
    pub drain_per_hit: i32,
    /// Added to Magic for the attack rating at each range. None: it doesn't reach that far.
    pub attack_ratings: Vec<Option<i32>>,
    /// Of a ritual: the category of the spells it is used with. "": any, or none.
    pub ritual_of: String,

    // -- Preparations of spells --
    /// Points of damage added when it was made.
    pub amp_up: i32,
    /// How often its area was increased.
    pub more_area: i32,
    // -- Metamagics --
    /// The grade is added to the dice that resist drain.
    pub drain_dice: bool,
    /// The grade is added to the dice that shield others from spells.
    pub shield_dice: bool,
    pub power_points: i32,
    /// It can be learned more than once.
    pub repeatable: bool,
    // -- Foci --
    /// What each type of it helps with. The choice is written "type: kind of spell or spirit".
    /// "": there is only one type.
    pub focus: BTreeMap<String, Use>,
    /// It is spent, by the dram, on other magic (p. 153).
    pub reagents: bool,

    // -- Qualities --
    /// Ids of the metamagics that it rules out.
    pub forbids: Vec<String>,
    /// Spells for each level that can be sustained without losing dice, up to this drain.
    pub sustains: i32,
    pub sustains_drain: i32,
    /// Dice more that each spell that is kept up takes.
    pub sustain_penalty: i32,
    /// It brings a mentor spirit.
    pub has_mentor: bool,
    // -- Mentor spirits --
    pub mentor: Option<Mentor>,
}

pub fn rules(data: Option<&Value>, name: &str) -> Result<MagicRules, Said> {
    match data.and_then(|d| d.get("magic")) {
        None => Ok(MagicRules::default()),
        Some(rules) => MagicRules::deserialize(rules).map_err(|e| {
            say!(
                "{name}: its rules can't be read: {problem}",
                name,
                problem = e.to_string()
            )
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rules_that_are_not_known_are_errors() {
        assert_eq!(rules(None, "Glow"), Ok(MagicRules::default()));
        let data = json!({"magic": {"sparkle": 2}});
        assert!(rules(Some(&data), "Glow").unwrap_err().starts_with("Glow"));
    }
}
