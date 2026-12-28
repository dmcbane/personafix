//! A character as others may see it: the full sheet as it is now, in no language yet, so that it
//! can be read without its player's game data, custom data and house rules. It is made from lists
//! of what may be told. Nothing else gets in.

use serde::{Deserialize, Serialize};

use super::{Block, Column, Document, Monitor, Options, Row, Section, Stat, Subject, Table};
use crate::language::{Language, Words};
use crate::ledger::accounts::Accounts;
use crate::model::character::{CharacterBase, ComputedCharacter};
use crate::model::contacts::Contact;
use crate::model::details::{Details, Extras};
use crate::model::items::OwnedItem;
use crate::phrase::{Part, Phrase, Room};

/// What the player lets others see besides the numbers and names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Share {
    /// The character's and those about things, qualities and people, with what a contact is like,
    /// and the calendar.
    pub notes: bool,
    /// Concept, description and background, looks, alias, group and the player's name.
    pub description: bool,
    pub portrait: bool,
}

/// Sections that others see. The accounts, the house rules and the dossier are never among them.
const SECTIONS: [&str; 34] = [
    "identity",
    "attributes",
    "values",
    "monitors",
    "movement",
    "skills",
    "groups",
    "knowledge",
    "qualities",
    "critter",
    "ai",
    "martial",
    "weapons",
    "armor",
    "augmentations",
    "gear",
    "power_tests",
    "tradition",
    "spells",
    "powers",
    "spirits",
    "foci",
    "forms",
    "sprites",
    "initiation",
    "persona",
    "matrix",
    "vehicles",
    "drugs",
    "lifestyles",
    "contacts",
    "reputation",
    "other",
    "reminders",
];

fn may_be_seen(id: &str, share: Share) -> bool {
    match id {
        "notes" | "calendar" => share.notes,
        "background" => share.description,
        "portrait" => share.portrait,
        id => SECTIONS.contains(&id),
    }
}

/// Every field is named, so that a new one can't get in unnoticed.
fn details(of: &Details, share: Share) -> Details {
    let described = |text: &String| match share.description {
        true => text.clone(),
        false => String::new(),
    };
    let noted = |text: &String| match share.notes {
        true => text.clone(),
        false => String::new(),
    };
    Details {
        alias: described(&of.alias),
        player: described(&of.player),
        sex: described(&of.sex),
        age: described(&of.age),
        height: described(&of.height),
        weight: described(&of.weight),
        eyes: described(&of.eyes),
        hair: described(&of.hair),
        skin: described(&of.skin),
        concept: described(&of.concept),
        description: described(&of.description),
        background: described(&of.background),
        game_notes: noted(&of.game_notes),
        group_name: described(&of.group_name),
        group_notes: described(&of.group_notes),
        thing_notes: match share.notes {
            true => of.thing_notes.clone(),
            false => Default::default(),
        },
    }
}

fn contact(of: &Contact, share: Share) -> Contact {
    let numbers = Contact {
        id: of.id.clone(),
        name: of.name.clone(),
        archetype: of.archetype.clone(),
        connection: of.connection,
        loyalty: of.loyalty,
        group_rating: of.group_rating,
        enemy: of.enemy,
        free: of.free,
        family: of.family,
        blackmail: of.blackmail,
        group: of.group,
        pet: of.pet,
        reach: of.reach,
        favors: of.favors,
        ..Default::default()
    };
    match share.notes {
        false => numbers,
        true => Contact {
            notes: of.notes.clone(),
            metatype: of.metatype.clone(),
            gender: of.gender.clone(),
            age: of.age.clone(),
            relation: of.relation.clone(),
            payment: of.payment.clone(),
            hobby: of.hobby.clone(),
            personal_life: of.personal_life.clone(),
            location: of.location.clone(),
            group_name: of.group_name.clone(),
            ..numbers
        },
    }
}

