//! Sheets that players write themselves. A template only picks from what our own sheets say: it
//! can't run anything or read files, and how much comes out of it is limited. The language is
//! described in `docs/own-sheets.md`.

use std::collections::{BTreeSet, HashMap};

use super::{Block, Column, Document, Options, Row, Section, Stat, Subject, Table, sections};
use crate::model::edition::Edition;

pub const MOST_BYTES: usize = 64 * 1024;
/// What a sheet can cost. See `cost`.
const STEPS: usize = 400_000;
const TOO_LONG: &str = "The sheet gets too long, so the rest is left out";
const DEEPEST: usize = 5;
const MOST_COLUMNS: usize = 20;
/// Of a column's or the sheet's name.
const LONGEST_LABEL: usize = 80;

/// One to start from.
pub const EXAMPLE: &str = include_str!("example.sheet");

/// The parts that can be asked for.
pub const SECTIONS: [&str; 40] = [
    "accounts",
    "armor",
    "attributes",
    "augmentations",
    "background",
    "calendar",
    "contacts",
    "critter",
    "dossier",
    "drugs",
    "foci",
    "forms",
    "gear",
    "groups",
    "house_rules",
    "identity",
    "initiation",
    "knowledge",
    "lifestyles",
    "martial",
    "matrix",
    "monitors",
    "movement",
    "notes",
    "other",
    "persona",
    "portrait",
    "power_tests",
    "powers",
    "qualities",
    "reminders",
    "reputation",
    "skills",
    "spells",
    "spirits",
    "sprites",
    "tradition",
    "values",
    "vehicles",
    "weapons",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub name: String,
    /// Those it is for. Empty: all.
    pub editions: Vec<Edition>,
    parts: Vec<Part>,
}

/// With the number of its line.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    line: usize,
    what: What,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Title(String),
    Heading(String),
    Text(String),
    /// Ends a text or table.
    Blank,
    Cells(Vec<String>),
    /// A whole part of our sheets, or only some fields of its tables and numbers.
    Section(String, Vec<String>),
    If(String, Vec<Part>),
    Each(String, Vec<Part>),
}

fn at(line: usize, problem: impl std::fmt::Display) -> String {
    format!("Line {line}: {problem}")
}

fn known(line: usize, id: &str) -> Result<String, String> {
    match SECTIONS.contains(&id) {
        true => Ok(id.to_string()),
        false => Err(at(line, format!("there is no part called \"{id}\""))),
    }
}

struct Reader<'a> {
    lines: std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'a>>>,
    problems: Vec<String>,
}

