//! How far someone gets, as printed: "5/15/+1 (Ground), 3/12/+2 (Swimming)".

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::said::k;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Pace {
    /// "Swimming" or "Flying"; empty on the ground.
    pub way: String,
    /// Metres of a Move, and of a Sprint without hits.
    pub walk: i32,
    pub sprint: i32,
    /// Hundredths of a metre for each hit of a Sprint.
    pub per_hit: i32,
}

/// What every character has (p. 42, 44).
pub fn usual() -> Sr6Pace {
    Sr6Pace {
        way: String::new(),
        walk: 10,
        sprint: 15,
        per_hit: 100,
    }
}

fn hundredths(text: &str) -> Option<i32> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let tenths = part.parse::<i32>().ok().filter(|_| part.len() == 1)?;
    let whole = whole.parse::<i32>().ok().filter(|n| *n < 1000)?;
    Some(whole * 100 + tenths * 10)
}

/// "5/15/+1" and what follows it.
fn one(text: &str) -> Option<(Sr6Pace, &str)> {
    let end = text.find([' ', ',', ')']).unwrap_or(text.len());
    let (numbers, rest) = text.split_at(end);
    let mut numbers = numbers.split('/');
    let mut metres = || numbers.next()?.parse().ok();
    let (walk, sprint) = (metres()?, metres()?);
    let per_hit = hundredths(numbers.next()?.strip_prefix('+')?)?;
    let pace = Sr6Pace {
        walk,
        sprint,
        per_hit,
        ..Default::default()
    };
    numbers.next().is_none().then_some((pace, rest))
}

/// Every pace in it, the first one first. None: it isn't written like one.
pub fn read(text: &str) -> Option<Vec<Sr6Pace>> {
    let mut out = vec![];
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (mut pace, after) = one(rest)?;
        rest = after.trim_start_matches([' ', '(', ',', ')']);
        let word = rest.find([',', ')']).unwrap_or(rest.len());
        if !rest.starts_with(|c: char| c.is_ascii_digit()) {
            pace.way = match rest[..word].to_lowercase().as_str() {
                "" | "ground" | "walk" => String::new(),
                "swimming" => k("Swimming").to_string(),
                "flying" | "flight" => k("Flying").to_string(),
                _ => return None,
            };
            rest = rest[word..].trim_start_matches([' ', ',', ')']);
        }
        out.push(pace);
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paces_are_read_as_printed() {
        let paces = |text: &str| {
            let all = read(text)?.into_iter();
            Some(
                all.map(|p| (p.way, p.walk, p.sprint, p.per_hit))
                    .collect::<Vec<_>>(),
            )
        };
        let own = |way: &str, walk, sprint, hit| (way.to_string(), walk, sprint, hit);
        assert_eq!(paces("7/9/+3"), Some(vec![own("", 7, 9, 300)]));
        let two = Some(vec![own("", 1, 2, 50), own("Swimming", 7, 9, 300)]);
        assert_eq!(paces("1/2/+0.5 (Ground), 7/9/+3 (Swimming)"), two);
        let flies = Some(vec![own("", 7, 9, 300), own("Flying", 8, 88, 400)]);
        assert_eq!(paces("7/9/+3 (8/88/+4 flying)"), flies);
        assert_eq!(paces("7/9/+3 (Walk), 8/88/+4 (Flight)"), flies);
        assert_eq!(
            paces("7/9/+3 (swimming)"),
            Some(vec![own("Swimming", 7, 9, 300)])
        );
        for odd in [
            "",
            "as Ogre",
            "7/9",
            "7/9/3",
            "7/9/+3/4",
            "7/9/+3 (hopping)",
        ] {
            assert_eq!(paces(odd), None, "{odd}");
        }
    }
}