/// Takes out what the player wrote about things, apart from their names.
fn plain_items(items: &mut [OwnedItem]) {
    for item in items {
        // Only whether it is along counts.
        item.stored.clear();
        item.by_hand.notes.clear();
        plain_items(&mut item.children);
    }
}

fn character(of: &ComputedCharacter, share: Share) -> ComputedCharacter {
    let mut c = of.clone();
    let base: &mut CharacterBase = &mut c.base;
    base.contacts = base.contacts.iter().map(|c| contact(c, share)).collect();
    if !share.notes {
        base.notes.clear();
        plain_items(&mut base.items);
        c.people.calendar.clear();
    }
    c.as_animal = c
        .as_animal
        .map(|animal| Box::new(character(&animal, share)));
    c
}

/// `words`: the texts of our own that are known, in any language.
pub fn document(of: &Subject, share: Share, words: Words) -> Document<Phrase> {
    let language = Language::recorder(words);
    let character = character(of.character, share);
    let main = of.extras.portraits.iter().find(|p| p.contact_id.is_empty());
    let kept = of.extras.chummer.as_ref();
    let extras = Extras {
        details: details(&of.extras.details, share),
        portraits: main
            .filter(|_| share.portrait)
            .cloned()
            .into_iter()
            .collect(),
        // The notes about things from Chummer are all that sheets read there.
        chummer: kept
            .filter(|_| share.notes)
            .map(|c| serde_json::json!({ "notes": c["notes"] })),
    };
    let subject = Subject {
        character: &character,
        extras: &extras,
        accounts: &Accounts::default(),
        language: &language,
    };
    let mut made = super::document(&subject, &Options::default());
    made.sections.retain(|s| may_be_seen(&s.id, share));
    made.map(&mut |text: &String| language.phrase(text))
}

/// The document in a player's language. None: it is longer than any character's, or a sentence
/// lacks one of its parts.
pub fn read(of: &Document<Phrase>, language: &Language) -> Option<Document> {
    let room = Room::new(MOST_WORK);
    // Once there is no more room, the rest is left out at once.
    let (mut all, mut letters, mut lines) = (true, 0, 0);
    let mut read = of.map(&mut |phrase: &Phrase| {
        let text = language.read(phrase, &room);
        all &= text.is_some();
        let text = text.unwrap_or_default();
        letters += text.len();
        lines += text.matches('\n').count();
        text
    });
    if !all || letters > MOST_LETTERS || lines > MOST_LINES {
        return None;
    }
    // The one table in the order of its names, which are others now.
    for section in read.sections.iter_mut().filter(|s| s.id == "skills") {
        for block in &mut section.blocks {
            if let Block::Table(table) = block {
                table
                    .rows
                    .sort_by(|a, b| language.order(first(a), first(b)));
            }
        }
    }
    Some(read)
}

fn first(row: &Row) -> &str {
    row.cells.first().map_or("", String::as_str)
}

// -- What comes from others --

const MOST_SECTIONS: usize = 100;
/// The largest characters that come with Chummer have a tenth of these. Laying out more would take
/// minutes.
const MOST_LINES: usize = 5_000;
const MOST_LETTERS: usize = 400_000;
/// Letters read and written, see [`Room`].
const MOST_WORK: usize = 5_000_000;
const MOST_COLUMNS: usize = 20;
/// Of a column or a number.
const LONGEST_ID: usize = 60;
const DEEPEST_ROW: usize = 20;
const DEEPEST_GROUP: usize = 3;

#[derive(Default)]
struct Count {
    /// More or less.
    lines: usize,
    pictures: usize,
}

impl Count {
    fn text(&mut self, phrase: &Phrase) -> bool {
        self.lines += phrase.len() / 10;
        phrase.iter().all(Part::is_fine)
    }