impl Reader<'_> {
    /// Up to the end of the file, or the `@end` that belongs to the line `open`.
    fn parts(&mut self, open: Option<usize>, depth: usize, in_each: bool) -> Vec<Part> {
        let mut out = vec![];
        while let Some((n, text)) = self.lines.next() {
            let line = n + 1;
            let text = text.trim();
            if text == "@end" {
                if open.is_some() {
                    return out;
                }
                self.problems.push(at(line, "@end without @if or @each"));
                continue;
            }
            match self.one(line, text, depth, in_each) {
                Ok(what) => out.push(Part { line, what }),
                Err(problem) => self.problems.push(problem),
            }
        }
        if let Some(line) = open {
            self.problems.push(at(line, "its @end is missing"));
        }
        out
    }

    /// Leaves out everything up to the `@end` that belongs to the line just read.
    fn skip(&mut self) {
        let mut open = 1;
        for (_, text) in self.lines.by_ref() {
            match text.split_whitespace().next() {
                Some("@if" | "@each") => open += 1,
                Some("@end") => open -= 1,
                _ => {}
            }
            if open == 0 {
                return;
            }
        }
    }

    fn one(
        &mut self,
        line: usize,
        text: &str,
        depth: usize,
        in_each: bool,
    ) -> Result<What, String> {
        if text.is_empty() {
            return Ok(What::Blank);
        }
        if let Some(cells) = text.strip_prefix('|') {
            let cells = cells.strip_suffix('|').unwrap_or(cells).split('|');
            let cells: Vec<String> = cells.map(|c| c.trim().to_string()).collect();
            return match cells.len() > MOST_COLUMNS {
                true => Err(at(line, format!("more than {MOST_COLUMNS} columns"))),
                false => Ok(What::Cells(cells)),
            };
        }
        if let Some(title) = text.strip_prefix("## ") {
            return Ok(What::Heading(title.trim().to_string()));
        }
        if let Some(title) = text.strip_prefix("# ") {
            return Ok(What::Title(title.trim().to_string()));
        }
        let Some(command) = text.strip_prefix('@') else {
            return Ok(What::Text(text.to_string()));
        };
        let (word, rest) = command.split_once(' ').unwrap_or((command, ""));
        let rest = rest.trim();
        // Read to its end also if something is wrong, so that its lines aren't taken for others.
        let inside = match word {
            "if" | "each" if depth >= DEEPEST => {
                self.skip();
                return Err(at(line, "too many @if inside each other"));
            }
            "if" | "each" => self.parts(Some(line), depth + 1, in_each || word == "each"),
            _ => vec![],
        };
        match word {
            "section" => {
                let (id, fields) = rest.split_once(':').unwrap_or((rest, ""));
                let mut own: Vec<String> = vec![];
                for field in fields.split(',').map(str::trim) {
                    if !field.is_empty() && !own.iter().any(|f| f == field) {
                        own.push(field.to_string());
                    }
                    if own.len() > MOST_COLUMNS {
                        return Err(at(line, format!("more than {MOST_COLUMNS} fields")));
                    }
                }
                Ok(What::Section(known(line, id.trim())?, own))
            }
            "if" => {
                known(line, rest.split('.').next().unwrap_or(""))?;
                Ok(What::If(rest.to_string(), inside))
            }
            "each" if in_each => Err(at(line, "@each can't be inside another")),
            "each" => Ok(What::Each(known(line, rest)?, inside)),
            _ => Err(at(line, format!("\"@{word}\" isn't known"))),
        }
    }
}

/// The template, or what is wrong with it.
pub fn parse(text: &str) -> Result<Template, Vec<String>> {
    if text.len() > MOST_BYTES {
        return Err(vec![format!("It is larger than {} KB", MOST_BYTES / 1024)]);
    }
    let mut reader = Reader {
        lines: text
            .trim_start_matches('\u{feff}')
            .lines()
            .enumerate()
            .peekable(),
        problems: vec![],
    };
    let mut template = Template {
        name: String::new(),
        editions: vec![],
        parts: vec![],
    };
    // Lines like "name: Mine" at the top say something about the template.
    while let Some((n, line)) = reader.lines.next_if(|(_, l)| !l.trim().is_empty()) {
        match line
            .split_once(':')
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            Some(("name", name)) => template.name = name.to_string(),
            Some(("editions", all)) => {
                for word in all.split([' ', ',']).filter(|w| !w.is_empty()) {
                    match word.parse() {
                        Ok(edition) => template.editions.push(edition),
                        Err(_) => reader
                            .problems
                            .push(at(n + 1, format!("no edition \"{word}\""))),
                    }
                }
            }
            _ => reader.problems.push(at(
                n + 1,
                "\"name:\" and \"editions:\" come first, then an empty line",
            )),
        }
    }
    if template.name.is_empty() {
        reader.problems.push(at(1, "its \"name:\" is missing"));
    }
    template.parts = reader.parts(None, 0, false);
    match reader.problems.is_empty() {
        true => Ok(template),
        false => Err(reader.problems),
    }
}

/// Fields that can be written as `{field}`, with their values.
pub(super) type Fields = HashMap<String, String>;

struct Writer<'a> {
    sections: HashMap<&'a str, (&'a Section, usize)>,
    /// What can be written anywhere: "name", and "attributes.body" for each number of a section.
    general: Fields,
    title: Option<String>,
    out: Vec<Section>,
    text: Vec<String>,
    table: Option<Table>,
    /// Portraits that are on the sheet already.
    shown: BTreeSet<usize>,
    steps: usize,
    problems: BTreeSet<String>,
}

