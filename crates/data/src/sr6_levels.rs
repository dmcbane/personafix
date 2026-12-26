//! Other levels of play than a usual shadowrunner's: `creation/levels` in the game data. Core p. 63,
//! Companion p. 14-15.

use personafix_core::model::{
    build::{BuildMethod, BuildSettings, Sr6Level},
    priority::PriorityLevel,
    sr6_methods::Sr6Method,
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    DataError, DataResult,
    sr6::{text, wrong},
};

/// Where a limit doesn't count.
const NO_LIMIT: i32 = i32::MAX;

/// An entry's `level`. A way to make a character that it has no number for isn't offered at it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct Rules {
    /// The letters to hand out.
    priorities: Vec<PriorityLevel>,
    sum: Option<i32>,
    /// The highest letter where they only have to add up. None: A.
    highest: Option<PriorityLevel>,
    /// With the usual letters, each gives what this many rows below it say.
    rows_lower: u8,
    /// Instead of the usual karma, with the usual letters.
    karma: Option<i32>,
    character_points: Option<i32>,
    /// Modules of an adult life.
    modules: Option<u8>,
    any_availability: bool,
    legal_only: bool,
    /// Categories of which something illegal can be had all the same.
    illegal_allowed: Vec<String>,
}

/// Letters to start with that add up to the sum: the last ones change first.
fn adding_up(mut letters: Vec<PriorityLevel>, sum: i32) -> Option<Vec<PriorityLevel>> {
    let mut more = sum - letters.iter().map(|l| l.value()).sum::<i32>();
    for letter in letters.iter_mut().rev() {
        let value = (letter.value() + more).clamp(0, letter.value());
        more -= value - letter.value();
        *letter = PriorityLevel::ALL[(4 - value) as usize];
    }
    (more == 0).then_some(letters)
}

/// The way to make a character as it is at this level. None: there is no such thing.
fn changed(usual: &BuildSettings, rules: &Rules) -> Option<BuildSettings> {
    let mut out = usual.clone();
    let mut level = Sr6Level {
        legal_only: rules.legal_only,
        illegal_allowed: rules.illegal_allowed.clone(),
        ..Default::default()
    };
    match (&mut out.sr6_method, usual.method) {
        (Some(Sr6Method::PointBuy(points)), _) => points.points = rules.character_points?,
        (Some(Sr6Method::LifePath(life)), _) => life.modules = rules.modules?,
        (None, BuildMethod::SumToTen) => {
            out.sum_to_ten = rules.sum?;
            out.priority_array = adding_up(rules.priorities.clone(), out.sum_to_ten)?;
            level.highest = rules.highest;
        }
        (None, _) if rules.priorities.is_empty() => {
            if rules.rows_lower == 0 && rules.karma.is_none() {
                return None;
            }
            level.rows_lower = rules.rows_lower;
            out.points = rules.karma.unwrap_or(usual.points);
        }
        (None, _) => {
            // The book doesn't say who can be mundane without an E: the lowest letter has to do.
            level.mundane_at = rules.priorities.iter().max().copied();
            out.priority_array.clone_from(&rules.priorities);
        }
    }
    if rules.any_availability {
        out.max_availability = NO_LIMIT;
    }
    out.sr6_level = Some(level);
    Some(out)
}

/// Every way at this level that the book has numbers for.
pub fn at_level(item: &Value, usual: &[BuildSettings]) -> DataResult<Vec<BuildSettings>> {
    let name = text(item, "name");
    let rules = Rules::deserialize(&item["level"])
        .map_err(|e| DataError::Invalid(format!("{name}: its rules can't be read: {e}")))?;
    if !matches!(rules.priorities.len(), 0 | 5) || rules.rows_lower > 4 {
        return Err(wrong(item, "level"));
    }
    let all = usual.iter().filter_map(|u| {
        let name = format!("{}, {name}", u.name);
        Some(BuildSettings {
            name,
            ..changed(u, &rules)?
        })
    });
    Ok(all.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use PriorityLevel::{A, B, C, D, E};
    use personafix_core::model::{edition::Edition, sr6_methods::Sr6PointBuy};
    use serde_json::json;

    /// Invented numbers.
    fn usual() -> Vec<BuildSettings> {
        let priority = BuildSettings {
            name: "Letters".to_string(),
            ..BuildSettings::standard(Edition::SR6)
        };
        vec![
            BuildSettings {
                name: "Sums".to_string(),
                method: BuildMethod::SumToTen,
                ..priority.clone()
            },
            BuildSettings {
                name: "Barter".to_string(),
                method: BuildMethod::PointBuy,
                sr6_method: Some(Sr6Method::PointBuy(Sr6PointBuy {
                    points: 70,
                    ..Default::default()
                })),
                ..priority.clone()
            },
            priority,
        ]
    }

    fn at(level: Value) -> Vec<BuildSettings> {
        at_level(&json!({"name": "Moles", "level": level}), &usual()).unwrap()
    }

    #[test]
    fn a_level_changes_the_ways_it_has_numbers_for() {
        let all = at(
            json!({"priorities": ["B", "B", "C", "D", "D"], "sum": 6, "highest": "B",
            "legalOnly": true, "illegalAllowed": ["Shovels"]}),
        );
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].name.as_str(), all[0].sum_to_ten),
            ("Sums, Moles", 6)
        );
        assert_eq!(all[0].priority_array, [B, B, E, E, E]);
        assert_eq!(all[1].priority_array, [B, B, C, D, D]);
        let level = |i: usize| all[i].sr6_level.clone().unwrap();
        assert_eq!((level(0).highest, level(0).mundane_at), (Some(B), None));
        assert_eq!((level(1).highest, level(1).mundane_at), (None, Some(D)));
        assert!(level(1).legal_only && level(1).illegal_allowed == ["Shovels"]);
        let all = at(json!({"characterPoints": 90, "anyAvailability": true}));
        assert_eq!((all.len(), all[0].max_availability), (1, i32::MAX));
        assert!(matches!(&all[0].sr6_method, Some(Sr6Method::PointBuy(p)) if p.points == 90));
    }

    #[test]
    fn the_core_book_changes_rows_or_karma() {
        let all = at(json!({"rowsLower": 1}));
        assert_eq!(all.len(), 1);
        let level = all[0].sr6_level.clone().unwrap();
        assert_eq!([A, D, E].map(|l| level.row(l)), [B, E, E]);
        assert_eq!(at(json!({"karma": 77}))[0].points, 77);
    }

    #[test]
    fn a_rule_that_is_not_known_is_an_error() {
        for level in [
            json!({"glory": 1}),
            json!({"priorities": ["A"]}),
            json!({"rowsLower": 9}),
        ] {
            assert!(at_level(&json!({"name": "Moles", "level": level}), &usual()).is_err());
        }
    }
}
