//! The part of XPath that custom data uses to say which entries it is about: conditions on an
//! element's own fields. Going up, to the root or to all descendants is refused.

use crate::xml::Node;

/// What is left of the work that one folder may cause.
#[derive(Debug)]
pub struct Work(pub usize);

impl Work {
    pub fn spend(&mut self, amount: usize) -> Result<(), String> {
        let left = self.0.checked_sub(amount);
        self.0 = left.unwrap_or(0);
        left.map(|_| ()).ok_or("this is too much work".to_string())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Text(String),
    Number(f64),
    Path(Vec<Step>),
    Call(String, Vec<Expr>),
    Two(Op, Box<Expr>, Box<Expr>),
    Minus(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Or,
    And,
    Equal,
    Unequal,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    Myself,
    Any,
    Tag(String),
    Attribute(String),
    Content,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    test: Test,
    filters: Vec<Expr>,
}

/// The elements of this name.
pub fn field(tag: &str) -> Expr {
    Expr::Path(vec![Step {
        test: Test::Tag(tag.to_string()),
        filters: vec![],
    }])
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Text(String),
    Number(f64),
    Sign(&'static str),
}

const SIGNS: [&str; 17] = [
    "!=", "<=", ">=", "..", "//", "(", ")", "[", "]", ",", "/", "@", "=", "<", ">", "+", "-",
];

fn tokens(source: &str) -> Result<Vec<Token>, String> {
    let mut out = vec![];
    let mut rest = source.trim_start();
    while let Some(first) = rest.chars().next() {
        let length = if first == '"' || first == '\'' {
            let end = rest[1..].find(first).ok_or("a text without an end")?;
            out.push(Token::Text(rest[1..=end].to_string()));
            end + 2
        } else if first.is_ascii_digit() {
            let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
            let end = end.unwrap_or(rest.len());
            let number = rest[..end].parse();
            out.push(Token::Number(
                number.map_err(|_| format!("no number: {}", &rest[..end]))?,
            ));
            end
        } else if let Some(sign) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
            out.push(Token::Sign(sign));
            sign.len()
        } else if first == '.' || first == '*' {
            out.push(Token::Sign(if first == '.' { "." } else { "*" }));
            1
        } else if first.is_alphabetic() || first == '_' {
            let part = |c: char| c.is_alphanumeric() || "_-.".contains(c);
            let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
            out.push(Token::Word(rest[..end].to_string()));
            end
        } else {
            return Err(format!("unexpected {first}"));
        };
        rest = rest[length..].trim_start();
    }
    Ok(out)
}

struct Parser {
    tokens: std::iter::Peekable<std::vec::IntoIter<Token>>,
    depth: usize,
    operators: usize,
}

/// Least binding first.
const LEVELS: [&[(&str, Op)]; 5] = [
    &[("or", Op::Or)],
    &[("and", Op::And)],
    &[("=", Op::Equal), ("!=", Op::Unequal)],
    &[
        ("<=", Op::LessEqual),
        (">=", Op::GreaterEqual),
        ("<", Op::Less),
        (">", Op::Greater),
    ],
    &[("+", Op::Add), ("-", Op::Subtract)],
];

/// How many brackets may be inside each other.
const DEEPEST: usize = 20;
/// Each operator makes the condition one level deeper, and following it recurses.
const MOST_OPERATORS: usize = 200;
/// Characters of a condition.
const LONGEST: usize = 10_000;

impl Parser {
    fn take(&mut self, sign: &str) -> bool {
        self.tokens.next_if(|t| is(t, sign)).is_some()
    }

    fn expect(&mut self, sign: &str) -> Result<(), String> {
        match self.take(sign) {
            true => Ok(()),
            false => Err(format!("{sign} is missing")),
        }
    }

    fn level(&mut self, at: usize) -> Result<Expr, String> {
        let Some(operators) = LEVELS.get(at) else {
            return self.single();
        };
        let mut left = self.level(at + 1)?;
        while let Some((_, op)) = operators.iter().find(|(sign, _)| self.take(sign)) {
            self.operators += 1;
            if self.operators > MOST_OPERATORS {
                return Err(format!("more than {MOST_OPERATORS} operators"));
            }
            let right = self.level(at + 1)?;
            left = Expr::Two(*op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn nested(&mut self) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("too many brackets inside each other".to_string());
        }
        let found = self.level(0);
        self.depth -= 1;
        found
    }

    fn single(&mut self) -> Result<Expr, String> {
        match self.tokens.next() {
            Some(Token::Text(t)) => Ok(Expr::Text(t)),
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::Sign("-")) => {
                self.depth += 1;
                if self.depth > DEEPEST {
                    return Err("too many signs".to_string());
                }
                let of = self.single()?;
                self.depth -= 1;
                Ok(Expr::Minus(Box::new(of)))
            }
            Some(Token::Sign("(")) => {
                let inner = self.nested()?;
                self.expect(")")?;
                Ok(inner)
            }
            Some(Token::Word(name)) if name != "text" && self.take("(") => {
                let mut arguments = vec![];
                while !self.take(")") {
                    if !arguments.is_empty() {
                        self.expect(",")?;
                    }
                    arguments.push(self.nested()?);
                }
                let (least, most) = match name.as_str() {
                    "true" | "false" => (0, 0),
                    "not" | "count" => (1, 1),
                    "string-length" | "string" | "number" | "normalize-space" => (0, 1),
                    "contains" | "starts-with" => (2, 2),
                    "substring" => (2, 3),
                    _ => return Err(format!("{name}() isn't known here")),
                };
                if arguments.len() < least || arguments.len() > most {
                    return Err(format!("{name}() with {} arguments", arguments.len()));
                }
                Ok(Expr::Call(name, arguments))
            }
            Some(first) => {
                let mut steps = vec![self.step(first)?];
                while self.take("/") {
                    let next = self.tokens.next().ok_or("it ends with /")?;
                    steps.push(self.step(next)?);
                }
                Ok(Expr::Path(steps))
            }
            None => Err("it ends too early".to_string()),
        }
    }

    fn step(&mut self, first: Token) -> Result<Step, String> {
        let test = match first {
            Token::Sign(".") => Test::Myself,
            Token::Sign("*") => Test::Any,
            Token::Sign("@") => match self.tokens.next() {
                Some(Token::Word(name)) => Test::Attribute(name),
                _ => return Err("a name is missing after @".to_string()),
            },
            Token::Word(name) if name == "text" && self.take("(") => {
                self.expect(")")?;
                Test::Content
            }
            Token::Word(name) => Test::Tag(name),
            Token::Sign(sign) => return Err(format!("{sign} isn't known here")),
            _ => return Err("a name is missing".to_string()),
        };
        let mut filters = vec![];
        while self.take("[") {
            filters.push(self.nested()?);
            self.expect("]")?;
        }
        Ok(Step { test, filters })
    }
}

fn is(token: &Token, sign: &str) -> bool {
    match token {
        Token::Sign(s) => *s == sign,
        Token::Word(w) => w == sign && (sign == "or" || sign == "and"),
        _ => false,
    }
}

/// The start of a text, for messages.
pub fn short(text: &str) -> String {
    cut(text, 100)
}

pub fn cut(text: &str, characters: usize) -> String {
    match text.char_indices().nth(characters) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

pub fn parse(source: &str) -> Result<Expr, String> {
    if source.len() > LONGEST {
        let start = short(source);
        return Err(format!("the condition {start} is too long"));
    }
    let read = || {
        let tokens = tokens(source)?.into_iter().peekable();
        let mut parser = Parser {
            tokens,
            depth: 0,
            operators: 0,
        };
        let expr = parser.level(0)?;
        match parser.tokens.next() {
            None => Ok(expr),
            Some(_) => Err("there is something after its end".to_string()),
        }
    };
    read().map_err(|e: String| format!("can't read the condition {}: {e}", short(source)))
}

#[derive(Clone, Copy)]
enum At<'a> {
    Node(&'a Node),
    Text(&'a str),
}

enum Value<'a> {
    Found(Vec<At<'a>>),
    Text(String),
    Number(f64),
    Truth(bool),
}

/// All text inside, as XPath has it.
fn content(node: &Node, out: &mut String) {
    out.push_str(node.text.trim());
    node.children.iter().for_each(|(_, c)| content(c, out));
}

/// Elements and bytes that [`content`] goes through.
fn weight(node: &Node) -> usize {
    let children = node.children.iter().map(|(_, c)| weight(c));
    1 + node.text.len() + children.sum::<usize>()
}

impl At<'_> {
    fn weight(&self) -> usize {
        match self {
            At::Node(node) => weight(node),
            At::Text(text) => 1 + text.len(),
        }
    }

    fn text(&self) -> String {
        match self {
            At::Node(node) => {
                let mut out = String::new();
                content(node, &mut out);
                out
            }
            At::Text(text) => text.to_string(),
        }
    }
}

fn number(text: &str) -> f64 {
    text.trim().parse().unwrap_or(f64::NAN)
}

impl Value<'_> {
    /// How many there are to compare, and what reading them costs.
    fn size(&self) -> (usize, usize) {
        match self {
            Value::Found(all) => (all.len(), all.iter().map(At::weight).sum()),
            Value::Text(t) => (1, 1 + t.len()),
            Value::Number(_) | Value::Truth(_) => (1, 1),
        }
    }

    fn truth(&self) -> bool {
        match self {
            Value::Found(all) => !all.is_empty(),
            Value::Text(t) => !t.is_empty(),
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::Truth(t) => *t,
        }
    }

    fn text(&self) -> String {
        match self {
            Value::Found(all) => all.first().map(At::text).unwrap_or_default(),
            Value::Text(t) => t.clone(),
            Value::Number(n) => n.to_string(),
            Value::Truth(t) => t.to_string(),
        }
    }

    fn number(&self) -> f64 {
        match self {
            Value::Number(n) => *n,
            Value::Truth(t) => f64::from(u8::from(*t)),
            other => number(&other.text()),
        }
    }
}

fn compare(op: Op, left: &Value, right: &Value) -> bool {
    let equal = |same: bool| same == (op == Op::Equal);
    let ordered = |a: f64, b: f64| match op {
        Op::Less => a < b,
        Op::LessEqual => a <= b,
        Op::Greater => a > b,
        _ => a >= b,
    };
    let equality = matches!(op, Op::Equal | Op::Unequal);
    match (left, right) {
        (Value::Truth(_), _) | (_, Value::Truth(_)) if equality => {
            equal(left.truth() == right.truth())
        }
        // One of the elements found is enough.
        (Value::Found(all), other) => {
            let one = |a: &At| compare(op, &Value::Text(a.text()), other);
            all.iter().any(one)
        }
        (other, Value::Found(all)) => {
            let one = |a: &At| compare(op, other, &Value::Text(a.text()));
            all.iter().any(one)
        }
        (Value::Number(_), _) | (_, Value::Number(_)) if equality => {
            equal(left.number() == right.number())
        }
        _ if equality => equal(left.text() == right.text()),
        _ => ordered(left.number(), right.number()),
    }
}

fn value<'a>(expr: &Expr, here: At<'a>, work: &mut Work) -> Result<Value<'a>, String> {
    work.spend(1)?;
    Ok(match expr {
        Expr::Text(t) => {
            work.spend(t.len())?;
            Value::Text(t.clone())
        }
        Expr::Number(n) => Value::Number(*n),
        Expr::Minus(of) => Value::Number(-value(of, here, work)?.number()),
        Expr::Path(steps) => {
            let found = follow(steps, here, work)?;
            // Whatever is done with them reads all that is inside.
            for at in &found {
                work.spend(at.weight())?;
            }
            Value::Found(found)
        }
        Expr::Two(Op::Or, a, b) => {
            Value::Truth(value(a, here, work)?.truth() || value(b, here, work)?.truth())
        }
        Expr::Two(Op::And, a, b) => {
            Value::Truth(value(a, here, work)?.truth() && value(b, here, work)?.truth())
        }
        Expr::Two(op, a, b) => {
            let (a, b) = (value(a, here, work)?, value(b, here, work)?);
            match op {
                Op::Add => Value::Number(a.number() + b.number()),
                Op::Subtract => Value::Number(a.number() - b.number()),
                _ => {
                    // Each on one side is held against each on the other.
                    let ((many_a, cost_a), (many_b, cost_b)) = (a.size(), b.size());
                    work.spend(many_a.saturating_mul(cost_b))?;
                    work.spend(many_b.saturating_mul(cost_a))?;
                    Value::Truth(compare(*op, &a, &b))
                }
            }
        }
        Expr::Call(name, arguments) => {
            let given: Vec<Value> = arguments
                .iter()
                .map(|a| value(a, here, work))
                .collect::<Result<_, _>>()?;
            if given.is_empty() {
                work.spend(here.weight())?;
            }
            let text = |at: usize| given.get(at).map_or_else(|| here.text(), Value::text);
            match name.as_str() {
                "true" => Value::Truth(true),
                "false" => Value::Truth(false),
                "not" => Value::Truth(!given[0].truth()),
                "count" => match &given[0] {
                    Value::Found(all) => Value::Number(all.len() as f64),
                    _ => return Err("count() needs a path".to_string()),
                },
                "string" => Value::Text(text(0)),
                "number" => Value::Number(number(&text(0))),
                "string-length" => Value::Number(text(0).chars().count() as f64),
                "normalize-space" => {
                    let text = text(0);
                    let words: Vec<&str> = text.split_whitespace().collect();
                    Value::Text(words.join(" "))
                }
                "contains" => Value::Truth(text(0).contains(&text(1))),
                "starts-with" => Value::Truth(text(0).starts_with(&text(1))),
                // Counts from 1.
                "substring" => {
                    let from = given[1].number().round();
                    let to = given.get(2).map_or(f64::MAX, |n| from + n.number().round());
                    let part = text(0);
                    let part = part.chars().enumerate().filter(|(at, _)| {
                        let at = *at as f64 + 1.0;
                        at >= from && at < to
                    });
                    Value::Text(part.map(|(_, c)| c).collect())
                }
                _ => return Err(format!("{name}() isn't known here")),
            }
        }
    })
}