pub(super) fn stats(blocks: &[Block]) -> impl Iterator<Item = &Stat> {
    let stats = blocks.iter().filter_map(|b| match b {
        Block::Stats { stats } => Some(stats),
        _ => None,
    });
    stats.flatten()
}

/// The things a section lists: the rows of each table, and vehicles and the like. All things of
/// one list have the same fields.
pub(super) fn lists(blocks: &[Block]) -> Vec<Vec<Fields>> {
    let mut out = vec![];
    let mut groups: Vec<Fields> = vec![];
    for block in blocks {
        match block {
            Block::Table(table) => {
                let rows = table.rows.iter().map(|row| {
                    let named = table.columns.iter().zip(&row.cells);
                    let mut fields: Fields = named
                        .map(|(c, cell)| (c.id.clone(), cell.clone()))
                        .collect();
                    fields.extend(table.empty.iter().map(|id| (id.clone(), String::new())));
                    fields.insert("details".to_string(), row.details.join("; "));
                    fields
                });
                out.push(rows.collect());
            }
            Block::Group { title, blocks } => {
                let all = stats(blocks).map(|s| (s.id.clone(), s.value.clone()));
                let mut fields: Fields = all.collect();
                fields.insert("title".to_string(), title.clone());
                groups.push(fields);
            }
            _ => {}
        }
    }
    let ids: BTreeSet<String> = groups.iter().flat_map(HashMap::keys).cloned().collect();
    for group in &mut groups {
        for id in &ids {
            group.entry(id.clone()).or_default();
        }
    }
    out.push(groups);
    out.retain(|list| !list.is_empty());
    out
}

/// The names in the text's `{}`.
fn names(text: &str) -> impl Iterator<Item = &str> {
    let parts = text.split('{').skip(1);
    parts.filter_map(|p| p.split_once('}').map(|(name, _)| name.trim()))
}

/// The fields that the lines between `@each` and `@end` want of a thing.
fn wanted(parts: &[Part], out: &mut BTreeSet<String>) {
    for part in parts {
        let mut add = |text: &str| {
            let own = names(text).filter(|name| !name.contains('.'));
            out.extend(own.map(str::to_string));
        };
        match &part.what {
            What::Title(text) | What::Heading(text) | What::Text(text) => add(text),
            What::Cells(cells) => cells.iter().for_each(|c| add(c)),
            What::If(_, inside) => wanted(inside, out),
            What::Blank | What::Section(..) | What::Each(..) => {}
        }
    }
}

/// Only the wanted fields of a block, in the wanted order.
fn only(block: &Block, fields: &[String], found: &mut BTreeSet<String>) -> Option<Block> {
    match block {
        Block::Stats { stats } => {
            let wanted = fields
                .iter()
                .filter_map(|f| stats.iter().find(|s| s.id == *f));
            let stats: Vec<Stat> = wanted.cloned().collect();
            found.extend(stats.iter().map(|s| s.id.clone()));
            (!stats.is_empty()).then_some(Block::Stats { stats })
        }
        Block::Table(table) => {
            found.extend(table.empty.iter().cloned());
            let places: Vec<usize> = fields
                .iter()
                .filter_map(|f| table.columns.iter().position(|c| c.id == *f))
                .collect();
            found.extend(places.iter().map(|p| table.columns[*p].id.clone()));
            let details = fields.iter().any(|f| f == "details");
            found.extend(details.then(|| "details".to_string()));
            let rows = table.rows.iter().map(|r| Row {
                cells: places.iter().map(|p| r.cells[*p].clone()).collect(),
                details: if details { r.details.clone() } else { vec![] },
                depth: r.depth,
            });
            (!places.is_empty()).then(|| {
                Block::Table(Table {
                    columns: places.iter().map(|p| table.columns[*p].clone()).collect(),
                    rows: rows.collect(),
                    ..table.clone()
                })
            })
        }
        Block::Group { title, blocks } => {
            let blocks = blocks.iter().filter_map(|b| only(b, fields, found));
            let blocks: Vec<Block> = blocks.collect();
            (!blocks.is_empty()).then(|| Block::Group {
                title: title.clone(),
                blocks,
            })
        }
        _ => None,
    }
}

