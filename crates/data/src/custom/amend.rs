//! Files that change entries in place. Each element of such a file stands for the elements of the
//! same name in the game data, and may say in its attributes which of them and what to do.

use std::collections::HashMap;

use personafix_core::model::said::Said;
use personafix_core::say;
use regex::{Regex, RegexBuilder};

use super::path::{self, Expr, Op, Work, cut, short};
use crate::xml::Node;

const OPERATION: &str = "amendoperation";
const FILTER: &str = "xpathfilter";
const ADD: &str = "addifnotfound";
const PATTERN: &str = "regexpattern";
pub(crate) const IS_ID: &str = "isidnode";
/// Instructions, which are no part of the entry.
const INSTRUCTIONS: [&str; 5] = [OPERATION, FILTER, ADD, PATTERN, IS_ID];

/// No field is longer than this after a replacement.
const LONGEST: usize = 100_000;
/// Fields that say together which entry is meant.
const MOST_IDS: usize = 20;
/// Messages kept of a file. More are only counted.
const MOST_TOLD: usize = 100;

/// Characters of the way to an entry in a message.
const LONGEST_PATH: usize = 300;

const LONGEST_PATTERN: usize = 1_000;
/// Bytes a pattern may take once it is compiled.
const PATTERN_SIZE: usize = 1 << 17;
/// Steps that compiling a pattern counts for, and going through a byte with it.
const COMPILE: usize = 200_000;
const SEARCH: usize = 100;
/// Bytes that an attribute takes beside its name and text.
const ATTRIBUTE: usize = 150;
/// Bytes that a replacement could write in the worst case.
const MOST_WRITTEN: usize = 10_000_000;
/// Compiled patterns that are kept.
const MOST_PATTERNS: usize = 50;

/// One element on the way from the root, and which of those with its name.
#[derive(Clone)]
struct Level {
    tag: String,
    only: Option<Expr>,
    /// For messages.
    shown: String,
}

/// Where an element is: the number of the child at each level.
type Place = Vec<usize>;

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Inside,
    Remove,
    Replace,
    Append,
    Search,
}

/// Changes a data file. Its entries may have no tag: every tag stands for them.
pub struct Amending<'a> {
    pub root: &'a mut Node,
    pub work: &'a mut Work,
    /// Bytes that may still be written.
    pub room: &'a mut Work,
    pub applied: usize,
    /// What can't be understood.
    pub problems: Vec<Said>,
    /// What found nothing to change.
    pub idle: Vec<Said>,
    path: Vec<Level>,
    /// Elements on the way that the game data doesn't have, with their depth. They are made when
    /// something is put into them.
    missing: Vec<(String, Node, usize)>,
    /// None: it can't be read.
    patterns: HashMap<String, Option<Regex>>,
}

pub fn is_true(text: &str) -> bool {
    text.eq_ignore_ascii_case("true")
}

/// A copy without instructions.
pub(super) fn stripped(node: &Node) -> Node {
    let own = |(name, _): &&(String, String)| !INSTRUCTIONS.contains(&name.as_str());
    Node {
        attrs: node.attrs.iter().filter(own).cloned().collect(),
        text: node.text.trim().to_string(),
        children: node
            .children
            .iter()
            .map(|(tag, c)| (tag.clone(), stripped(c)))
            .collect(),
        row: None,
    }
}

/// About the memory it takes, here and in the lists made from it.
fn weight(node: &Node) -> usize {
    let attrs = node
        .attrs
        .iter()
        .map(|(k, v)| ATTRIBUTE + k.len() + v.len());
    let children = node.children.iter().map(|(t, c)| t.len() + weight(c));
    200 + node.text.len() + attrs.sum::<usize>() + children.sum::<usize>()
}

fn at<'n>(root: &'n Node, place: &[usize]) -> &'n Node {
    place.iter().fold(root, |node, i| &node.children[*i].1)
}

fn at_mut<'n>(root: &'n mut Node, place: &[usize]) -> &'n mut Node {
    place.iter().fold(root, |node, i| &mut node.children[*i].1)
}

