//! SR5 Priority system helpers for character creation.
//!
//! A priority level (A-E) is assigned to each category (Metatype, Attributes, Magic/Resonance,
//! Skills, Resources). Which levels are allowed depends on the build settings.

use crate::model::said::Said;
use crate::model::{
    attributes::{Metatype, PriorityGrant},
    build::{BuildMethod, BuildSettings},
    character::CharacterDraft,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    sr5_talents::Sr5Talent,
};
use crate::say;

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

/// What a level gives one of the talents that come from the game data.
fn talent(build: &BuildSettings, level: PriorityLevel, of: MagicTradition) -> Option<&Sr5Talent> {
    let mut rows = build.sr5_talents.iter();
    rows.find(|t| t.tradition == of && t.level == level)
}

/// Starting Magic or Resonance for a talent of whatever book. None: not available at that level.
pub fn start(build: &BuildSettings, level: PriorityLevel, tradition: MagicTradition) -> Option<u8> {
    match tradition.quality() {
        Some(_) => Some(talent(build, level, tradition)?.magic),
        None => starting_magic(level, tradition),
    }
}

/// Starting Magic or Resonance by the core rulebook. None: not available there.
pub fn starting_magic(level: PriorityLevel, tradition: MagicTradition) -> Option<u8> {
    use MagicTradition::*;
    use PriorityLevel::{A, B, C, D, E};
    match (tradition, level) {
        (Magician | MysticAdept | Technomancer, A) | (Adept, B) => Some(6),
        (Magician | MysticAdept | Technomancer, B) | (Adept, C) => Some(4),
        (Magician | MysticAdept | Technomancer, C) => Some(3),
        (Adept, D) => Some(2),
        (AspectedSorcery | AspectedConjuring | AspectedEnchanting, B) => Some(5),
        (AspectedSorcery | AspectedConjuring | AspectedEnchanting, C) => Some(3),
        (AspectedSorcery | AspectedConjuring | AspectedEnchanting, D) => Some(2),
        (Adept | AspectedSorcery | AspectedConjuring | AspectedEnchanting, A)
        | (Magician | MysticAdept | Technomancer, D)
        // Only SR6 has them.
        | (AlternateMystic, _)
        // The game data has these.
        | (Apprentice | Enchanter | Explorer | Aware, _)
        | (_, E) => None,
    }
}

/// Spells, or a technomancer's complex forms, that come free with the priority.
pub fn free_spells_or_forms(level: PriorityLevel, tradition: MagicTradition) -> i32 {
    use MagicTradition::{Magician, MysticAdept, Technomancer};
    use PriorityLevel::{A, B, C};
    match (tradition, level) {
        (Magician | MysticAdept, A) => 10,
        (Magician | MysticAdept, B) | (Technomancer, A) => 7,
        (Magician | MysticAdept, C) => 5,
        (Technomancer, B) => 4,
        (Technomancer, C) => 3,
        _ => 0,
    }
}

/// Skills that come free with the priority: how many, and at which rating.
pub fn free_skills(level: PriorityLevel, tradition: MagicTradition) -> (usize, u8) {
    use MagicTradition::{Adept, Magician, MysticAdept, Technomancer};
    use PriorityLevel::{A, B, C};
    match (tradition, level) {
        (Magician | MysticAdept, A) => (2, 5),
        (Magician | MysticAdept, B) => (2, 4),
        (Technomancer, A) => (3, 5),
        (Technomancer, B) => (3, 4),
        (Technomancer, C) => (3, 2),
        (Adept, B) => (1, 4),
        (Adept, C) => (1, 2),
        _ => (0, 0),
    }
}

/// The skill group that comes free with an aspected magician's priority, and its rating.
pub fn free_group(level: PriorityLevel, tradition: MagicTradition) -> Option<(&'static str, u8)> {
    let rating = match level {
        PriorityLevel::B => 4,
        PriorityLevel::C => 2,
        PriorityLevel::A | PriorityLevel::D | PriorityLevel::E => return None,
    };
    Some((tradition.aspect()?, rating))
}

/// The skill groups one of which comes free with the priority, and its rating.
pub fn free_groups_of(level: PriorityLevel, draft: &CharacterDraft) -> Option<(Vec<String>, u8)> {
    let tradition = draft.magic_tradition?;
    if let Some((name, rating)) = free_group(level, tradition) {
        return Some((vec![name.to_string()], rating));
    }
    let given = talent(draft.build.as_ref()?, level, tradition)?;
    (!given.groups.is_empty()).then(|| (given.groups.clone(), given.rating))
}

/// The only skills that can come free with the priority. None: it doesn't name them.
pub fn free_skill_names(level: PriorityLevel, draft: &CharacterDraft) -> Option<&[String]> {
    let tradition = draft.magic_tradition?;
    tradition.quality()?;
    let given = talent(draft.build.as_ref()?, level, tradition);
    Some(given.map_or(&[], |t| &t.skills))
}

/// Depth of an A.I. before points and karma, which it gets instead of Magic.
pub fn starting_depth(level: PriorityLevel) -> u8 {
    use PriorityLevel::*;
    match level {
        A => 6,
        B => 4,
        C => 3,
        D => 2,
        E => 1,
    }
}

/// Matrix skills an A.I. gets for free: how many, and their rating.
pub fn free_ai_skills(level: PriorityLevel) -> (usize, u8) {
    use PriorityLevel::*;
    match level {
        A => (2, 5),
        B => (2, 4),
        C => (1, 2),
        D | E => (0, 0),
    }
}

/// Free skills of whatever the character is.
pub fn free_skills_of(level: PriorityLevel, draft: &CharacterDraft) -> (usize, u8) {
    match (draft.magic_tradition, draft.attributes.depth) {
        (Some(tradition), _) if tradition.quality().is_some() => {
            let given = draft.build.as_ref();
            let given = given.and_then(|b| talent(b, level, tradition));
            let given = given.filter(|t| !t.skills.is_empty());
            given.map_or((0, 0), |t| (t.count, t.rating))
        }
        (Some(tradition), _) => free_skills(level, tradition),
        (None, Some(_)) => free_ai_skills(level),
        (None, None) => (0, 0),
    }
}

/// Check that the chosen levels are allowed by the build method. Returns error messages.
pub fn validate_priority_selection(
    selection: &PrioritySelection,
    build: &BuildSettings,
) -> Vec<Said> {
    if build.method == BuildMethod::SumToTen {
        let sum: i32 = selection.levels().iter().map(|l| l.value()).sum();
        if sum != build.sum_to_ten {
            return vec![say!(
                "Priorities add up to {sum}, not {wanted}",
                sum,
                wanted = &build.sum_to_ten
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
            errors.push(say!(
                "Priority level {level} is used {used} times; allowed: {allowed}",
                level = format!("{level:?}"),
                used,
                allowed
            ));
        } else if used < allowed {
            errors.push(say!(
                "Priority level {level} is not assigned",
                level = format!("{level:?}")
            ));
        }
    }
    errors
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
        assert!(
            errors
                .iter()
                .any(|e| e == "Priority level A is used 1 times; allowed: 0")
        );
        assert!(
            errors
                .iter()
                .any(|e| e == "Priority level C is not assigned")
        );
    }
}
