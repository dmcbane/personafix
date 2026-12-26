//! Evaluates the small formula language used by game data: `Rating * 500`, `(Rating * 6)R`,
//! `FixedValues(4,8,12)`, `Variable(20-100000)`, `number(Body > 12) * 500`, `8/[6]`.
//!
//! Anything that can't be evaluated is an error naming the formula. Callers must show it rather
//! than substitute a number.

use std::fmt;

use crate::model::said::{Arg, IntoArg, Said};
use crate::say;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprError {
    UnknownVariable { name: String, expr: String },
    RatingOutOfRange { rating: i64, expr: String },
    Syntax { reason: Said, expr: String },
}

impl ExprError {
    pub fn said(&self) -> Said {
        match self {
            Self::UnknownVariable { name, expr } => {
                say!("unknown value '{name}' in formula '{expr}'", name, expr)
            }
            Self::RatingOutOfRange { rating, expr } => {
                say!("rating {rating} is not listed in '{expr}'", rating, expr)
            }
            Self::Syntax { reason, expr } => say!("{reason} in formula '{expr}'", reason, expr),
        }
    }
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.said())
    }
}

/// As a part of another sentence.
impl IntoArg for ExprError {
    fn into_arg(self) -> Arg {
        Arg::Said(self.said())
    }
}

impl std::error::Error for ExprError {}

/// Supplies values for names used in formulas. Names are matched without regard to case.
pub trait Variables {
    fn get(&self, name: &str) -> Option<f64>;
}

impl Variables for [(&str, f64)] {
    fn get(&self, name: &str) -> Option<f64> {
        self.iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    }
}

impl<const N: usize> Variables for [(&str, f64); N] {
    fn get(&self, name: &str) -> Option<f64> {
        Variables::get(self.as_slice(), name)
    }
}

/// Every name used by the published SR4 and SR5 price, availability, essence and capacity formulas.
/// "Parent" and the cost names refer to the item this one is attached to.
pub const KNOWN_NAMES: [&str; 19] = [
    "Rating",
    "MinRating",
    "Body",
    "Handling",
    "Speed",
    "Accel",
    "Accel Running",
    "Acceleration",
    "Armor Cost",
    "Gear Cost",
    "Vehicle Cost",
    "Weapon Cost",
    "Total Cost",
    "Children Cost",
    "Parent Cost",
    "Parent Gear Cost",
    "Parent Slots",
    "Parent Rating",
    "Sensor",
];