/// The parts of a .NET replacement text as this library writes them.
fn replacement(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(dollar) = rest.find('$') {
        out.push_str(&rest[..dollar]);
        rest = &rest[dollar + 1..];
        let digits = rest.find(|c: char| !c.is_ascii_digit());
        let digits = digits.unwrap_or(rest.len());
        if digits > 0 {
            out.push_str(&format!("${{{}}}", &rest[..digits]));
            rest = &rest[digits..];
        } else if let Some(after) = rest.strip_prefix('&') {
            out.push_str("${0}");
            rest = after;
        } else if let Some(after) = rest.strip_prefix('$') {
            out.push_str("$$");
            rest = after;
        } else if rest.starts_with('{') {
            out.push('$');
        } else {
            out.push_str("$$");
        }
    }
    out + rest
}

impl<'a> Amending<'a> {
    pub fn new(root: &'a mut Node, work: &'a mut Work, room: &'a mut Work) -> Self {
        Amending {
            root,
            work,
            room,
            applied: 0,
            problems: vec![],
            idle: vec![],
            path: vec![],
            missing: vec![],
            patterns: HashMap::new(),
        }
    }

    fn pattern(&mut self, pattern: &str) -> Result<Option<Regex>, String> {
        if let Some(known) = self.patterns.get(pattern) {
            return Ok(known.clone());
        }
        if pattern.len() > LONGEST_PATTERN {
            return Ok(None);
        }
        self.work.spend(COMPILE)?;
        let mut builder = RegexBuilder::new(pattern);
        let compiled = builder.size_limit(PATTERN_SIZE).build().ok();
        if self.patterns.len() >= MOST_PATTERNS {
            self.patterns.clear();
        }
        self.patterns.insert(pattern.to_string(), compiled.clone());
        Ok(compiled)
    }

    /// Err: the file asks for more than it may.
    pub fn file(&mut self, changes: &Node) -> Result<(), String> {
        for (tag, change) in &changes.children {
            self.amend(tag, change)?;
        }
        Ok(())
    }

    fn select(&mut self, depth: usize) -> Result<Vec<Place>, String> {
        let mut found: Vec<Place> = vec![vec![]];
        for level in &self.path[..depth] {
            let mut next = vec![];
            for place in found {
                let children = &at(self.root, &place).children;
                self.work.spend(1 + children.len())?;
                for (i, (tag, child)) in children.iter().enumerate() {
                    let named = tag.is_empty() || *tag == level.tag;
                    let fits = named
                        && match &level.only {
                            Some(only) => path::meets(only, child, self.work)?,
                            None => true,
                        };
                    if fits {
                        next.push([place.as_slice(), &[i]].concat());
                    }
                }
            }
            found = next;
        }
        Ok(found)
    }

    /// A message, or nothing when enough are kept: then it only counts.
    fn here(&self, told: usize, what: impl Fn() -> Said) -> Said {
        if told >= MOST_TOLD {
            return Said::default();
        }
        let path: Vec<&str> = self.path.iter().map(|l| l.shown.as_str()).collect();
        let entry = cut(&path.join("/"), LONGEST_PATH);
        say!("{entry}: {what}", entry, what = what())
    }

    fn problem(&mut self, what: impl Fn() -> Said) {
        let text = self.here(self.problems.len(), what);
        self.problems.push(text);
    }

    fn found_nothing(&mut self, what: Said) {
        let text = self.here(self.idle.len(), || what.clone());
        self.idle.push(text);
    }

    /// Which elements of its name it is about.
    fn only(tag: &str, change: &Node, removes: bool) -> Result<Level, String> {
        let level = |only, shown| Level {
            tag: tag.to_string(),
            only,
            shown,
        };
        if let Some(filter) = change.attr(FILTER) {
            if filter.trim().is_empty() {
                return Ok(level(None, short(tag)));
            }
            let shown = format!("{}[{}]", short(tag), short(filter));
            return Ok(level(Some(path::parse(filter)?), shown));
        }
        let ids = Self::ids(change, removes);
        if ids.len() > MOST_IDS {
            return Err(format!("there are more than {MOST_IDS} fields to look for"));
        }
        let only = ids.iter().map(|(tag, node)| {
            let field = path::field(tag);
            let text = Expr::Text(node.text.trim().to_string());
            Expr::Two(Op::Equal, Box::new(field), Box::new(text))
        });
        let only = only.reduce(|a, b| Expr::Two(Op::And, Box::new(a), Box::new(b)));
        let shown = match ids.first() {
            Some((_, node)) => format!("{}[{}]", short(tag), short(node.text.trim())),
            None => short(tag),
        };
        Ok(level(only, shown))
    }