const BLOCK: usize = 20;
const ROW: usize = 40;
const CELL: usize = 5;

/// What it takes to copy blocks and to lay them out: a step for each letter, and more for what
/// has room of its own.
fn cost(blocks: &[Block]) -> usize {
    let one = |block: &Block| match block {
        Block::Stats { stats } => {
            let stats = stats
                .iter()
                .map(|s| s.value.len() + s.label.len() + s.note.len());
            stats.map(|letters| letters + ROW).sum()
        }
        Block::Table(table) => {
            let labels = table.columns.iter().map(|c| c.label.len() + CELL);
            let rows = table.rows.iter().map(|r| {
                let texts = r.cells.iter().chain(&r.details);
                ROW + texts.map(|t| t.len() + CELL).sum::<usize>()
            });
            labels.chain(rows).sum()
        }
        Block::Text { title, text } => title.len() + text.len(),
        Block::Monitor(m) => m.label.len() + m.note.len() + CELL * m.boxes as usize,
        // Each is there once, so its size isn't the template's doing.
        Block::Picture { caption, .. } => caption.len(),
        Block::Group { title, blocks } => title.len() + cost(blocks),
    };
    blocks.iter().map(|b| BLOCK + one(b)).sum()
}

fn short(label: &str) -> String {
    match label.char_indices().nth(LONGEST_LABEL) {
        Some((end, _)) => format!("{}…", &label[..end]),
        None => label.to_string(),
    }
}

impl<'a> Writer<'a> {
    fn new(sections: &'a [Section], mut general: Fields, steps: usize) -> Self {
        for section in sections {
            let numbers = stats(&section.blocks);
            general.extend(numbers.map(|s| (format!("{}.{}", section.id, s.id), s.value.clone())));
        }
        let sections = sections
            .iter()
            .map(|s| (s.id.as_str(), (s, cost(&s.blocks))));
        Writer {
            sections: sections.collect(),
            general,
            title: None,
            out: vec![],
            text: vec![],
            table: None,
            shown: BTreeSet::new(),
            steps,
            problems: BTreeSet::new(),
        }
    }

    /// Everything that is done or written goes through here first. False: there is nothing left,
    /// and nothing more is done.
    fn pay(&mut self, steps: usize) -> bool {
        if steps > self.steps {
            self.steps = 0;
            self.problems.insert(TOO_LONG.to_string());
            return false;
        }
        self.steps -= steps;
        true
    }

    /// The text with values for its `{fields}`. Values are never read again.
    fn filled(&mut self, line: usize, text: &str, own: Option<&Fields>) -> Option<String> {
        if !self.pay(text.len()) {
            return None;
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            let Some((name, after)) = after.split_once('}') else {
                rest = &rest[before.len()..];
                break;
            };
            let name = name.trim();
            let value = own.and_then(|fields| fields.get(name));
            match value.or_else(|| self.general.get(name)).cloned() {
                Some(value) if !self.pay(value.len()) => return None,
                Some(value) => out.push_str(&value),
                None => self.miss(line, format!("this character has no \"{name}\"")),
            }
            rest = after;
        }
        out.push_str(rest);
        Some(out)
    }

    fn miss(&mut self, line: usize, problem: String) {
        self.problems.insert(at(line, problem));
    }

    fn here(&mut self) -> &mut Section {
        if self.out.is_empty() {
            self.out.push(Section::default());
        }
        self.out.last_mut().expect("one was just added")
    }

    /// Ends the text or table that lines were being added to.
    fn end(&mut self) {
        let text = std::mem::take(&mut self.text).join("\n");
        let block = super::text("", &text);
        let table = self.table.take().filter(|t| !t.rows.is_empty());
        let blocks = block.into_iter().chain(table.map(Block::Table));
        let blocks: Vec<Block> = blocks.collect();
        if !blocks.is_empty() {
            self.here().blocks.extend(blocks);
        }
    }

