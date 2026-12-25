//! SR5 Priority system helpers for character creation.
//!
//! A priority level (A-E) is assigned to each category (Metatype, Attributes, Magic/Resonance,
//! Skills, Resources). Which levels are allowed depends on the build settings.

use crate::model::{
    attributes::{Metatype, PriorityGrant, RacialLimits},
    build::{BuildMethod, BuildSettings},
    character::CharacterDraft,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    qualities::QualityType,
};

/// Attribute points granted by each priority level.
pub fn attribute_points(level: PriorityLevel) -> i32 {
    match level {
        PriorityLevel::A => 24,
        PriorityLevel::B => 20,
        PriorityLevel::C => 16,
        PriorityLevel::D => 14,
        PriorityLevel::E => 12,
    }
}

/// Skill points granted: (individual_skill_points, skill_group_points).
pub fn skill_points(level: PriorityLevel) -> (i32, i32) {
    match level {
        PriorityLevel::A => (46, 10),
        PriorityLevel::B => (36, 5),
        PriorityLevel::C => (28, 2),
        PriorityLevel::D => (22, 0),
        PriorityLevel::E => (18, 0),
    }
}

/// What a core metatype gets at each metatype priority: special attribute points to raise Edge,
/// Magic or Resonance. Other metatypes and metavariants bring theirs from the game data.
pub fn core_metatype_grants(metatype: &Metatype) -> Vec<PriorityGrant> {
    use PriorityLevel::{A, B, C, D, E};
    let points: &[(PriorityLevel, i32)] = match metatype {
        Metatype::Human => &[(A, 9), (B, 7), (C, 5), (D, 3), (E, 1)],
        Metatype::Elf => &[(A, 8), (B, 6), (C, 3), (D, 0)],
        Metatype::Dwarf => &[(A, 7), (B, 4), (C, 1)],
        Metatype::Ork => &[(A, 7), (B, 4), (C, 0)],
        Metatype::Troll => &[(A, 5), (B, 0)],
        Metatype::Other(_) => &[],
    };
    points
        .iter()
        .map(|&(level, special_points)| PriorityGrant {
            level,
            special_points,
            karma: 0,
        })
        .collect()
}

/// Starting Magic or Resonance for a tradition at a priority level. None: not available there.
pub fn starting_magic(level: PriorityLevel, tradition: MagicTradition) -> Option<u8> {
    use MagicTradition::{Adept, Magician, MysticAdept, Technomancer};
    use PriorityLevel::{A, B, C, D, E};
    match (tradition, level) {
        (Magician | MysticAdept | Technomancer, A) | (Adept, B) => Some(6),
        (Magician | MysticAdept | Technomancer, B) | (Adept, C) => Some(4),
        (Magician | MysticAdept | Technomancer, C) => Some(3),
        (Adept, D) => Some(2),
        (Adept, A) | (Magician | MysticAdept | Technomancer, D) | (_, E) => None,
    }
}

/// Check that the chosen levels are allowed by the build method. Returns error messages.
pub fn validate_priority_selection(
    selection: &PrioritySelection,
    build: &BuildSettings,
) -> Vec<String> {
    if build.method == BuildMethod::SumToTen {
        let sum: i32 = selection.levels().iter().map(|l| l.value()).sum();
        if sum != build.sum_to_ten {
            return vec![format!(
                "Priorities add up to {sum}, not {}",
                build.sum_to_ten
            )];
        }
        return vec![];
    }
    let count = |levels: &[PriorityLevel], level| levels.iter().filter(|l| **l == level).count();
    let mut errors = Vec::new();
    for level in PriorityLevel::ALL {
        let used = count(&selection.levels(), level);
        let allowed = count(&build.priority_array, level);
        if used > allowed {
            errors.push(format!(
                "Priority level {level:?} is used {used} times; allowed: {allowed}"
            ));
        } else if used < allowed {
            errors.push(format!("Priority level {level:?} is not assigned"));
        }
    }
    errors
}