    /// The fields that say which entry is meant.
    fn ids(change: &Node, removes: bool) -> Vec<&(String, Node)> {
        if change.attr(FILTER).is_some() {
            return vec![];
        }
        let first = |tag: &str| change.children.iter().find(|(t, _)| t == tag);
        // Some lists hold names only; there a name isn't what to look for.
        let names = removes || change.children.iter().any(|(t, _)| t != "name");
        let own = first("id").or(first("name").filter(|_| names));
        let marked = |c: &&(String, Node)| c.1.attr(IS_ID).is_some_and(is_true);
        let marked = change.children.iter().filter(marked);
        own.into_iter().chain(marked).collect()
    }

    fn amend(&mut self, tag: &str, change: &Node) -> Result<(), String> {
        let asked = change.attr(OPERATION).unwrap_or_default().to_lowercase();
        let level = match Self::only(tag, change, asked == "remove") {
            Ok(found) => found,
            Err(e) => {
                self.problem(|| Said::untranslated(format!("{}: {e}", short(tag))));
                return Ok(());
            }
        };
        let depth = self.path.len();
        self.path.push(level);
        let done = self.operate(tag, change, &asked, depth);
        self.path.pop();
        done
    }

    fn operate(
        &mut self,
        tag: &str,
        change: &Node,
        asked: &str,
        depth: usize,
    ) -> Result<(), String> {
        if asked == "addnode" {
            return self.add(tag, change, depth);
        }
        let targets = self.select(depth + 1)?;
        let mut adds = change.attr(ADD).is_some_and(is_true);
        let pattern = change.attr(PATTERN).filter(|p| !p.trim().is_empty());
        let operation = match asked {
            "remove" => Operation::Remove,
            "replace" => Operation::Replace,
            "append" => Operation::Append,
            "regexreplace" if pattern.is_some() => Operation::Search,
            "regexreplace" => Operation::Replace,
            "" | "recurse" if !change.children.is_empty() => Operation::Inside,
            "" | "recurse" if targets.is_empty() => Operation::Append,
            "" | "recurse" => {
                adds = adds || change.attr(ADD).is_none();
                Operation::Replace
            }
            other => {
                self.problem(|| say!("there is no operation {name}", name = short(other)));
                return Ok(());
            }
        };
        if operation == Operation::Inside && (!targets.is_empty() || !adds) {
            let known = self.missing.len();
            if targets.is_empty() {
                let mut empty = stripped(change);
                empty.children.clear();
                self.missing.push((tag.to_string(), empty, depth));
            }
            let ids = Self::ids(change, false);
            for child in &change.children {
                if !ids.iter().any(|id| std::ptr::eq(*id, child)) {
                    self.amend(&child.0, &child.1)?;
                }
            }
            // It may have been made in the meantime.
            self.missing.truncate(known);
            return Ok(());
        }
        if targets.is_empty() {
            let adds = operation == Operation::Append
                || (adds && matches!(operation, Operation::Inside | Operation::Replace));
            if !adds {
                self.found_nothing(say!("there is no such entry or field"));
                return Ok(());
            }
            // New elements wouldn't meet a condition.
            let first = self.missing.first().map_or(depth, |(.., depth)| *depth);
            if self.path[first..].iter().all(|l| l.only.is_none()) {
                for (tag, node, depth) in std::mem::take(&mut self.missing) {
                    let parents = self.select(depth)?;
                    self.put_into(&parents, &tag, &node)?;
                }
            }
            return self.add(tag, change, depth);
        }
        let new = stripped(change);
        match operation {
            Operation::Remove => {
                // From the end, so that the places of the others stay right.
                for place in targets.iter().rev() {
                    let (last, parent) = place.split_last().expect("a target is inside the root");
                    let from = &mut at_mut(self.root, parent).children;
                    // The ones behind it move up.
                    self.work.spend(1 + from.len() - last)?;
                    from.remove(*last);
                }
            }
            Operation::Replace | Operation::Inside => {
                for place in &targets {
                    self.room.spend(weight(&new))?;
                    let old = at_mut(self.root, place);
                    let row = old.row;
                    *old = new.clone();
                    old.row = row;
                }
            }
            Operation::Append if new.children.is_empty() && new.text.is_empty() => {
                let filled = |p: &Place| {
                    let node = at(self.root, p);
                    !node.children.is_empty() || !node.text.is_empty()
                };
                if targets.iter().any(filled) {
                    let parents = self.select(depth)?;
                    self.put_into(&parents, tag, &new)?;
                }
            }
            Operation::Append => {
                for place in &targets {
                    self.room.spend(weight(&new))?;
                    let old = at_mut(self.root, place);
                    old.text.push_str(&new.text);
                    old.children.extend(new.children.iter().cloned());
                }
            }
            Operation::Search => {
                let pattern = pattern.unwrap_or_default();
                let Some(regex) = self.pattern(pattern)? else {
                    self.problem(|| say!("can't read the pattern {text}", text = short(pattern)));
                    return Ok(());
                };
                let by = replacement(&new.text);
                for place in &targets {
                    let old = at_mut(self.root, place);
                    if old.text.len() > LONGEST {
                        return Err("a field is too long to search".to_string());
                    }
                    // The replacement can be written at every place, and refer to all of it.
                    let most = (1 + old.text.len()).saturating_mul(1 + by.len());
                    if most > MOST_WRITTEN {
                        return Err("a field gets too long".to_string());
                    }
                    self.work.spend(most + SEARCH * (1 + old.text.len()))?;
                    let mut text = String::new();
                    let mut from = 0;
                    for found in regex.captures_iter(&old.text) {
                        let whole = found.get_match();
                        // To find the next one, all that is left may be looked through.
                        self.work
                            .spend(SEARCH * (1 + old.text.len() - whole.end()))?;
                        text.push_str(&old.text[from..whole.start()]);
                        found.expand(&by, &mut text);
                        from = whole.end();
                    }
                    text.push_str(&old.text[from..]);
                    self.room.spend(text.len())?;
                    if text.len() > LONGEST {
                        return Err("a field gets too long".to_string());
                    }
                    old.text = text;
                }
            }
        }
        if adds && operation != Operation::Remove {
            // Others of the same kind may not have the field yet.
            let has: std::collections::HashSet<&[usize]> =
                targets.iter().map(|t| &t[..t.len() - 1]).collect();
            let mut parents = self.select(depth)?;
            parents.retain(|p| !has.contains(p.as_slice()));
            self.put_into(&parents, tag, &new)?;
        }
        self.applied += 1;
        Ok(())
    }