    fn block(&mut self, block: &Block<Phrase>, depth: usize) -> bool {
        self.lines += 1;
        match block {
            Block::Stats { stats } => {
                self.lines += stats.len();
                let mut all = stats.iter();
                all.all(|s| {
                    s.id.len() <= LONGEST_ID
                        && self.text(&s.label)
                        && self.text(&s.value)
                        && self.text(&s.note)
                })
            }
            Block::Table(t) => {
                self.lines += t.rows.len();
                let width = t.columns.len();
                (1..=MOST_COLUMNS).contains(&width)
                    && self.text(&t.title)
                    && t.columns
                        .iter()
                        .all(|c| c.id.len() <= LONGEST_ID && self.text(&c.label))
                    && t.rows.iter().all(|r| {
                        self.lines += r.details.len();
                        r.cells.len() == width
                            && r.depth <= DEEPEST_ROW
                            && r.cells.iter().chain(&r.details).all(|t| self.text(t))
                    })
            }
            Block::Text { title, text } => self.text(title) && self.text(text),
            Block::Monitor(m) => {
                self.lines += m.boxes as usize / 10;
                m.boxes <= super::MOST_BOXES
                    && m.filled <= m.boxes
                    && self.text(&m.label)
                    && self.text(&m.note)
            }
            Block::Picture { portrait, caption } => {
                self.pictures += 1;
                self.pictures == 1 && *portrait == 0 && self.text(caption)
            }
            Block::Group { title, blocks } => {
                depth < DEEPEST_GROUP
                    && self.text(title)
                    && blocks.iter().all(|b| self.block(b, depth + 1))
            }
        }
    }
}

/// Whether the sheet has such a section. That of the portrait is only a picture, which goes beside
/// the next one.
fn has_place(of: &Section<Phrase>) -> bool {
    let everything = Share {
        notes: true,
        description: true,
        portrait: true,
    };
    let pictures = matches!(of.blocks[..], [Block::Picture { .. }]);
    may_be_seen(&of.id, everything) && (of.id != "portrait" || pictures)
}

/// Whether it isn't larger than any character, and has a cell for every column. How long its texts
/// are shows when they are read.
pub fn is_fine(of: &Document<Phrase>) -> bool {
    let mut count = Count::default();
    of.sections.len() <= MOST_SECTIONS
        && count.text(&of.title)
        && count.text(&of.subtitle)
        && of.sections.iter().all(|s| {
            has_place(s) && count.text(&s.title) && s.blocks.iter().all(|b| count.block(b, 0))
        })
        && count.lines <= MOST_LINES
}

// -- The same document with other texts --

impl<T> Document<T> {
    pub fn map<U>(&self, to: &mut impl FnMut(&T) -> U) -> Document<U> {
        Document {
            title: to(&self.title),
            subtitle: to(&self.subtitle),
            sections: self.sections.iter().map(|s| s.map(to)).collect(),
        }
    }
}

impl<T> Section<T> {
    fn map<U>(&self, to: &mut impl FnMut(&T) -> U) -> Section<U> {
        Section {
            id: self.id.clone(),
            title: to(&self.title),
            blocks: self.blocks.iter().map(|b| b.map(to)).collect(),
        }
    }
}

impl<T> Block<T> {
    fn map<U>(&self, to: &mut impl FnMut(&T) -> U) -> Block<U> {
        match self {
            Block::Stats { stats } => Block::Stats {
                stats: stats.iter().map(|s| s.map(to)).collect(),
            },
            Block::Table(table) => Block::Table(table.map(to)),
            Block::Text { title, text } => Block::Text {
                title: to(title),
                text: to(text),
            },
            Block::Monitor(m) => Block::Monitor(Monitor {
                label: to(&m.label),
                boxes: m.boxes,
                filled: m.filled,
                line: m.line,
                note: to(&m.note),
            }),
            Block::Picture { portrait, caption } => Block::Picture {
                portrait: *portrait,
                caption: to(caption),
            },
            Block::Group { title, blocks } => Block::Group {
                title: to(title),
                blocks: blocks.iter().map(|b| b.map(to)).collect(),
            },
        }
    }
}

impl<T> Stat<T> {
    fn map<U>(&self, to: &mut impl FnMut(&T) -> U) -> Stat<U> {
        Stat {
            id: self.id.clone(),
            label: to(&self.label),
            value: to(&self.value),
            note: to(&self.note),
        }
    }
}

