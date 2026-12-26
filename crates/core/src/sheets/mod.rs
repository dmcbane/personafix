//! Character sheets as plain documents: sections made of numbers, tables and texts, which others
//! turn into pages. Nothing here knows how they look.

mod ai;
mod classic;
mod common;
pub mod plain;
pub mod shared;
mod sr6;
pub mod template;
pub mod text;

use serde::{Deserialize, Serialize};

use crate::language::Language;
use crate::ledger::accounts::Accounts;
use crate::model::character::ComputedCharacter;
use crate::model::details::Extras;
use crate::model::said::k;

/// Everything a sheet can tell about a character.
pub struct Subject<'a> {
    pub character: &'a ComputedCharacter,
    pub extras: &'a Extras,
    pub accounts: &'a Accounts,
    pub language: &'a Language,
}

/// `T`: how its texts are given, as text or as a [`Phrase`](crate::phrase::Phrase).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Document<T = String> {
    pub title: T,
    pub subtitle: T,
    pub sections: Vec<Section<T>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Section<T = String> {
    /// Stays the same in every language, for choices and templates.
    pub id: String,
    pub title: T,
    pub blocks: Vec<Block<T>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Block<T = String> {
    Stats {
        stats: Vec<Stat<T>>,
    },
    Table(Table<T>),
    Text {
        title: T,
        text: T,
    },
    Monitor(Monitor<T>),
    /// Which of the character's portraits, by its place.
    Picture {
        portrait: usize,
        caption: T,
    },
    /// One thing with parts of its own, such as a vehicle.
    Group {
        title: T,
        blocks: Vec<Block<T>>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stat<T = String> {
    pub id: String,
    pub label: T,
    pub value: T,
    pub note: T,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Table<T = String> {
    pub title: T,
    pub columns: Vec<Column<T>>,
    pub rows: Vec<Row<T>>,
    /// Ids of the columns that were left out as no row has anything there.
    #[serde(skip)]
    pub empty: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Column<T = String> {
    pub id: String,
    pub label: T,
    /// Short values that stand under each other.
    pub number: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Row<T = String> {
    pub cells: Vec<T>,
    /// Lines below the cells.
    pub details: Vec<T>,
    /// How deep it is inside other rows' things.
    pub depth: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Monitor<T = String> {
    pub label: T,
    pub boxes: u32,
    pub filled: u32,
    /// Boxes to a line: each full line costs a die.
    pub line: u32,
    pub note: T,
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

/// Words the game data describes things with.
const TERMS: [&str; 49] = [
    k("Active"),
    k("Always"),
    k("Area"),
    k("Auto"),
    k("Complex"),
    k("Complex action"),
    k("Damaging"),
    k("Device"),
    k("Direct"),
    k("Directional"),
    k("Elemental"),
    k("Environmental"),
    k("Essence"),
    k("Extended Area"),
    k("File"),
    k("Free"),
    k("Free action"),
    k("Host"),
    k("Indirect"),
    k("Instant"),
    k("LOS"),
    k("LOS (A)"),
    k("Line of sight"),
    k("Line of sight (A)"),
    k("Mana"),
    k("Mental"),
    k("Multi-Sense"),
    k("Negative"),
    k("Obvious"),
    k("Passive"),
    k("Permanent"),
    k("Persona"),
    k("Physical"),
    k("Psychic"),
    k("Realistic"),
    k("Self"),
    k("Simple"),
    k("Simple action"),
    k("Single-Sense"),
    k("Special"),
    k("Sprite"),
    k("Sustained"),
    k("Touch"),
    k("Contractual"),
    k("Anchored"),
    k("Cyberware"),
    k("IC"),
    k("Icon"),
    k("Interrupt"),
];

/// The parts of short codes such as "10P" or "15(c)", for the list of texts.
#[allow(dead_code)]
const CODES: [&str; 76] = [
    k("P @damage"),
    k("S @damage"),
    k("As @damage"),
    k("Chemical @damage"),
    k("Drug @damage"),
    k("Fire @damage"),
    k("Grenade @damage"),
    k("Mortar @damage"),
    k("Missile @damage"),
    k("Rocket @damage"),
    k("Toxin @damage"),
    k("as @damage"),
    k("chemical @damage"),
    k("drone @damage"),
    k("fire @damage"),
    k("grenade @damage"),
    k("half @damage"),
    k("meters @damage"),
    k("mines @damage"),
    k("missile @damage"),
    k("or @damage"),
    k("round @damage"),
    k("special @damage"),
    k("then @damage"),
    k("SS @mode"),
    k("SA @mode"),
    k("BF @mode"),
    k("FA @mode"),
    k("External @ammo"),
    k("Source @ammo"),
    k("battery @ammo"),
    k("belt @ammo"),
    k("box @ammo"),
    k("c @ammo"),
    k("cy @ammo"),
    k("d @ammo"),
    k("b @ammo"),
    k("ml @ammo"),
    k("energy @ammo"),
    k("Energy @ammo"),
    k("external @ammo"),
    k("or @ammo"),
    k("source @ammo"),
    k("tank @ammo"),
    k("LOS @range"),
    k("T @range"),
    k("S @range"),
    k("A @range"),
    k("MAG @range"),
    k("None @range"),
    k("Node @range"),
    k("Varies @range"),
    k("or @range"),
    k("I @duration"),
    k("S @duration"),
    k("P @duration"),
    k("E @duration"),
    k("Indefinate @duration"),
    k("None @duration"),
    k("F @formula"),
    k("L @formula"),
    k("DV @formula"),
    k("Damage @formula"),
    k("Value @formula"),
    k("Disease @formula"),
    k("Overflow @formula"),
    k("Power @formula"),
    k("Radiation @formula"),
    k("Toxin @formula"),
    k("damage @formula"),
    k("Per Spell @range"),
    k("As ritual @range"),
    k("Per Spell @duration"),
    k("As ritual @duration"),
    k("Predetermined by Sprite @duration"),
    k("F x 10 Combat Turns @duration"),
];

impl Subject<'_> {
    /// Some of [`TERMS`], such as "Direct, Area".
    fn terms(&self, all: &str) -> String {
        let one = |term: &str| match term {
            "LOS(A)" => self.t("LOS (A)"),
            term if TERMS.contains(&term) => self.t(term),
            term => self.codes("range", term),
        };
        if self.language.is_english() {
            return all.to_string();
        }
        all.split(", ").map(one).collect::<Vec<_>>().join(", ")
    }

    /// One of our own words in the player's language. All texts go through here or one of those
    /// below; ids are made of the English ones.
    fn t(&self, english: &str) -> String {
        self.language.t(english)
    }

    /// For words with two meanings.
    fn t_in(&self, context: &str, english: &str) -> String {
        self.language.t_in(context, english)
    }

    /// A part or number of a vehicle, which shares some words with people.
    fn of_vehicle(&self, english: &str) -> String {
        match english {
            "Body" => self.t_in("vehicle", "Body"),
            english => self.t(english),
        }
    }

    /// One of our own words, or else the name of something, where it can be either.
    fn either(&self, kinds: &[&str], english: &str) -> String {
        match self.language.has(english) {
            true => self.t(english),
            false => self.name(kinds, english),
        }
    }

    /// The name of something in the game data, by what kinds it can be of. "": not known.
    fn name(&self, kinds: &[&str], english: &str) -> String {
        match english {
            "" => String::new(),
            _ => self.language.name(kinds, english),
        }
    }

    /// Short codes such as "10P". What they are for tells the letters apart: see [`CODES`].
    fn codes(&self, context: &str, text: &str) -> String {
        self.language.codes(context, text)
    }

    /// The same for each of them, as one line.
    fn names<'a>(&self, kind: &str, all: impl IntoIterator<Item = &'a String>) -> String {
        let all = all.into_iter().map(|n| self.name(&[kind], n));
        all.collect::<Vec<_>>().join(", ")
    }

    fn skill(&self, english: &str) -> String {
        self.name(&["skills/skills", "skills/knowledgeskills"], english)
    }

    /// With what was picked for it.
    fn chosen(&self, kind: &str, name: &str, choice: &str) -> String {
        match choice {
            "" => self.name(&[kind], name),
            choice => format!("{} ({})", self.name(&[kind], name), self.picked(choice)),
        }
    }

    /// It can be of any kind, or the player's own words.
    fn picked(&self, choice: &str) -> String {
        match choice {
            "Left" => self.t_in("side", "Left"),
            "Right" => self.t_in("side", "Right"),
            choice => self.name(&[""], choice),
        }
    }

    /// A column of text, by its id and English name.
    fn wide(&self, id: &str, label: &str) -> Column {
        Column {
            id: id.to_string(),
            label: self.t(label),
            number: false,
        }
    }

    fn number(&self, id: &str, label: &str) -> Column {
        Column {
            number: true,
            ..self.wide(id, label)
        }
    }

    fn stat(&self, id: &str, label: &str, value: impl ToString) -> Stat {
        Stat {
            id: id.to_string(),
            label: self.t(label),
            value: value.to_string(),
            note: String::new(),
        }
    }

    fn section(&self, id: &str, title: &str, blocks: impl IntoIterator<Item = Block>) -> Section {
        Section {
            id: id.to_string(),
            title: self.t(title),
            blocks: blocks.into_iter().collect(),
        }
    }

    /// "Reach 2"; "" without a value.
    fn named(&self, label: &str, value: impl ToString) -> String {
        match value.to_string().as_str() {
            "" => String::new(),
            value => format!("{} {value}", self.t(label)),
        }
    }

    /// "12,500"
    fn grouped(&self, n: i64) -> String {
        self.language.grouped(n)
    }

    /// "0.50" for 50.
    fn hundredths(&self, n: i32) -> String {
        self.language.number(f64::from(n) / 100.0, 2)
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
            out.push(sr6::power_tests(s, sr6));
            out.extend(sr6::magic(s, sr6));
            out.extend(sr6::matrix(s, sr6));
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
fn about(s: &Subject) -> String {
    let base = &s.character.base;
    let magic = base.magic_tradition.map(|t| common::tradition_name(s, t));
    joined([
        base.edition.to_string(),
        common::metatype(s),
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
        subtitle: about(s),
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
