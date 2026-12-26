//! Damage codes, such as `({STR}+2)P(f) (-1/m)`.

use std::fmt;

use crate::engine::expr::{self, Variables};
use crate::model::said::Said;

#[derive(Debug, Clone, PartialEq)]
pub struct Damage {
    pub amount: f64,
    /// "P", "S" or "(M)", with what follows it: "S(e)".
    pub kind: String,
    /// Anything more: how it spreads, or a second code.
    pub rest: String,
}

impl fmt::Display for Damage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}",
            away_from_zero(self.amount),
            self.kind,
            self.rest
        )
    }
}

/// Rounds up, or down if negative, as both editions do for weapons.
pub fn away_from_zero(value: f64) -> i32 {
    // Thirds and the like don't come out exactly.
    let whole = (value.abs() - 1e-6).ceil().max(0.0) as i32;
    if value < 0.0 { -whole } else { whole }
}

/// Where the type of damage stands: after the amount and outside brackets.
fn find_kind(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut previous = ' ';
    for (at, c) in text.char_indices() {
        match c {
            '(' if text[at..].starts_with("(M)") && depth == 0 => return Some(at),
            '(' | '{' => depth += 1,
            ')' | '}' => depth -= 1,
            'P' | 'S' if depth == 0 && matches!(previous, '0'..='9' | ')') => {
                let next = text[at + 1..].chars().next();
                return (!next.is_some_and(char::is_uppercase)).then_some(at);
            }
            _ => {}
        }
        previous = c;
    }
    None
}

/// None: it has no number, such as "Grenade" or "As Drug/Toxin".
pub fn read<V: Variables + ?Sized>(text: &str, vars: &V) -> Option<Damage> {
    let text = text.trim();
    // Some electrical weapons leave out the type.
    let (at, kind) = match (find_kind(text), text.strip_suffix("(e)")) {
        (Some(at), _) => (at, None),
        (None, Some(amount)) => (amount.len(), Some("S(e)")),
        (None, None) => return None,
    };
    let (formula, rest) = text.split_at(at);
    // "1-8S" is a range.
    let digits = |c: char| c.is_ascii_digit() || c == '-';
    if formula.trim_start_matches('-').contains('-') && formula.chars().all(digits) {
        return None;
    }
    let amount = expr::evaluate(formula, vars).ok()?;
    if let Some(kind) = kind {
        return Some(Damage {
            amount,
            kind: kind.to_string(),
            rest: String::new(),
        });
    }
    let end = split_kind(rest);
    Some(Damage {
        amount,
        kind: rest[..end].to_string(),
        rest: rest[end..].to_string(),
    })
}

/// How much of the text is the type: `P(f)` of `P(f) (-1/m)`.
fn split_kind(text: &str) -> usize {
    let extras = ["(M)", "(S)", "(e)", "(f)", "(fire)"];
    let mut end = usize::from(text.starts_with(['P', 'S']));
    while let Some(extra) = extras.iter().find(|e| text[end..].starts_with(**e)) {
        end += extra.len();
    }
    end
}

impl Damage {
    /// Gives it another type, as some ammunition does.
    pub fn change_kind(&mut self, kind: &str) {
        if split_kind(kind) == kind.len() {
            self.kind = kind.to_string();
        } else {
            self.rest.push(' ');
            self.rest.push_str(kind);
        }
    }

    /// Adds what an accessory or ammunition does: "1", "-2" or "-2S(e)".
    pub fn add(&mut self, text: &str, rating: f64) -> Result<(), Said> {
        let vars = [("Rating", rating)];
        if let Some(more) = read(text, &vars) {
            self.amount += more.amount;
            self.change_kind(&more.kind);
            return Ok(());
        }
        self.amount += expr::evaluate(text, &vars).map_err(|e| e.said())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Option<String> {
        let vars = [("STR", 5.0), ("MAG", 4.0), ("Rating", 2.0)];
        read(text, &vars).map(|d| d.to_string())
    }

    #[test]
    fn codes_are_worked_out() {
        for (code, expected) in [
            ("11P", "11P"),
            ("(STR/2+2)P", "5P"),
            ("(STR/2)-1P", "2P"),
            ("(STR/2+1)P or S", "4P or S"),
            ("({STR}+2)P + 12(e)", "7P + 12(e)"),
            ("({MAG}*2)P", "8P"),
            ("14P(f) (-1/m)", "14P(f) (-1/m)"),
            ("5P (1m Radius)", "5P (1m Radius)"),
            ("6P(fire)", "6P(fire)"),
            ("12(e)", "12S(e)"),
            ("10Px2", "10Px2"),
            ("({STR}+2+(2*number({STR} >= 5)))P", "9P"),
        ] {
            assert_eq!(shown(code).as_deref(), Some(expected), "{code}");
        }
        for text in [
            "Grenade",
            "0",
            "-",
            "1-8S(e) (Special)",
            "(10m Radius)",
            "Toxin/7P(f)",
        ] {
            assert_eq!(shown(text), None, "{text}");
        }
    }

    #[test]
    fn ammunition_changes_amount_and_type() {
        let changed = |code: &str, more: &str, kind: &str| {
            let mut damage = read(code, &[("STR", 3.0)]).unwrap();
            damage.add(more, 0.0).unwrap();
            if !kind.is_empty() {
                damage.change_kind(kind);
            }
            damage.to_string()
        };
        assert_eq!(changed("8P", "-2", "S(e)"), "6S(e)");
        assert_eq!(changed("(STR/2)P", "1", ""), "3P"); // rounded once
        assert_eq!(changed("10P", "-2S(e)", ""), "8S(e)");
        assert_eq!(changed("10P", "-4", "(M)"), "6(M)");
        assert_eq!(changed("6P", "0", "Acid"), "6P Acid");
        assert!(
            read("6P", &[("STR", 1.0)])
                .unwrap()
                .add("lots", 0.0)
                .is_err()
        );
    }
}
