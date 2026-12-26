//! Character sheets as plain documents: sections made of numbers, tables and texts, which others
//! turn into pages. Nothing here knows how they look.

mod ai;
mod classic;
mod common;
pub mod plain;
mod sr6;
pub mod template;
pub mod text;
pub mod words;

use serde::{Deserialize, Serialize};

use crate::ledger::accounts::Accounts;
use crate::model::character::{CharacterBase, ComputedCharacter};
use crate::model::details::Extras;
use words::t;

/// Everything a sheet can tell about a character.
pub struct Subject<'a> {
    pub character: &'a ComputedCharacter,
    pub extras: &'a Extras,
    pub accounts: &'a Accounts,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Document {
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Section {
    /// Stays the same in every language, for choices and templates.
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Block {
    Stats {
        stats: Vec<Stat>,
    },
    Table(Table),
    Text {
        title: String,
        text: String,
    },
    Monitor(Monitor),
    /// Which of the character's portraits, by its place.
    Picture {
        portrait: usize,
        caption: String,
    },
    /// One thing with parts of its own, such as a vehicle.
    Group {
        title: String,
        blocks: Vec<Block>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Stat {
    pub id: String,
    pub label: String,
    pub value: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Table {
    pub title: String,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    /// Ids of the columns that were left out as no row has anything there.
    #[serde(skip)]
    pub empty: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Column {
    pub id: String,
    pub label: String,
    /// Short values that stand under each other.
    pub number: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Row {
    pub cells: Vec<String>,
    /// Lines below the cells.
    pub details: Vec<String>,
    /// How deep it is inside other rows' things.
    pub depth: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Monitor {
    pub label: String,
    pub boxes: u32,
    pub filled: u32,
    /// Boxes to a line: each full line costs a die.
    pub line: u32,
    pub note: String,
}

/// More boxes than this come from a broken file.
const MOST_BOXES: u32 = 100;

impl Monitor {
    fn new(label: String, boxes: i64, filled: u32) -> Self {
        let boxes = boxes.clamp(0, MOST_BOXES.into()) as u32;
        Monitor {
            label,
            boxes,
            filled: filled.min(boxes),
            line: 3,
            note: String::new(),
        }
    }
}

impl Table {
    /// A table without the columns in which no row has anything.
    fn block(title: &str, columns: Vec<Column>, rows: Vec<Row>) -> Option<Block> {
        if rows.is_empty() {
            return None;
        }
        let used = |i: usize| i == 0 || rows.iter().any(|r| !r.cells[i].is_empty());
        let used: Vec<bool> = (0..columns.len()).map(used).collect();
        let keep = |all: Vec<String>| -> Vec<String> {
            let all = all.into_iter().zip(&used);
            all.filter(|(_, used)| **used).map(|(c, _)| c).collect()
        };
        let rows = rows.into_iter().map(|r| Row {
            cells: keep(r.cells),
            details: r.details.into_iter().filter(|d| !d.is_empty()).collect(),
            depth: r.depth,
        });
        let columns = columns.into_iter().zip(&used);
        let (columns, empty): (Vec<_>, Vec<_>) = columns.partition(|(_, used)| **used);
        Some(Block::Table(Table {
            title: title.to_string(),
            rows: rows.collect(),
            columns: columns.into_iter().map(|(c, _)| c).collect(),
            empty: empty.into_iter().map(|(c, _)| c.id).collect(),
        }))
    }
}

/// A column of text, by its id and English name.
fn wide(id: &str, label: &str) -> Column {
    Column {
        id: id.to_string(),
        label: t(label),
        number: false,
    }
}

fn number(id: &str, label: &str) -> Column {
    Column {
        number: true,
        ..wide(id, label)
    }
}

fn stat(id: &str, label: &str, value: impl ToString) -> Stat {
    Stat {
        id: id.to_string(),
        label: t(label),
        value: value.to_string(),
        note: String::new(),
    }
}

fn text(title: &str, text: &str) -> Option<Block> {
    let text = text.trim();
    (!text.is_empty()).then(|| Block::Text {
        title: title.to_string(),
        text: text.to_string(),
    })
}

/// The parts that say something, as one line.
fn joined(parts: impl IntoIterator<Item = String>) -> String {
    let parts = parts.into_iter().filter(|p| !p.is_empty());
    parts.collect::<Vec<_>>().join(" · ")
}

/// "Reach 2"; "" without a value.
fn named(label: &str, value: impl ToString) -> String {
    match value.to_string().as_str() {
        "" => String::new(),
        value => format!("{} {value}", t(label)),
    }
}

/// Dice for a test; "–" if it can't be made.
fn dice(pool: Option<i32>) -> String {
    pool.map_or("–".to_string(), |p| p.to_string())
}

fn signed(n: i32) -> String {
    if n > 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

/// Where the rules have it.
fn place(source: &str, page: &str) -> String {
    format!("{source} {page}").trim().to_string()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Full,
    Short,
    GameMaster,
    Dossier,
    Vehicles,
    Matrix,
    Monitors,
    Magic,
    Contacts,
    Calendar,
    Accounts,
    Notes,
}

impl Kind {
    /// The sections it has. None: all.
    fn sections(self) -> Option<&'static [&'static str]> {
        Some(match self {
            Kind::Full => return None,
            Kind::Short => &[
                "identity",
                "attributes",
                "values",
                "monitors",
                "movement",
                "skills",
                "knowledge",
                "qualities",
                "critter",
                "ai",
                "power_tests",
                "martial",
                "weapons",
                "armor",
                "augmentations",
                "tradition",
                "spells",
                "powers",
                "forms",
                "matrix",
                "vehicles",
                "contacts",
            ],
            Kind::GameMaster => &[
                "attributes",
                "values",
                "monitors",
                "skills",
                "qualities",
                "critter",
                "ai",
                "power_tests",
                "weapons",
                "armor",
                "augmentations",
                "spells",
                "powers",
                "forms",
            ],
            Kind::Dossier => &["portrait", "dossier"],
            Kind::Vehicles => &["vehicles"],
            Kind::Matrix => &["matrix", "ai", "forms", "sprites"],
            Kind::Monitors => &["monitors"],
            Kind::Magic => &[
                "tradition",
                "spells",
                "powers",
                "spirits",
                "foci",
                "forms",
                "sprites",
                "initiation",
            ],
            Kind::Contacts => &["contacts"],
            Kind::Calendar => &["calendar"],
            Kind::Accounts => &["accounts"],
            Kind::Notes => &["background", "notes"],
        })
    }

    /// Whether what is said below the lines of its tables is left out.
    fn brief(self) -> bool {
        matches!(self, Kind::Short | Kind::GameMaster)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillOrder {
    #[default]
    Name,
    Rating,
    Category,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub kind: Kind,
    /// Sections the player doesn't want, by id.
    pub without: Vec<String>,
    pub skills: SkillOrder,
    /// Skills without a rating as well.
    pub untrained: bool,
}

/// Every section that the character has something for, in order.
fn sections(s: &Subject, options: &Options) -> Vec<Section> {
    let sr6 = s.character.sr6.as_ref();
    let mut out = vec![
        common::portrait(s),
        common::identity(s),
        common::attributes(s),
        common::values(s),
        common::monitors(s),
        common::movement(s),
        common::skills(s, options),
        common::skill_groups(s),
        common::knowledge(s),
        common::qualities(s),
        common::critter_powers(s),
        ai::section_of(s),
        common::martial_arts(s),
    ];
    match sr6 {
        Some(sr6) => {
            out.extend([sr6::weapons(s, sr6), common::armor(s)]);
            out.extend([common::augmentations(s), common::gear(s)]);
            out.push(sr6::power_tests(sr6));
            out.extend(sr6::magic(s, sr6));
            out.extend(sr6::matrix(sr6));
            out.push(sr6::vehicles(s, sr6));
        }
        None => {
            out.extend([classic::weapons(s), common::armor(s)]);
            out.extend([common::augmentations(s), common::gear(s)]);
            out.extend(classic::magic(s));
            out.extend(classic::matrix(s));
            out.push(classic::vehicles(s));
        }
    }
    out.extend([
        common::drugs(s),
        common::lifestyles(s),
        common::contacts(s),
        common::reputation(s),
        common::background(s),
        common::notes(s),
        common::calendar(s),
        common::accounts(s),
        common::house_rules(s),
        common::other_things(s),
        common::reminders(s),
        common::dossier(s),
    ]);
    out.retain(|section| !section.blocks.is_empty());
    out
}

/// The sections a kind of sheet has for the character, for the player to choose from.
pub fn choices(s: &Subject, kind: Kind) -> Vec<(String, String)> {
    let options = Options {
        kind,
        ..Default::default()
    };
    let sections = document(s, &options).sections.into_iter();
    sections.map(|s| (s.id, s.title)).collect()
}

/// "SR5 · Elf · Adept"
fn about(base: &CharacterBase) -> String {
    let magic = base.magic_tradition.map(common::tradition_name);
    joined([
        base.edition.to_string(),
        common::metatype(base),
        magic.unwrap_or_default(),
    ])
}

pub fn document(s: &Subject, options: &Options) -> Document {
    let base = &s.character.base;
    let mut all = sections(s, options);
    match options.kind.sections() {
        // The dossier says the same again without numbers.
        None => all.retain(|section| section.id != "dossier"),
        Some(wanted) => all.retain(|section| wanted.contains(&section.id.as_str())),
    }
    all.retain(|section| !options.without.contains(&section.id));
    if options.kind.brief() {
        for section in all.iter_mut().filter(|s| s.id != "skills") {
            section.blocks.iter_mut().for_each(shorten);
        }
    }
    Document {
        title: base.name.clone(),
        subtitle: about(base),
        sections: all,
    }
}

fn shorten(block: &mut Block) {
    match block {
        Block::Table(table) => {
            table.rows.retain(|r| r.depth == 0);
            table.rows.iter_mut().for_each(|r| r.details.clear());
        }
        Block::Group { blocks, .. } => blocks.iter_mut().for_each(shorten),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