    fn add(&mut self, tag: &str, change: &Node, depth: usize) -> Result<(), String> {
        let parents = self.select(depth)?;
        if parents.is_empty() {
            self.found_nothing(say!("there is no entry to put this into"));
            return Ok(());
        }
        self.put_into(&parents, tag, &stripped(change))?;
        self.applied += 1;
        Ok(())
    }

    fn put_into(&mut self, parents: &[Place], tag: &str, node: &Node) -> Result<(), String> {
        for place in parents {
            self.room.spend(weight(node))?;
            let parent = at_mut(self.root, place);
            parent.children.push((tag.to_string(), node.clone()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse_xml;
    use serde_json::{Value, json};

    const GUNS: &str = "<c><guns><gun><name>A</name><cost>10</cost><use>Pistols</use></gun>\
        <gun><name>B</name><cost>20F</cost><tags><tag>x</tag><tag>y</tag></tags></gun></guns></c>";

    fn amended(changes: &str) -> (Value, usize, Vec<Said>) {
        let mut root = parse_xml(GUNS).unwrap();
        // As entries of the catalogue are: without their tag.
        for (_, guns) in &mut root.children {
            guns.children.iter_mut().for_each(|(tag, _)| tag.clear());
        }
        let changes = parse_xml(&format!("<c><guns>{changes}</guns></c>")).unwrap();
        let (mut work, mut room) = (Work(1_000_000), Work(100_000));
        let mut amending = Amending::new(&mut root, &mut work, &mut room);
        amending.file(&changes).unwrap();
        let applied = amending.applied;
        let problems = [amending.problems, amending.idle].concat();
        let guns = root.children[0].1.children.iter();
        (
            Value::Array(guns.map(|(_, g)| g.to_json()).collect()),
            applied,
            problems,
        )
    }

    fn after(changes: &str) -> Value {
        let (guns, applied, problems) = amended(changes);
        assert_eq!(problems, Vec::<String>::new());
        assert!(applied > 0);
        guns
    }

    #[test]
    fn a_field_is_replaced_or_added() {
        let guns = after("<gun><name>A</name><cost>15</cost><new>n</new></gun>");
        assert_eq!(guns[0]["cost"], "15");
        assert_eq!(guns[0]["new"], "n");
        assert_eq!(guns[1]["cost"], "20F");
    }

    #[test]
    fn a_condition_picks_the_entries() {
        let guns = after("<gun xpathfilter=\"cost = '10'\"><use>Rifles</use></gun>");
        assert_eq!(guns[0]["use"], "Rifles");
        assert_eq!(guns[1].get("use"), None);
        // An empty one, or none, is about all of them, also those without the field.
        for all in [
            "<gun xpathfilter=''><use>R</use></gun>",
            "<gun><use>R</use></gun>",
        ] {
            let guns = after(all);
            assert_eq!(
                (&guns[0]["use"], &guns[1]["use"]),
                (&json!("R"), &json!("R"))
            );
        }
        let guns = after(
            "<gun><cost isidnode='True'>10</cost><use amendoperation='replace'>S</use></gun>",
        );
        assert_eq!(guns[0]["use"], "S");
    }

    #[test]
    fn entries_and_fields_are_removed() {
        let guns = after("<gun amendoperation='remove'><name>A</name></gun>");
        assert_eq!(guns.as_array().unwrap().len(), 1);
        let guns = after(
            "<gun><name>B</name><tags><tag amendoperation='remove' xpathfilter=\". = 'x'\"/></tags></gun>",
        );
        assert_eq!(guns[1]["tags"]["tag"], "y");
        let guns = after("<gun><name>B</name><tags><tag amendoperation='remove'/></tags></gun>");
        assert_eq!(guns[1]["tags"], "");
    }

    #[test]
    fn more_is_put_into_what_exists() {
        let guns = after(
            "<gun><name>B</name><tags amendoperation='append'><tag>z</tag></tags>\
             <cost amendoperation='append'>+</cost></gun>",
        );
        assert_eq!(guns[1]["tags"]["tag"], json!(["x", "y", "z"]));
        assert_eq!(guns[1]["cost"], "20F+");
        let guns = after("<gun amendoperation='addnode'><name>C</name></gun>");
        assert_eq!(guns[2], json!({"name": "C"}));
        let guns =
            after("<gun><name>B</name><tags><tag amendoperation='addnode'>x</tag></tags></gun>");
        assert_eq!(guns[1]["tags"]["tag"], json!(["x", "y", "x"]));
    }

    #[test]
    fn missing_elements_on_the_way_are_made() {
        let guns = after("<gun><name>A</name><a mark='1'><b><c>1</c><d>2</d></b></a></gun>");
        assert_eq!(
            guns[0]["a"],
            json!({"@mark": "1", "b": {"c": "1", "d": "2"}})
        );
        let guns = after("<gun><name>A</name><a addifnotfound='True'><b><c>1</c></b></a></gun>");
        assert_eq!(guns[0]["a"], json!({"b": {"c": "1"}}));
    }

    #[test]
    fn text_is_searched_and_replaced() {
        let guns = after(
            "<gun><cost amendoperation='regexreplace' regexpattern='([0-9]+)([FR]*)'>$1R$$</cost></gun>",
        );
        assert_eq!(
            (&guns[0]["cost"], &guns[1]["cost"]),
            (&json!("10R$"), &json!("20R$"))
        );
    }

    #[test]
    fn what_has_no_target_is_told() {
        for (change, told) in [
            (
                "<gun><name>Z</name><cost>1</cost></gun>",
                "guns/gun[Z]/cost: there is no entry",
            ),
            (
                "<gun amendoperation='remove'><name>Z</name></gun>",
                "guns/gun[Z]: there is no such",
            ),
            (
                "<gun><name>A</name><no amendoperation='replace'>1</no></gun>",
                "guns/gun[A]/no: there is no such",
            ),
            (
                "<gun><name>A</name><cost amendoperation='x'>1</cost></gun>",
                "there is no operation x",
            ),
            (
                "<gun xpathfilter='//x'><cost>1</cost></gun>",
                "can't read the condition",
            ),
            (
                "<gun><cost amendoperation='regexreplace' regexpattern='(?=x'>1</cost></gun>",
                "can't read the pattern",
            ),
        ] {
            let (guns, applied, problems) = amended(change);
            assert!(
                problems.iter().any(|p| p.contains(told)),
                "{change}: {problems:?}"
            );
            assert_eq!(applied, 0, "{change}");
            assert_eq!(guns.as_array().unwrap().len(), 2);
        }
    }

    /// How a file goes with this much work.
    fn with_work(changes: &str, work: usize) -> Result<Vec<Said>, String> {
        let mut root = parse_xml(GUNS).unwrap();
        let changes = parse_xml(&format!("<c><guns>{changes}</guns></c>")).unwrap();
        let (mut work, mut room) = (Work(work), Work(10_000_000));
        let mut amending = Amending::new(&mut root, &mut work, &mut room);
        amending.file(&changes)?;
        Ok([amending.problems, amending.idle].concat())
    }

    #[test]
    fn patterns_cost_work_even_without_text() {
        let search = |pattern: &str| {
            format!("<cost amendoperation='regexreplace' regexpattern='{pattern}'>1</cost>")
        };
        let on_all = |inside: String| format!("<gun>{inside}</gun>");
        let different: String = (0..200).map(|n| search(&format!("a{n}"))).collect();
        assert!(with_work(&on_all(different.clone()), 1_000_000).is_err());
        assert!(with_work(&on_all(different), 100_000_000).is_ok());
        // One that is known by now costs less.
        assert!(with_work(&on_all(search("a").repeat(200)), 1_000_000).is_ok());
        let long = on_all(search(&"a".repeat(5_000)));
        assert!(with_work(&long, 10_000_000).unwrap()[0].contains("pattern"));
        assert!(
            with_work(&on_all(search("(a{99}){99}")), 10_000_000).unwrap()[0].contains("pattern")
        );
    }

    #[test]
    fn each_place_a_pattern_finds_costs_work() {
        // Every place is held against all that follows it.
        let long = format!("<use>{}</use>", "x".repeat(5_000));
        let search = "<use amendoperation='regexreplace' regexpattern='x(x*y)?'>x</use>";
        let changes = format!("<gun><name>A</name>{long}{search}</gun>");
        assert!(with_work(&changes, 20_000_000).is_err());
        let once = changes.replace("x(x*y)?", "^x");
        assert_eq!(with_work(&once, 20_000_000), Ok(vec![]));
    }

    #[test]
    fn attributes_and_long_names_count() {
        let attributes: String = (0..500).map(|n| format!("a{n}='' ")).collect();
        let node = parse_xml(&format!("<x {attributes}/>")).unwrap();
        assert!(weight(&node) > 500 * 100);
        let changes = format!("<{0} amendoperation='x'>1</{0}>", "g".repeat(5_000));
        let told = with_work(&changes, 100_000_000).unwrap();
        assert!(told[0].len() < 500, "{told:?}");
    }

    #[test]
    fn an_entry_is_looked_for_by_a_few_fields() {
        let marks = "<use isidnode='True'>x</use>".repeat(50_000);
        let problems = with_work(&format!("<gun>{marks}</gun>"), 100_000_000).unwrap();
        assert!(
            problems[0].contains("fields to look for"),
            "{}",
            problems[0]
        );
    }

    #[test]
    fn removing_and_telling_have_limits() {
        // Taking many out of one list, one after the other.
        let mut root = parse_xml(&format!("<c><g>{}</g></c>", "<x/>".repeat(2_000))).unwrap();
        let changes = parse_xml("<c><g><x amendoperation='remove'/></g></c>").unwrap();
        let mut run = |work| {
            let (mut work, mut room) = (Work(work), Work(1_000));
            Amending::new(&mut root, &mut work, &mut room).file(&changes)
        };
        assert!(run(100_000).is_ok());
        assert!(root.children[0].1.children.is_empty());

        let long = "x".repeat(9_000);
        let nothing = "<cost amendoperation='replace'>1</cost>".repeat(500);
        let changes = format!("<gun xpathfilter=\"name = '{long}'\">{nothing}</gun>");
        let told = with_work(&changes, 100_000_000).unwrap();
        assert_eq!(told.len(), 500);
        assert!(told.iter().map(|t| t.len()).sum::<usize>() < 100_000);
    }

    #[test]
    fn a_file_cannot_make_the_data_huge() {
        let mut root = parse_xml(GUNS).unwrap();
        let grow =
            "<cost amendoperation='regexreplace' regexpattern='^.*$'>$0$0$0$0$0$0$0$0$0$0</cost>";
        let changes = format!("<c><guns><gun>{}</gun></guns></c>", grow.repeat(30));
        let changes = parse_xml(&changes).unwrap();
        let (mut work, mut room) = (Work(usize::MAX), Work(usize::MAX));
        let done = Amending::new(&mut root, &mut work, &mut room).file(&changes);
        assert!(done.is_err());
    }
}
