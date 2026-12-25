//! Cyberlimbs: a limb has its own Strength and Agility (and Body in SR4), and the character uses the average over
//! all limbs. See section 3 of `docs/parity/effects-sr4.md` and
//! `effects-sr5.md`.

use serde_json::Value;

use super::effects::{Effect, EffectKind};
use crate::model::edition::Edition;

/// Attribute value of a limb with no customization.
pub const STANDARD_LIMB: i32 = 3;
/// Default house-rule cap on enhancement of one limb attribute (SR5).
pub const DEFAULT_ENHANCEMENT_CAP: i32 = 4;

/// One attribute of an installed limb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimbAttribute {
    /// Rating of the best customization, if any. Replaces the standard value.
    pub customized: Option<i32>,
    /// Rating of the best enhancement, or 0. Adds on top.
    pub enhanced: i32,
    /// How many of the character's limbs this covers.
    pub slots: u32,
}

impl LimbAttribute {
    pub(super) fn value(self, natural_max: i32, augmented_max: i32, edition: Edition) -> i32 {
        if edition == Edition::SR4 {
            // SR4 only caps the final average.
            return self.customized.unwrap_or(STANDARD_LIMB) + self.enhanced;
        }
        let base = self.customized.unwrap_or(STANDARD_LIMB).min(natural_max);
        (base + self.enhanced.min(DEFAULT_ENHANCEMENT_CAP)).min(augmented_max)
    }
}

/// Average an attribute over cyberlimbs and natural limbs. SR5 rounds up, SR4 down.
pub fn average(
    natural_limb: i32,
    limbs: &[LimbAttribute],
    limb_count: u32,
    natural_max: i32,
    augmented_max: i32,
    edition: Edition,
) -> i32 {
    let replaced: u32 = limbs.iter().map(|l| l.slots).sum();
    if replaced == 0 {
        return natural_limb;
    }
    // Extra limbs widen the average instead of leaving a negative number of natural ones.
    let count = i64::from(limb_count.max(replaced));
    let sum: i64 = limbs
        .iter()
        .map(|l| i64::from(l.value(natural_max, augmented_max, edition)) * i64::from(l.slots))
        .sum::<i64>()
        + i64::from(natural_limb) * (count - i64::from(replaced));
    let round_up = if edition == Edition::SR4 {
        0
    } else {
        count - 1
    };
    ((sum + round_up).div_euclid(count) as i32).min(augmented_max)
}

/// Cyber-Singularity Seeker: every second full cyberlimb, up to four, helps its attributes.
pub fn seeker_effects(effects: &[Effect], full_limbs: u32) -> Vec<Effect> {
    let steps = f64::from((full_limbs / 2).min(2));
    if steps == 0.0 {
        return vec![];
    }
    effects
        .iter()
        .filter(|e| e.kind == EffectKind::LimbSynergy)
        .map(|e| {
            if e.name == "BOX" {
                Effect::new(EffectKind::PhysicalMonitor, "", -3.0 * steps)
            } else {
                let mut bonus = Effect::new(EffectKind::Attribute, e.name.clone(), steps);
                bonus.aug = steps;
                bonus
            }
        })
        .collect()
}

/// Read a limb attribute from the names and ratings of the parts installed in the limb.
pub fn from_parts<'a>(
    attribute: &str,
    slots: u32,
    parts: impl IntoIterator<Item = (&'a str, i32)>,
) -> LimbAttribute {
    let mut limb = LimbAttribute {
        customized: None,
        enhanced: 0,
        slots,
    };
    for (name, rating) in parts {
        if !name.contains(attribute) {
            continue;
        }
        if name.starts_with("Customized") || name.starts_with("Cyberlimb Customization") {
            limb.customized = limb.customized.max(Some(rating));
        } else if name.starts_with("Enhanced") || name.starts_with("Cyberlimb Augmentation") {
            limb.enhanced = limb.enhanced.max(rating);
        }
    }
    limb
}

/// The seeker attributes listed in a `<cyberseeker>` tag.
pub(super) fn seeker_name(node: &Value) -> Option<&str> {
    node.as_str().map(str::trim).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limb(customized: Option<i32>, enhanced: i32) -> LimbAttribute {
        LimbAttribute {
            customized,
            enhanced,
            slots: 1,
        }
    }

    #[test]
    fn one_limb_is_averaged_with_five_natural_ones() {
        let arm = [limb(Some(5), 3)];
        assert_eq!(average(2, &arm, 6, 6, 10, Edition::SR5), 3); // 18 / 6
        assert_eq!(average(3, &arm, 6, 6, 10, Edition::SR5), 4); // 23 / 6 up
        assert_eq!(average(3, &arm, 6, 6, 10, Edition::SR4), 3); // 23 / 6 down
    }

    #[test]
    fn plain_limbs_use_the_standard_value_and_caps_apply() {
        assert_eq!(average(1, &[limb(None, 0); 4], 6, 6, 10, Edition::SR5), 3); // 14 / 6
        assert_eq!(
            average(1, &[limb(Some(9), 9); 6], 6, 6, 10, Edition::SR5),
            10
        );
        assert_eq!(average(4, &[], 6, 6, 10, Edition::SR5), 4);
    }

    #[test]
    fn sr4_limbs_are_capped_only_as_an_average() {
        let limbs = [limb(Some(9), 6); 3];
        assert_eq!(average(2, &limbs, 6, 6, 9, Edition::SR4), 8); // 51 / 6
        assert_eq!(average(2, &limbs, 6, 6, 9, Edition::SR5), 6); // 33 / 6 up
    }

    #[test]
    fn parts_are_read_by_name() {
        let l = from_parts(
            "Agility",
            1,
            [
                ("Customized Agility", 6),
                ("Enhanced Agility", 3),
                ("Customized Strength", 9),
                ("Armor", 2),
            ],
        );
        assert_eq!(l, limb(Some(6), 3));
    }

    #[test]
    fn seeker_rewards_pairs_of_limbs() {
        let seeker = [
            Effect::new(EffectKind::LimbSynergy, "WIL", 0.0),
            Effect::new(EffectKind::LimbSynergy, "BOX", 0.0),
        ];
        assert!(seeker_effects(&seeker, 1).is_empty());
        let four = seeker_effects(&seeker, 5);
        assert_eq!((four[0].value, four[1].value), (2.0, -6.0));
    }
}