    fn cells(&mut self, line: usize, cells: &[String], own: Option<&Fields>) -> Option<()> {
        let columns = self.table.as_ref().map_or(cells.len(), |t| t.columns.len());
        if !self.pay(ROW + CELL * columns.max(cells.len())) {
            return None;
        }
        let filled = cells.iter().map(|c| self.filled(line, c, own));
        let mut cells = filled.collect::<Option<Vec<String>>>()?;
        if let Some(table) = &mut self.table {
            cells.resize(columns, String::new());
            table.rows.push(Row {
                cells,
                ..Default::default()
            });
            return Some(());
        }
        self.end();
        let columns = cells.into_iter().map(|label| Column {
            id: String::new(),
            number: label.ends_with('>'),
            label: short(label.trim_end_matches('>').trim_end()),
        });
        self.table = Some(Table {
            columns: columns.collect(),
            ..Default::default()
        });
        Some(())
    }

    fn copy(&mut self, line: usize, id: &str, fields: &[String]) -> Option<()> {
        self.end();
        let Some((section, cost)) = self.sections.get(id).copied() else {
            return Some(());
        };
        if !self.pay(cost) {
            return None;
        }
        let mut blocks: Vec<Block> = if fields.is_empty() {
            section.blocks.clone()
        } else {
            let mut found = BTreeSet::new();
            let some = section.blocks.iter();
            let some = some.filter_map(|b| only(b, fields, &mut found)).collect();
            let missing = fields.iter().filter(|f| !found.contains(*f));
            let missing = missing.map(|f| format!("\"{f}\"")).collect::<Vec<_>>();
            if !missing.is_empty() {
                let lists = lists(&section.blocks);
                let things = lists.iter().flat_map(|list| list[0].keys().cloned());
                let numbers = stats(&section.blocks).map(|s| s.id.clone());
                let there: BTreeSet<String> = things.chain(numbers).collect();
                let there = there.into_iter().collect::<Vec<_>>().join(", ");
                let missing = missing.join(", ");
                let problem =
                    format!("this character has no {missing} in {id}, which has: {there}");
                self.miss(line, problem);
            }
            some
        };
        blocks.retain(|b| match b {
            Block::Picture { portrait, .. } => self.shown.insert(*portrait),
            _ => true,
        });
        // Under a heading of the template's own, it doesn't need another.
        let own = self.out.last_mut();
        match own.filter(|s| s.id.is_empty() && s.blocks.is_empty()) {
            Some(own) => own.blocks = blocks,
            None => self.out.push(Section {
                id: section.id.clone(),
                title: section.title.clone(),
                blocks,
            }),
        }
        Some(())
    }

    /// The things of a section that have the fields the lines want.
    fn things(&mut self, line: usize, id: &str, inside: &[Part]) -> Option<Vec<Fields>> {
        let Some((section, cost)) = self.sections.get(id).copied() else {
            return Some(vec![]);
        };
        if !self.pay(cost) {
            return None;
        }
        let mut lists = lists(&section.blocks);
        let mut wanted_fields = BTreeSet::new();
        wanted(inside, &mut wanted_fields);
        // What no thing has is reported where it is written.
        wanted_fields.retain(|f| lists.iter().any(|list| list[0].contains_key(f)));
        let has_all = |list: &Vec<Fields>, fields: &BTreeSet<String>| {
            fields.iter().all(|f| list[0].contains_key(f))
        };
        if !lists.iter().any(|list| has_all(list, &wanted_fields)) {
            // "{name}" can be the character's.
            wanted_fields.retain(|f| !self.general.contains_key(f));
        }
        lists.retain(|list| has_all(list, &wanted_fields));
        if lists.is_empty() && !wanted_fields.is_empty() {
            let fields = wanted_fields.into_iter().collect::<Vec<_>>().join(", ");
            self.miss(line, format!("nothing in {id} has all of these: {fields}"));
        }
        Some(lists.into_iter().flatten().collect())
    }