fn follow<'a>(steps: &[Step], from: At<'a>, work: &mut Work) -> Result<Vec<At<'a>>, String> {
    let mut found = vec![from];
    for step in steps {
        let mut next = vec![];
        work.spend(found.len())?;
        for at in found {
            let candidates: Vec<At> = match (&step.test, at) {
                (Test::Myself, at) => vec![at],
                (Test::Attribute(name), At::Node(n)) => {
                    n.attr(name).map(At::Text).into_iter().collect()
                }
                (Test::Content, At::Node(n)) if !n.text.is_empty() => vec![At::Text(&n.text)],
                (Test::Any, At::Node(n)) => n.children.iter().map(|(_, c)| At::Node(c)).collect(),
                (Test::Tag(tag), At::Node(n)) => {
                    work.spend(n.children.len())?;
                    let named = n.children.iter().filter(|(t, _)| t == tag);
                    named.map(|(_, c)| At::Node(c)).collect()
                }
                _ => vec![],
            };
            work.spend(candidates.len())?;
            // A number stands for a position, which counts among these candidates.
            let mut kept = candidates;
            for filter in &step.filters {
                let mut passed = vec![];
                for (at, candidate) in kept.into_iter().enumerate() {
                    let fits = match value(filter, candidate, work)? {
                        Value::Number(n) => n == at as f64 + 1.0,
                        other => other.truth(),
                    };
                    if fits {
                        passed.push(candidate);
                    }
                }
                kept = passed;
            }
            next.extend(kept);
        }
        found = next;
    }
    Ok(found)
}