/// Count attribute points spent above racial minimums.
pub fn attribute_points_spent(draft: &CharacterDraft, limits: &RacialLimits) -> i32 {
    let mut spent = 0i32;
    spent += draft.attributes.body as i32 - limits.body.0 as i32;
    spent += draft.attributes.agility as i32 - limits.agility.0 as i32;
    spent += draft.attributes.reaction as i32 - limits.reaction.0 as i32;
    spent += draft.attributes.strength as i32 - limits.strength.0 as i32;
    spent += draft.attributes.willpower as i32 - limits.willpower.0 as i32;
    spent += draft.attributes.logic as i32 - limits.logic.0 as i32;
    spent += draft.attributes.intuition as i32 - limits.intuition.0 as i32;
    spent += draft.attributes.charisma as i32 - limits.charisma.0 as i32;
    // Edge is bought separately in SR5 (special attribute points from metatype priority)
    // but we validate it against racial limits
    spent
}

/// Count skill points spent (individual skill rating points).
pub fn skill_points_spent(draft: &CharacterDraft) -> i32 {
    draft.skills.iter().map(|s| s.rating as i32).sum()
}

/// Count skill group points spent.
pub fn skill_group_points_spent(draft: &CharacterDraft) -> i32 {
    draft.skill_groups.iter().map(|g| g.rating as i32).sum()
}

/// Karma spent on positive qualities.
pub fn positive_quality_karma(draft: &CharacterDraft) -> i32 {
    draft
        .qualities
        .iter()
        .filter(|q| q.quality_type == QualityType::Positive)
        .map(|q| q.cost)
        .sum()
}

/// Karma from negative qualities (absolute value).
pub fn negative_quality_karma(draft: &CharacterDraft) -> i32 {
    draft
        .qualities
        .iter()
        .filter(|q| q.quality_type == QualityType::Negative)
        .map(|q| q.cost.abs())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::edition::Edition;

    #[test]
    fn valid_priority_selection_passes() {
        let sel = PrioritySelection {
            metatype: PriorityLevel::D,
            attributes: PriorityLevel::A,
            magic_or_resonance: PriorityLevel::B,
            skills: PriorityLevel::C,
            resources: PriorityLevel::E,
        };
        assert!(
            validate_priority_selection(&sel, &BuildSettings::standard(Edition::SR5)).is_empty()
        );
    }

    #[test]
    fn duplicate_priority_level_fails() {
        let sel = PrioritySelection {
            metatype: PriorityLevel::A,
            attributes: PriorityLevel::A, // duplicate
            magic_or_resonance: PriorityLevel::B,
            skills: PriorityLevel::C,
            resources: PriorityLevel::E,
        };
        let errors = validate_priority_selection(&sel, &BuildSettings::standard(Edition::SR5));
        assert!(!errors.is_empty());
    }

    #[test]
    fn attribute_points_a_is_24() {
        assert_eq!(attribute_points(PriorityLevel::A), 24);
    }

    #[test]
    fn skill_points_b_is_36_5() {
        assert_eq!(skill_points(PriorityLevel::B), (36, 5));
    }

    #[test]
    fn resource_nuyen_c_is_140k() {
        assert_eq!(
            BuildSettings::standard(Edition::SR5).resources[&PriorityLevel::C],
            140_000
        );
    }

    fn select(levels: &str) -> PrioritySelection {
        let l: Vec<PriorityLevel> = levels
            .chars()
            .map(|c| serde_json::from_value(c.to_string().into()).unwrap())
            .collect();
        PrioritySelection {
            metatype: l[0],
            attributes: l[1],
            magic_or_resonance: l[2],
            skills: l[3],
            resources: l[4],
        }
    }

    #[test]
    fn sum_to_ten_allows_repeats_but_checks_the_total() {
        let mut build = BuildSettings {
            method: BuildMethod::SumToTen,
            ..BuildSettings::standard(Edition::SR5)
        };
        assert!(validate_priority_selection(&select("EAEBB"), &build).is_empty());
        assert_eq!(
            validate_priority_selection(&select("AAEBB"), &build),
            ["Priorities add up to 14, not 10"]
        );
        build.sum_to_ten = 14;
        assert!(validate_priority_selection(&select("AAEBB"), &build).is_empty());
    }

    #[test]
    fn priority_array_can_repeat_levels() {
        use PriorityLevel::{C, D, E};
        let build = BuildSettings {
            priority_array: vec![C, C, D, D, E],
            ..BuildSettings::standard(Edition::SR5)
        };
        assert!(validate_priority_selection(&select("DCEDC"), &build).is_empty());
        let errors = validate_priority_selection(&select("ABCDE"), &build);
        assert!(errors.contains(&"Priority level A is used 1 times; allowed: 0".to_string()));
        assert!(errors.contains(&"Priority level C is not assigned".to_string()));
    }
}