/// Evaluate a purely numeric formula.
pub fn evaluate<V: Variables + ?Sized>(expr: &str, vars: &V) -> Result<f64, ExprError> {
    let chosen = pick_fixed_value(expr, vars)?;
    let tokens = tokenize(chosen)?;
    let mut p = Parser {
        expr: chosen,
        tokens: &tokens,
        pos: 0,
        vars,
        depth: 0,
    };
    let value = p.comparison()?;
    if p.pos != tokens.len() {
        return Err(p.error(say!("unexpected text")));
    }
    if !value.is_finite() {
        return Err(p.error(say!("result is not a number")));
    }
    Ok(value)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cost {
    Fixed(f64),
    /// The player picks a price in this range.
    Variable {
        min: f64,
        max: Option<f64>,
    },
    /// `*1.1`: multiplies the price of the item it is attached to.
    ParentMultiple(f64),
}

pub fn cost<V: Variables + ?Sized>(expr: &str, vars: &V) -> Result<Cost, ExprError> {
    let e = pick_fixed_value(expr, vars)?.trim();
    if let Some(factor) = e.strip_prefix('*') {
        return evaluate(factor, vars).map(Cost::ParentMultiple);
    }
    let Some(range) = call_body(e, "Variable") else {
        return evaluate(e, vars).map(Cost::Fixed);
    };
    if let Some(min) = range.strip_suffix('+') {
        return Ok(Cost::Variable {
            min: evaluate(min, vars)?,
            max: None,
        });
    }
    let (min, max) = range.split_once('-').ok_or_else(|| ExprError::Syntax {
        reason: say!("expected a price range"),
        expr: expr.to_string(),
    })?;
    Ok(Cost::Variable {
        min: evaluate(min, vars)?,
        max: Some(evaluate(max, vars)?),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Legality {
    Legal,
    Restricted,
    Forbidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Availability {
    pub value: i64,
    pub legality: Legality,
    /// `+2` / `-1`: changes the parent item's availability instead of standing alone.
    pub is_modifier: bool,
}

pub fn availability<V: Variables + ?Sized>(
    expr: &str,
    vars: &V,
) -> Result<Availability, ExprError> {
    let e = pick_fixed_value(expr, vars)?.trim();
    // Names can end in a letter too, so R/F only counts after a digit, space, bracket or "Rating".
    let split = e.char_indices().last().filter(|&(i, _)| {
        e[..i].ends_with("Rating")
            || e[..i]
                .chars()
                .last()
                .is_none_or(|p| p.is_ascii_digit() || p == ')' || p == ' ')
    });
    let (number, legality) = match split {
        Some((i, 'R')) => (&e[..i], Legality::Restricted),
        Some((i, 'F')) => (&e[..i], Legality::Forbidden),
        _ => (e, Legality::Legal),
    };
    let value = if number.trim().is_empty() && legality != Legality::Legal {
        0
    } else {
        evaluate(number, vars)?.floor() as i64
    };
    Ok(Availability {
        value,
        legality,
        is_modifier: e.starts_with(['+', '-']),
    })
}

/// Capacity: `8` provides 8, `[2]` uses 2 of the parent's, `8/[6]` does both.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Capacity {
    pub provides: f64,
    pub uses: CapacityUse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CapacityUse {
    Fixed(f64),
    /// `[*]`: the amount is decided by the item it goes into.
    Any,
}

impl Default for CapacityUse {
    fn default() -> Self {
        Self::Fixed(0.0)
    }
}

pub fn capacity<V: Variables + ?Sized>(expr: &str, vars: &V) -> Result<Capacity, ExprError> {
    let e = pick_fixed_value(expr, vars)?.trim();
    let Some(open) = e.find('[') else {
        return Ok(Capacity {
            provides: evaluate(e, vars)?,
            uses: CapacityUse::default(),
        });
    };
    let inner = e[open + 1..]
        .strip_suffix(']')
        .ok_or_else(|| ExprError::Syntax {
            reason: say!("unbalanced '{brace}'", brace = "["),
            expr: expr.to_string(),
        })?;
    let uses = if inner.trim() == "*" {
        CapacityUse::Any
    } else {
        CapacityUse::Fixed(evaluate(inner, vars)?)
    };
    let before = e[..open].trim().trim_end_matches('/').trim();
    let provides = if before.is_empty() {
        0.0
    } else {
        evaluate(before, vars)?
    };
    Ok(Capacity { provides, uses })
}

/// `FixedValues(a,b,c)` picks an entry by rating. Entries may carry suffixes such as `12R`.
fn pick_fixed_value<'a, V: Variables + ?Sized>(
    expr: &'a str,
    vars: &V,
) -> Result<&'a str, ExprError> {
    let Some(body) = call_body(expr.trim(), "FixedValues") else {
        return Ok(expr);
    };
    let rating = vars
        .get("Rating")
        .ok_or_else(|| ExprError::UnknownVariable {
            name: "Rating".to_string(),
            expr: expr.to_string(),
        })? as i64;
    usize::try_from(rating - 1)
        .ok()
        .and_then(|i| body.split(',').nth(i))
        .map(str::trim)
        .ok_or_else(|| ExprError::RatingOutOfRange {
            rating,
            expr: expr.to_string(),
        })
}

fn call_body<'a>(expr: &'a str, function: &str) -> Option<&'a str> {
    expr.strip_prefix(function)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
}

// -- Tokens --

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Op(&'static str),
}

const WORD_OPERATORS: [(&str, &str); 3] = [("div", "/"), ("mod", "mod"), ("x", "*")];
const SYMBOLS: [&str; 14] = [
    ">=", "<=", "!=", ">", "<", "=", "+", "-", "*", "/", "(", ")", ",", "%",
];

fn tokenize(expr: &str) -> Result<Vec<Token>, ExprError> {
    let syntax = |reason: Said| ExprError::Syntax {
        reason,
        expr: expr.to_string(),
    };
    let mut tokens: Vec<Token> = Vec::new();
    let mut rest = expr.trim_start();
    while let Some(c) = rest.chars().next() {
        let len;
        if c == '{' {
            let end = rest
                .find('}')
                .ok_or_else(|| syntax(say!("unbalanced '{brace}'", brace = "{")))?;
            tokens.push(Token::Name(rest[1..end].trim().to_string()));
            len = end + 1;
        } else if c.is_ascii_digit() || c == '.' {
            len = rest
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(rest.len());
            let n = rest[..len]
                .parse()
                .map_err(|_| syntax(say!("bad number '{number}'", number = &rest[..len])))?;
            tokens.push(Token::Number(n));
        } else if c.is_alphabetic() {
            len = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let word = &rest[..len];
            // SR4 vehicles list walking and running acceleration; formulas ask for "Accel(Running)".
            const RUNNING: &str = "Accel(Running)";
            if rest.starts_with(RUNNING) {
                tokens.push(Token::Name("Accel Running".to_string()));
                rest = rest[RUNNING.len()..].trim_start();
                continue;
            }
            if let Some((_, op)) = WORD_OPERATORS.iter().find(|(w, _)| *w == word) {
                tokens.push(Token::Op(op));
            } else if let Some(Token::Name(previous)) = tokens.last_mut() {
                // Names may contain spaces: "Weapon Cost".
                previous.push(' ');
                previous.push_str(word);
            } else {
                tokens.push(Token::Name(word.to_string()));
            }
        } else if let Some(s) = SYMBOLS.iter().find(|s| rest.starts_with(**s)) {
            tokens.push(Token::Op(s));
            len = s.len();
        } else {
            return Err(syntax(say!("unexpected '{c}'", c = c.to_string())));
        }
        rest = rest[len..].trim_start();
    }
    if tokens.is_empty() {
        return Err(syntax(say!("empty formula")));
    }
    Ok(tokens)
}

// -- Parser: comparison > sum > product > unary > atom --

/// Data can come from user-supplied files, so nesting is bounded to protect the stack.
const MAX_DEPTH: usize = 64;

struct Parser<'a, V: Variables + ?Sized> {
    expr: &'a str,
    tokens: &'a [Token],
    pos: usize,
    vars: &'a V,
    depth: usize,
}