    /// None: it got too long.
    fn write(&mut self, parts: &[Part], own: Option<&Fields>) -> Option<()> {
        for Part { line, what } in parts {
            if !self.pay(BLOCK) {
                return None;
            }
            match what {
                What::Title(title) => {
                    self.title = Some(short(&self.filled(*line, title, own)?));
                }
                What::Heading(title) => {
                    self.end();
                    let title = short(&self.filled(*line, title, own)?);
                    self.out.push(Section {
                        title,
                        ..Default::default()
                    });
                }
                What::Text(text) => {
                    if self.table.is_some() {
                        self.end();
                    }
                    let text = self.filled(*line, text, own)?;
                    self.text.push(text);
                }
                What::Blank => self.end(),
                What::Cells(cells) => self.cells(*line, cells, own)?,
                What::Section(id, fields) => self.copy(*line, id, fields)?,
                What::If(name, inside) => {
                    let there = self.sections.contains_key(name.as_str());
                    if there || self.general.contains_key(name) {
                        self.write(inside, own)?;
                    }
                }
                What::Each(id, inside) => {
                    for fields in self.things(*line, id, inside)? {
                        self.write(inside, Some(&fields))?;
                    }
                }
            }
        }
        Some(())
    }
}

/// The sheet, and what the template asks for that isn't there.
pub fn document(s: &Subject, template: &Template, options: &Options) -> (Document, Vec<String>) {
    written(s, template, options, STEPS)
}