/// Whether an element meets a condition.
pub fn meets(expr: &Expr, node: &Node, work: &mut Work) -> Result<bool, String> {
    Ok(value(expr, At::Node(node), work)?.truth())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse_xml;

    fn holds(condition: &str) -> Result<bool, String> {
        let node = parse_xml(
            "<w kind='a,b'><name>Long Gun</name><cost>120</cost><mods><name>Scope</name>\
             <name>Sling</name></mods><gear><name>Case</name><rating>2</rating></gear></w>",
        )?;
        meets(&parse(condition)?, &node, &mut Work(1000))
    }

    #[test]
    fn conditions_on_fields() {
        for yes in [
            "name = 'Long Gun'",
            "mods/name = \"Sling\" and not(hide)",
            "mods/name != 'Sling'",
            "mods/name[. = 'Scope']",
            "gear[name = 'Case' and rating = '2' and not(gears)]",
            "cost > 100 or nothing",
            "cost - 20 = 100",
            "cost + 1 >= 121",
            "contains(name, 'Gun') and starts-with(name,'Long')",
            "count(mods/name[. = 'Bipod']) = 0",
            "count(mods/*) = 2",
            "string-length(name) = 8",
            "substring(name, string-length(name) - 2) = 'Gun'",
            "substring(name, 1, 4) = 'Long'",
            "@kind = 'a,b'",
            "(name = 'No' or cost = 120) and mods",
            "mods/name[2] = 'Sling'",
            "gear/name/text() = 'Case'",
        ] {
            assert_eq!(holds(yes), Ok(true), "{yes}");
        }
        for no in [
            "name = 'Gun'",
            "hide",
            "not(mods)",
            "cost < 120",
            "name > 1",
            "cost != 120",
            "false()",
        ] {
            assert_eq!(holds(no), Ok(false), "{no}");
        }
    }

    #[test]
    fn what_it_cannot_do_is_said() {
        for bad in [
            "",
            "name =",
            "../name = 'x'",
            "//name",
            "/chummer/x",
            "name = 'x",
            "document('x')",
            "not(a, b)",
            "count('x')",
            "a b",
            "a[1",
            "name $ 2",
        ] {
            assert!(holds(bad).is_err(), "{bad}");
        }
        assert!(holds(&"(".repeat(5000)).is_err());
        assert!(holds(&"-".repeat(5000)).is_err());
    }

    #[test]
    fn long_conditions_are_refused() {
        for (first, more) in [("1", "+1"), ("a", " or a"), ("a", "/a"), ("a", "[1]")] {
            assert!(
                parse(&format!("{first}{}", more.repeat(20))).is_ok(),
                "{more}"
            );
            // Deep enough to be dangerous to follow, and to drop.
            assert!(
                parse(&format!("{first}{}", more.repeat(50_000))).is_err(),
                "{more}"
            );
        }
        // Told in a few words.
        assert!(parse(&"a ".repeat(50_000)).unwrap_err().len() < 500);
    }

    #[test]
    fn comparing_and_reading_costs_work() {
        let many = format!("<a>{}</a>", "<b>x</b>".repeat(100));
        let long = format!("<a><n>{}</n></a>", "x".repeat(10_000));
        let quoted = format!("'{}' = 'y'", "x".repeat(2_000));
        for (xml, condition) in [
            (&many, "b != b"),
            (&many, "b > b"),
            (&long, "contains(n, 'y')"),
            (&long, "contains(n/text(), 'y')"),
            (&long, "substring(n, 1, 2) = 'y'"),
            (&long, "string-length() = 1"),
            (&many, quoted.as_str()),
        ] {
            let node = parse_xml(xml).unwrap();
            let expr = parse(condition).unwrap();
            assert!(meets(&expr, &node, &mut Work(1900)).is_err(), "{condition}");
            assert!(
                meets(&expr, &node, &mut Work(200_000)).is_ok(),
                "{condition}"
            );
        }
    }

    #[test]
    fn work_is_limited() {
        let node = parse_xml("<a><b/><b/><b/><b/><b/><b/><b/><b/><b/><b/></a>").unwrap();
        let expr = parse("b[count(b) = 0] and b[count(b) = 0]").unwrap();
        assert!(meets(&expr, &node, &mut Work(20)).is_err());
        assert_eq!(meets(&expr, &node, &mut Work(500)), Ok(true));
    }
}