impl<V: Variables + ?Sized> Parser<'_, V> {
    fn error(&self, reason: Said) -> ExprError {
        ExprError::Syntax {
            reason,
            expr: self.expr.to_string(),
        }
    }

    fn take_op(&mut self, ops: &[&'static str]) -> Option<&'static str> {
        match self.tokens.get(self.pos) {
            Some(Token::Op(op)) if ops.contains(op) => {
                self.pos += 1;
                Some(op)
            }
            _ => None,
        }
    }

    fn comparison(&mut self) -> Result<f64, ExprError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error(say!("too deeply nested")));
        }
        let left = self.sum()?;
        let value = match self.take_op(&[">=", "<=", "!=", ">", "<", "="]) {
            None => left,
            Some(op) => {
                let right = self.sum()?;
                let holds = match op {
                    ">=" => left >= right,
                    "<=" => left <= right,
                    "!=" => left != right,
                    ">" => left > right,
                    "<" => left < right,
                    _ => left == right,
                };
                f64::from(u8::from(holds))
            }
        };
        self.depth -= 1;
        Ok(value)
    }

    fn sum(&mut self) -> Result<f64, ExprError> {
        let mut total = self.product()?;
        while let Some(op) = self.take_op(&["+", "-"]) {
            let right = self.product()?;
            total += if op == "+" { right } else { -right };
        }
        Ok(total)
    }

    fn product(&mut self) -> Result<f64, ExprError> {
        let mut total = self.unary()?;
        while let Some(op) = self.take_op(&["*", "/", "mod", "%"]) {
            let right = self.unary()?;
            if op != "*" && right == 0.0 {
                return Err(self.error(say!("division by zero")));
            }
            match op {
                "*" => total *= right,
                "/" => total /= right,
                _ => total %= right,
            }
        }
        Ok(total)
    }

    fn unary(&mut self) -> Result<f64, ExprError> {
        let mut negative = false;
        while let Some(op) = self.take_op(&["+", "-"]) {
            negative ^= op == "-";
        }
        let value = self.atom()?;
        Ok(if negative { -value } else { value })
    }

    fn atom(&mut self) -> Result<f64, ExprError> {
        if self.take_op(&["("]).is_some() {
            let value = self.comparison()?;
            return match self.take_op(&[")"]) {
                Some(_) => Ok(value),
                None => Err(self.error(say!("missing ')'"))),
            };
        }
        match self.tokens.get(self.pos).cloned() {
            Some(Token::Number(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Token::Name(name)) => {
                self.pos += 1;
                if self.take_op(&["("]).is_some() {
                    return self.call(&name);
                }
                self.vars
                    .get(&name)
                    .ok_or_else(|| ExprError::UnknownVariable {
                        name,
                        expr: self.expr.to_string(),
                    })
            }
            _ => Err(self.error(say!("expected a value"))),
        }
    }

    fn call(&mut self, name: &str) -> Result<f64, ExprError> {
        let mut args = vec![self.comparison()?];
        while self.take_op(&[","]).is_some() {
            args.push(self.comparison()?);
        }
        if self.take_op(&[")"]).is_none() {
            return Err(self.error(say!("missing ')'")));
        }
        match (name.to_ascii_lowercase().as_str(), args.as_slice()) {
            ("number", [a]) => Ok(*a),
            ("floor", [a]) => Ok(a.floor()),
            ("ceiling", [a]) => Ok(a.ceil()),
            ("round", [a]) => Ok((a + 0.5).floor()),
            ("min", all) => Ok(all.iter().copied().fold(f64::INFINITY, f64::min)),
            ("max", all) => Ok(all.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
            _ => Err(self.error(say!("unknown function '{name}'", name))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R3: [(&str, f64); 4] = [
        ("Rating", 3.0),
        ("Body", 14.0),
        ("STR", 5.0),
        ("Weapon Cost", 800.0),
    ];

    fn eval(e: &str) -> f64 {
        evaluate(e, &R3).unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn arithmetic_precedence_and_operators() {
        assert_eq!(eval("500"), 500.0);
        assert_eq!(eval("75000 + (Rating * 20000)"), 135_000.0);
        assert_eq!(eval("10 - 2 - 3"), 5.0);
        assert_eq!(eval("2 + 3 * 4"), 14.0);
        assert_eq!(eval("Rating*-1"), -3.0);
        assert_eq!(eval("STR/2+1"), 3.5);
        assert_eq!(eval("ceiling(Rating div 2) * 0.5"), 1.0);
        assert_eq!(eval("floor({STR} div 2)"), 2.0);
        assert_eq!(eval("Rating x 2"), 6.0);
    }

    #[test]
    fn comparisons_become_zero_or_one() {
        assert_eq!(eval("5 + 5*number(Body > 12)"), 10.0);
        assert_eq!(eval("number(Body = 0) * 500 + Body * 1000"), 14_000.0);
        assert_eq!(eval("1 + 3*number(Body >= 40)"), 1.0);
    }

    #[test]
    fn names_may_contain_spaces_and_ignore_case() {
        assert_eq!(eval("Weapon Cost * 2"), 1600.0);
        assert_eq!(eval("{str}"), 5.0);
    }

    #[test]
    fn fixed_values_pick_by_rating() {
        assert_eq!(eval("FixedValues(800,1000,1250)"), 1250.0);
        assert!(matches!(
            evaluate("FixedValues(1,2)", &R3),
            Err(ExprError::RatingOutOfRange { rating: 3, .. })
        ));
        assert!(evaluate("FixedValues(1,2)", &[("Rating", 0.0)]).is_err());
    }

    #[test]
    fn errors_are_reported_never_guessed() {
        assert!(matches!(
            evaluate("Chassis * 2", &R3),
            Err(ExprError::UnknownVariable { .. })
        ));
        for bad in [
            "",
            "2 +",
            "(2",
            "2)",
            "5 / 0",
            "2 3",
            "{STR",
            "sqrt(4)",
            "Special ?",
        ] {
            assert!(evaluate(bad, &R3).is_err(), "'{bad}' should fail");
        }
        assert!(evaluate(&"(".repeat(100_000), &R3).is_err());
    }

    #[test]
    fn costs() {
        assert_eq!(cost("Rating * 250", &R3), Ok(Cost::Fixed(750.0)));
        assert_eq!(
            cost("Variable(20-100000)", &R3),
            Ok(Cost::Variable {
                min: 20.0,
                max: Some(100_000.0)
            })
        );
        assert_eq!(cost("*1.1", &R3), Ok(Cost::ParentMultiple(1.1)));
        assert_eq!(
            cost("Accel(Running) * 5", &[("Accel Running", 20.0)]),
            Ok(Cost::Fixed(100.0))
        );
        assert_eq!(
            cost("Variable(30000+)", &R3),
            Ok(Cost::Variable {
                min: 30_000.0,
                max: None
            })
        );
    }

    #[test]
    fn availabilities() {
        let a = |e: &str| {
            let a = availability(e, &R3).unwrap_or_else(|err| panic!("{err}"));
            (a.value, a.legality, a.is_modifier)
        };
        assert_eq!(a("4"), (4, Legality::Legal, false));
        assert_eq!(a("10R"), (10, Legality::Restricted, false));
        assert_eq!(a("(Rating * 6)F"), (18, Legality::Forbidden, false));
        assert_eq!(a("Rating"), (3, Legality::Legal, false));
        assert_eq!(a("RatingR"), (3, Legality::Restricted, false));
        assert_eq!(a("+4R"), (4, Legality::Restricted, true));
        assert_eq!(a("-1"), (-1, Legality::Legal, true));
        assert_eq!(
            a("FixedValues(12R,18R,25F)"),
            (25, Legality::Forbidden, false)
        );
    }

    #[test]
    fn capacities() {
        let c = |e: &str| capacity(e, &R3).unwrap_or_else(|err| panic!("{err}"));
        let fixed = |provides, uses| Capacity {
            provides,
            uses: CapacityUse::Fixed(uses),
        };
        assert_eq!(c("8"), fixed(8.0, 0.0));
        assert_eq!(c("[2]"), fixed(0.0, 2.0));
        assert_eq!(c("8/[6]"), fixed(8.0, 6.0));
        assert_eq!(c("Rating * 2/[Rating]"), fixed(6.0, 3.0));
        assert_eq!(c("[-Rating]"), fixed(0.0, -3.0));
        assert_eq!(c("[*]").uses, CapacityUse::Any);
    }
}
