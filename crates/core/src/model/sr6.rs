//! What the SR6 priority table and qualities give, as read from the game data.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    magic::MagicTradition,
    priority::PriorityLevel,
    qualities::{Quality, QualityType},
    said::Said,
};
use crate::say;

/// The columns of the priority table that no other field holds. Saved with the character.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Priorities {
    pub attribute_points: BTreeMap<PriorityLevel, i32>,
    pub skill_points: BTreeMap<PriorityLevel, i32>,
    /// A level without any is for the mundane.
    pub talents: BTreeMap<PriorityLevel, Vec<Sr6Talent>>,
}

/// A kind of magic or Resonance, and the rating it starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Talent {
    pub tradition: MagicTradition,
    pub rating: u8,
}

impl Sr6Priorities {
    /// The starting Magic or Resonance. None: not to be had at this level.
    pub fn talent(&self, level: PriorityLevel, tradition: MagicTradition) -> Option<u8> {
        let talents = self.talents.get(&level)?;
        let found = talents.iter().find(|t| t.tradition == tradition)?;
        Some(found.rating)
    }
}

/// What a quality does that the app can work out: its data's `effects`. The number fields count
/// once for each level.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Sr6Effects {
    /// Added to the highest rank of the chosen skill.
    pub skill_maximum: i32,
    /// Added to the highest rating of the chosen attribute.
    pub attribute_maximum: i32,
    pub physical_boxes: i32,
    pub defense_rating: i32,
    /// What one karma buys at creation.
    pub nuyen_per_karma: i64,
    /// The chosen skill can't be learned.
    pub no_ranks: bool,
    /// How many attributes, and skills, a new character may have at their highest. None: no change.
    pub attributes_at_maximum: Option<usize>,
    pub skills_at_maximum: Option<usize>,
    /// Added to the highest rating of attributes, by their field.
    pub maxima: BTreeMap<String, i32>,
    /// The physical monitor has 6 boxes and half of Body, rounded down.
    pub small_monitor: bool,
    /// Augmentations take this many times the Essence.
    pub essence_times: Option<i32>,
    /// Hundredths of Essence that further augmentations don't take, once there is no more left
    /// than the other says.
    pub essence_free: i32,
    pub essence_at_most: i32,
    pub loyalty_maximum: Option<u8>,
    /// Karma for a new language, and for each further level.
    pub language_karma: Option<(i32, i32)>,
    pub language_levels: Option<u8>,
}

/// Err: the data has effects that aren't known.
pub fn effects(quality: &Quality) -> Result<Sr6Effects, Said> {
    let Some(effects) = quality.data.as_ref().and_then(|d| d.get("effects")) else {
        return Ok(Sr6Effects::default());
    };
    let mut e: Sr6Effects = serde_json::from_value(effects.clone()).map_err(|e| {
        say!(
            "{name}: its effects can't be read: {problem}",
            name = quality.said(),
            problem = e.to_string()
        )
    })?;
    let levels = i32::from(quality.level.max(1));
    e.skill_maximum *= levels;
    e.attribute_maximum *= levels;
    e.physical_boxes *= levels;
    e.defense_rating *= levels;
    e.essence_free *= levels;
    e.maxima.values_mut().for_each(|by| *by *= levels);
    Ok(e)
}

/// Karma for gaining a quality in play, or for getting rid of a negative one. Core p. 69.
pub fn quality_price(quality: &Quality, removing: bool) -> Option<i32> {
    match (quality.quality_type, removing) {
        (QualityType::Positive, false) | (QualityType::Negative, true) => {
            Some(2 * quality.cost.abs())
        }
        // The gamemaster can give or take these, for nothing.
        (QualityType::Negative, false) | (QualityType::Positive, true) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn quality(level: u8, data: serde_json::Value) -> Quality {
        Quality {
            name: "Rubbery".to_string(),
            level,
            data: Some(data),
            ..Default::default()
        }
    }

    #[test]
    fn effects_count_once_for_each_level() {
        let e = effects(&quality(3, json!({"effects": {"physicalBoxes": 2}}))).unwrap();
        assert_eq!(e.physical_boxes, 6);
        let e = effects(&quality(0, json!({"effects": {"skillMaximum": 1}}))).unwrap();
        assert_eq!(e.skill_maximum, 1);
        assert_eq!(effects(&quality(0, json!({}))), Ok(Sr6Effects::default()));
    }

    #[test]
    fn effects_the_app_does_not_know_are_errors() {
        assert!(effects(&quality(1, json!({"effects": {"laserEyes": 1}}))).is_err());
    }

    #[test]
    fn play_doubles_the_price_of_qualities() {
        let mut q = quality(0, json!({}));
        q.cost = 7;
        assert_eq!(quality_price(&q, false), Some(14));
        assert_eq!(quality_price(&q, true), None);
        q.quality_type = QualityType::Negative;
        q.cost = -4;
        assert_eq!(quality_price(&q, false), None);
        assert_eq!(quality_price(&q, true), Some(8));
    }
}