fn written(
    s: &Subject,
    template: &Template,
    options: &Options,
    steps: usize,
) -> (Document, Vec<String>) {
    let sections = sections(s, options);
    let base = &s.character.base;
    let about = super::about(s);
    let general = [
        ("name", base.name.clone()),
        ("about", about.clone()),
        ("edition", base.edition.to_string()),
    ];
    let general = general.map(|(id, value)| (id.to_string(), value));
    let mut writer = Writer::new(&sections, general.into(), steps);
    // Ends early only if it got too long, which is among the problems then.
    let _ = writer.write(&template.parts, None);
    writer.end();
    let mut sections = writer.out;
    sections.retain(|s| !s.blocks.is_empty());
    let made = Document {
        title: writer.title.unwrap_or_else(|| base.name.clone()),
        subtitle: about,
        sections,
    };
    (made, writer.problems.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Shown;
    use super::*;

    fn made(text: &str) -> (Document, Vec<String>) {
        let template = parse(&format!("name: Mine\n\n{text}")).unwrap();
        let shown = Shown::new(Edition::SR5);
        document(&shown.subject(), &template, &Options::default())
    }

    fn text(document: Document) -> String {
        super::super::text::render(&[document])
    }

    fn wrong(text: &str) -> Vec<String> {
        parse(&format!("name: Mine\n\n{text}")).unwrap_err()
    }

    #[test]
    fn a_template_picks_and_words_what_our_sheets_say() {
        let (made, problems) = made(
            "# {name} the {contacts}\n\
             ## Mine\nBody {attributes.body} { and\nmore\n\n\
             | Skill | Dice> |\n@each skills\n| {skill} | {dice}! |\n@end\n\n\
             @if spells\nMagic!\n@end\n@if attributes.body\nHas a body\n@end\n\
             @section gear: rating, name\n@section contacts",
        );
        assert_eq!(problems, ["Line 3: this character has no \"contacts\""]);
        assert_eq!(made.title, "Testa the ");
        let titles: Vec<_> = made.sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Mine", "Gear", "Contacts"]);
        let text = text(made);
        assert!(text.contains("Body 3 { and\nmore\n"), "{text}");
        assert!(
            text.contains("Skill     Dice\n--------  ----\nBaking      5!\n"),
            "{text}"
        );
        assert!(text.contains("Has a body") && !text.contains("Magic!"));
        assert!(text.contains("Rating  Name\n"), "{text}");
        assert!(text.contains("Baker"));
    }

    #[test]
    fn mistakes_are_told_with_their_lines() {
        assert_eq!(
            parse("editions: SR5 SR9\nbla\n").unwrap_err().len(),
            3,
            "an unknown edition, a line without key, no name"
        );
        assert_eq!(
            wrong("@section wepons"),
            ["Line 3: there is no part called \"wepons\""]
        );
        assert_eq!(wrong("@run rm"), ["Line 3: \"@run\" isn't known"]);
        assert_eq!(wrong("x\n@if gear\ny"), ["Line 4: its @end is missing"]);
        assert_eq!(wrong("@end"), ["Line 3: @end without @if or @each"]);
        let twice = wrong("@each gear\n@each gear\nx\n@end\n@end\n");
        assert_eq!(twice, ["Line 4: @each can't be inside another"]);
        let (_, problems) = made("@section gear: name, colour");
        assert_eq!(
            problems,
            [
                "Line 3: this character has no \"colour\" in gear, which has: details, facts, name, \
             place, quantity, rating"
            ]
        );
        assert!(
            made("@section gear: quantity").1.is_empty(),
            "nothing has one, but it exists"
        );
    }

    #[test]
    fn values_are_not_read_as_templates() {
        let mut shown = Shown::new(Edition::SR5);
        shown.character.base.name = "{attributes.body} @section gear".to_string();
        let template = parse("name: Mine\n\nI am {name}").unwrap();
        let (made, _) = document(&shown.subject(), &template, &Options::default());
        assert!(text(made).contains("I am {attributes.body} @section gear"));
    }

    /// With so many steps instead of the usual ones.
    fn within(steps: usize, shown: &Shown, text: &str) -> (Document, Vec<String>) {
        let template = parse(&format!("name: Mine\n\n{text}")).unwrap();
        written(&shown.subject(), &template, &Options::default(), steps)
    }

    fn stops(steps: usize, shown: &Shown, text: &str) -> Document {
        let (made, problems) = within(steps, shown, text);
        assert_eq!(
            problems.last().map(String::as_str),
            Some(TOO_LONG),
            "{text}"
        );
        made
    }

    #[test]
    fn large_and_deep_templates_are_refused() {
        assert!(!wrong(&"@if gear\n".repeat(3000)).is_empty());
        assert!(!parse(&"x".repeat(MOST_BYTES + 1)).unwrap_err().is_empty());
        assert!(wrong(&"|".repeat(50))[0].contains("columns"));
        let fields = (0..=MOST_COLUMNS)
            .map(|i| format!("f{i}"))
            .collect::<Vec<_>>();
        assert!(wrong(&format!("@section gear: {}", fields.join(",")))[0].contains("fields"));
        let (made, _) = made("@section gear: name, name, name");
        let Block::Table(table) = &made.sections[0].blocks[0] else {
            panic!("no table")
        };
        assert_eq!(table.columns.len(), 1);
    }

    #[test]
    fn everything_uses_up_one_budget() {
        let mut shown = Shown::new(Edition::SR5);
        // Copies are paid for before they are made.
        let made = stops(1500, &shown, &"@section gear\n".repeat(100));
        assert!(
            (1..20).contains(&made.sections.len()),
            "{}",
            made.sections.len()
        );
        // Rows are paid for by their columns, not by what is in them.
        let wide = format!("{}\n{}", "|a".repeat(20), "|\n".repeat(500));
        let made = stops(1500, &shown, &wide);
        let Block::Table(table) = &made.sections[0].blocks[0] else {
            panic!("no table")
        };
        assert!(table.rows.len() < 20, "{}", table.rows.len());

        let skill = shown.character.pools.skills[0].clone();
        shown.character.pools.skills = vec![skill; 200];
        // Work that leaves nothing on the page.
        for quiet in [
            "@if spells\n@end",
            "{nothing}",
            "{",
            "@section spells",
            "# x",
        ] {
            let many = format!("@each skills\n{}@end", format!("{quiet}\n").repeat(30));
            stops(12_000, &shown, &many);
        }
        // Going through a section costs as much as copying it.
        stops(12_000, &shown, &"@each skills\n@end\n".repeat(9));

        shown.character.base.name = "x".repeat(400);
        let made = stops(5000, &shown, &"{name}".repeat(30));
        assert!(text(made).len() < 7000);
    }

    #[test]
    fn a_picture_is_on_a_sheet_once() {
        let (made, _) = made(&"@section portrait\n".repeat(3));
        assert_eq!(made.sections.len(), 1);
    }

    #[test]
    fn long_labels_do_not_widen_every_row() {
        let label = "x".repeat(5000);
        let rows = "| y | z |\n".repeat(50);
        let (made, _) = made(&format!("| {label} | b |\n{rows}"));
        assert!(text(made).len() < 50 * 60 + 500);
    }

    /// Weapons at hand and those that aren't are two tables with other columns.
    #[test]
    fn each_goes_through_the_tables_that_have_its_fields() {
        let shown = Shown::new(Edition::SR5);
        let mut section = Section {
            id: "weapons".to_string(),
            ..Default::default()
        };
        let table = |id: &str, name: &str| {
            let rows = vec![Row {
                cells: vec![name.to_string(), "3".to_string()],
                ..Default::default()
            }];
            let columns = vec![
                shown.subject().wide(id, "Name"),
                shown.subject().wide("dice", "Dice"),
            ];
            Table::block("", columns, rows).unwrap()
        };
        section.blocks = vec![table("weapon", "Bow"), table("name", "Spare")];
        let run = |lines: &str| {
            let template = parse(&format!("name: Mine\n\n@each weapons\n{lines}\n@end")).unwrap();
            let sections = [section.clone()];
            let general = [("name".to_string(), "Testa".to_string())];
            let mut writer = Writer::new(&sections, general.into(), STEPS);
            writer.write(&template.parts, None);
            writer.end();
            let problems: Vec<String> = writer.problems.iter().cloned().collect();
            let made = Document {
                sections: writer.out,
                ..Default::default()
            };
            (text(made).trim().to_string(), problems)
        };
        assert_eq!(run("{weapon} {dice}"), ("Bow 3".to_string(), vec![]));
        assert_eq!(run("{name}").0, "Spare");
        assert_eq!(run("{weapon} of {name}").0, "Bow of Testa");
        assert_eq!(run("{dice}").0, "3\n3");
        let (shown, problems) = run("{weapon} {colour}");
        assert_eq!(shown, "Bow");
        assert!(
            problems[0].contains("\"colour\"") && problems.len() == 1,
            "{problems:?}"
        );
    }

    #[test]
    fn the_example_works_for_each_edition() {
        let template = parse(EXAMPLE).unwrap();
        for edition in [Edition::SR5, Edition::SR6] {
            let shown = Shown::new(edition);
            let (made, problems) = document(&shown.subject(), &template, &Options::default());
            assert!(problems.is_empty(), "{problems:?}");
            assert!(made.sections.len() > 3);
        }
    }

    #[test]
    fn the_description_is_right() {
        let docs = include_str!("../../../../docs/own-sheets.md");
        let example = docs.split("```").nth(1).unwrap();
        let template = parse(example.trim_start()).unwrap();
        assert_eq!(
            (template.name.as_str(), template.editions.len()),
            ("Quick look", 2)
        );
        let shown = Shown::new(Edition::SR5);
        let (made, problems) = document(&shown.subject(), &template, &Options::default());
        assert!(problems.is_empty(), "{problems:?}");
        let titles: Vec<_> = made.sections.iter().map(|s| s.title.as_str()).collect();
        // Testa has no weapons and no spells.
        assert_eq!(titles, ["", "Condition Monitors"]);
        for id in SECTIONS {
            assert!(docs.contains(&format!("`{id}`")), "{id}");
        }
    }

    #[test]
    fn every_part_can_be_asked_for() {
        let sources = [
            include_str!("common.rs"),
            include_str!("classic.rs"),
            include_str!("sr6.rs"),
        ];
        let mut ids = BTreeSet::new();
        for (_, after) in sources.iter().flat_map(|s| {
            s.match_indices("section(")
                .map(|(at, found)| s.split_at(at + found.len()))
        }) {
            if let Some(rest) = after.trim_start().strip_prefix('"') {
                ids.extend(rest.split('"').next());
            }
        }
        let listed: BTreeSet<&str> = SECTIONS.into_iter().collect();
        assert_eq!(ids, listed);
    }
}