impl<T> Table<T> {
    fn map<U>(&self, to: &mut impl FnMut(&T) -> U) -> Table<U> {
        Table {
            title: to(&self.title),
            columns: self
                .columns
                .iter()
                .map(|c| Column {
                    id: c.id.clone(),
                    label: to(&c.label),
                    number: c.number,
                })
                .collect(),
            rows: self
                .rows
                .iter()
                .map(|r| Row {
                    cells: r.cells.iter().map(&mut *to).collect(),
                    details: r.details.iter().map(&mut *to).collect(),
                    depth: r.depth,
                })
                .collect(),
            empty: self.empty.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Shown;
    use super::*;
    use crate::language::tests::german;
    use crate::model::edition::Edition;

    const ALL: Share = Share {
        notes: true,
        description: true,
        portrait: true,
    };

    fn ids(document: &Document<Phrase>) -> Vec<&str> {
        document.sections.iter().map(|s| s.id.as_str()).collect()
    }

    #[test]
    fn it_reads_like_the_sheet_in_the_readers_language() {
        for edition in [Edition::SR5, Edition::SR6] {
            let mut shown = Shown::new(edition);
            let made = document(&shown.subject(), ALL, Words::new());
            assert!(is_fine(&made));
            for language in [Language::default(), german()] {
                shown.language = language;
                let mut sheet = super::super::document(&shown.subject(), &Options::default());
                sheet.sections.retain(|s| may_be_seen(&s.id, ALL));
                for section in &mut sheet.sections {
                    for block in &mut section.blocks {
                        if let Block::Table(table) = block {
                            table.empty.clear();
                        }
                    }
                }
                let sent = serde_json::to_string(&made).unwrap();
                let sent: Document<Phrase> = serde_json::from_str(&sent).unwrap();
                assert_eq!(read(&sent, &shown.language), Some(sheet));
            }
        }
    }

    #[test]
    fn notes_description_and_portrait_are_only_there_if_chosen() {
        let shown = Shown::new(Edition::SR5);
        let made = |share| {
            let made = document(&shown.subject(), share, Words::new());
            let has = |id| ids(&made).contains(&id);
            let has = [has("notes"), has("background"), has("portrait")];
            (has, serde_json::to_string(&made).unwrap())
        };
        let (none, text) = made(Share::default());
        assert_eq!(none, [false; 3]);
        assert!(text.contains("Baker") && text.contains("Small box"));
        for private in ["Owes the baker", "Opens early", "Raised by bakers"] {
            assert!(!text.contains(private), "{private}");
        }
        let notes = Share {
            notes: true,
            ..Default::default()
        };
        let (has, text) = made(notes);
        assert_eq!(has, [true, false, false]);
        assert!(text.contains("Owes the baker") && text.contains("Opens early"));
        assert!(!text.contains("Raised by bakers"));
        let description = Share {
            description: true,
            ..Default::default()
        };
        let (has, text) = made(description);
        assert_eq!(has, [false, true, false]);
        assert!(text.contains("Raised by bakers") && !text.contains("Owes the baker"));
    }

    #[test]
    fn there_is_an_end_to_all_texts_together() {
        let with = |n| Document {
            title: vec![Part::Text("a".repeat(MOST_LETTERS / 10)); n],
            ..Default::default()
        };
        assert!(read(&with(10), &german()).is_some());
        assert!(read(&with(11), &german()).is_none());
        let lines = |n| Document {
            title: vec![Part::Text("\n".repeat(n))],
            ..Default::default()
        };
        assert!(read(&lines(MOST_LINES), &german()).is_some());
        assert!(read(&lines(MOST_LINES + 1), &german()).is_none());
    }

    #[test]
    fn what_nobody_could_have_sent_is_refused_and_not_left_out() {
        // A place without a part.
        let lacks =
            r#"{"title": [{"sentence": {"template": "{a}"}}], "subtitle": [], "sections": []}"#;
        let lacks: Document<Phrase> = serde_json::from_str(lacks).unwrap();
        assert!(read(&lacks, &german()).is_none());
        // Too deep to be read at all.
        let (open, close) = (r#"{"reminder":"#, "}");
        let part = |depth| {
            format!(
                "[{}{{\"text\":\"\"}}{}]",
                open.repeat(depth),
                close.repeat(depth)
            )
        };
        assert!(serde_json::from_str::<Phrase>(&part(5)).is_ok());
        assert!(serde_json::from_str::<Phrase>(&part(100_000)).is_err());
    }

    #[test]
    fn there_is_one_picture_at_most() {
        let picture = || Block::Picture {
            portrait: 0,
            caption: vec![],
        };
        let group = |blocks| Block::Group {
            title: vec![],
            blocks,
        };
        let with = |blocks: Vec<Block<Phrase>>| Document {
            sections: vec![Section {
                id: "other".to_string(),
                blocks,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(is_fine(&with(vec![group(vec![picture()])])));
        assert!(!is_fine(&with(vec![picture(), picture()])));
        assert!(!is_fine(&with(vec![picture(), group(vec![picture()])])));
        let mut two = with(vec![group(vec![picture()])]);
        two.sections.push(two.sections[0].clone());
        assert!(!is_fine(&two));
    }

    #[test]
    fn what_would_break_the_page_is_refused() {
        let text = |t: &str| vec![Part::Text(t.to_string())];
        let with = |block: Block<Phrase>| Document {
            sections: vec![Section {
                id: "other".to_string(),
                blocks: vec![block],
                ..Default::default()
            }],
            ..Default::default()
        };
        let table = |cells: usize, rows: usize, depth| {
            Block::Table(Table {
                columns: vec![Column::default(); 2],
                rows: vec![
                    Row {
                        cells: vec![text("a"); cells],
                        details: vec![],
                        depth,
                    };
                    rows
                ],
                ..Default::default()
            })
        };
        let monitor = |boxes| {
            Block::Monitor(Monitor {
                boxes,
                ..Default::default()
            })
        };
        let long = |n| Block::Text {
            title: vec![],
            text: text(&"a".repeat(n)),
        };
        let deep = |n| {
            (0..n).fold(monitor(1), |inside, _| Block::Group {
                title: vec![],
                blocks: vec![inside],
            })
        };
        for fine in [table(2, 100, 3), monitor(100), long(1000), deep(3)] {
            assert!(is_fine(&with(fine)));
        }
        for bad in [
            table(3, 1, 0),
            table(1, 1, 0),
            table(2, 1, 21),
            table(2, MOST_LINES, 0),
            monitor(u32::MAX),
            deep(5),
            Block::Table(Table::default()),
            Block::Picture {
                portrait: 1,
                caption: vec![],
            },
        ] {
            assert!(!is_fine(&with(bad)));
        }
    }

    #[test]
    fn a_section_is_one_that_sheets_have() {
        let picture = Block::Picture {
            portrait: 0,
            caption: vec![],
        };
        let with = |id: &str, blocks: &[Block<Phrase>]| Document {
            sections: vec![Section {
                id: id.to_string(),
                title: vec![],
                blocks: blocks.to_vec(),
            }],
            ..Default::default()
        };
        assert!(is_fine(&with("notes", &[])) && is_fine(&with("skills", &[])));
        assert!(is_fine(&with("portrait", std::slice::from_ref(&picture))));
        for bad in ["", "accounts", "skillsets", "portrait"] {
            assert!(!is_fine(&with(bad, &[])), "{bad}");
        }
        let stat = |id: &str| Block::Stats {
            stats: vec![Stat {
                id: id.to_string(),
                ..Default::default()
            }],
        };
        assert!(is_fine(&with("other", &[stat("body")])));
        assert!(!is_fine(&with(
            "other",
            &[stat(&"a".repeat(LONGEST_ID + 1))]
        )));
    }
}
