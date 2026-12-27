//! Real characters are looked at in the desktop crate's tests.

use serde_json::json;

use super::*;
use crate::engine::sr6_gear::arms::Sr6Weapon;
use crate::engine::{
    self,
    sheet::tests::base,
    sr6::Sr6Sheet,
    sr6_arts::tests::Sr6PowerTest,
    sr6_traits::play::{Sr6Reminder, Sr6State},
};
use crate::model::build::BuildSettings;
use crate::model::details::{Media, Portrait};
use crate::model::edition::Edition;
use crate::model::house_rules::{CustomRef, HouseRules};
use crate::model::items::OwnedItem;
use crate::model::rule_table::Rule;
use crate::rules::{sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};
use crate::say;

pub(super) struct Shown {
    pub character: ComputedCharacter,
    extras: Extras,
    accounts: Accounts,
    pub language: Language,
}

impl Shown {
    pub fn new(edition: Edition) -> Self {
        let mut c = base(edition);
        c.name = "Testa".to_string();
        c.notes = "Owes the baker".to_string();
        let thing = |name: &str, rating, children| OwnedItem {
            id: name.to_string(),
            kind: "gear/gears".to_string(),
            name: name.to_string(),
            rating,
            data: json!({"source": "ZZ", "page": "7"}),
            children,
            ..Default::default()
        };
        c.items = vec![thing("Big box", 0, vec![thing("Small box", 3, vec![])])];
        c.contacts = serde_json::from_value(json!([
            {"id": "c", "name": "Baker", "connection": 2, "loyalty": 5, "archetype": "Shop",
             "notes": "Opens early"},
        ]))
        .unwrap();
        let skill = |name: &str, rating| {
            json!({"id": name, "name": name, "linked_attribute": "AGI", "rating": rating,
                   "specializations": []})
        };
        let skills = json!([skill("Baking", 2), skill("Juggling", 6)]);
        c.skills = serde_json::from_value(skills).unwrap();
        let mut character = match edition {
            Edition::SR6 => SR6Rules.apply_improvements(&c, &[]),
            _ => SR5Rules.apply_improvements(&c, &[]),
        };
        character.pools = match edition {
            Edition::SR6 => engine::sr6::pools(&character, &[]),
            _ => engine::pools::of(&character, &[]),
        };
        let portrait = Portrait {
            id: "p".to_string(),
            contact_id: String::new(),
            media: Media::Png,
            data: vec![],
        };
        let mut extras = Extras {
            portraits: vec![portrait],
            ..Default::default()
        };
        extras.details.background = "Raised by bakers".to_string();
        Shown {
            character,
            extras,
            accounts: Accounts::default(),
            language: Language::default(),
        }
    }

    fn sheet(&self, options: &Options) -> Document {
        document(&self.subject(), options)
    }

    pub fn subject(&self) -> Subject<'_> {
        Subject {
            character: &self.character,
            extras: &self.extras,
            accounts: &self.accounts,
            language: &self.language,
        }
    }
}

fn kind(kind: Kind) -> Options {
    Options {
        kind,
        ..Default::default()
    }
}

fn ids(document: &Document) -> Vec<&str> {
    document.sections.iter().map(|s| s.id.as_str()).collect()
}

fn table<'a>(document: &'a Document, id: &str) -> &'a Table {
    let section = document.sections.iter().find(|s| s.id == id).unwrap();
    let mut tables = section.blocks.iter().filter_map(|b| match b {
        Block::Table(table) => Some(table),
        _ => None,
    });
    tables.next_back().unwrap()
}

#[test]
fn the_full_sheet_shows_things_inside_others_and_no_empty_columns() {
    for edition in [Edition::SR5, Edition::SR6] {
        let shown = Shown::new(edition);
        let made = shown.sheet(&Options::default());
        assert_eq!(made.title, "Testa");
        for id in [
            "attributes",
            "monitors",
            "skills",
            "contacts",
            "background",
            "notes",
        ] {
            assert!(ids(&made).contains(&id), "{edition:?} {id}");
        }
        assert!(!ids(&made).contains(&"spells"));
        let gear = table(&made, "gear");
        let columns: Vec<_> = gear.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(columns, ["name", "rating", "place"]);
        let rows: Vec<_> = gear
            .rows
            .iter()
            .map(|r| (r.depth, r.cells.join("/")))
            .collect();
        let wanted = [(0, "Big box//ZZ 7"), (1, "Small box/3/ZZ 7")];
        assert_eq!(rows, wanted.map(|(depth, text)| (depth, text.to_string())));
    }
}

/// The details of the only row with this name.
fn noted(shown: &Shown, section: &str, name: &str) -> String {
    let made = shown.sheet(&Options::default());
    let table = table(&made, section);
    let mut rows = table.rows.iter().filter(|r| r.cells[0].contains(name));
    rows.next().unwrap().details.join("|")
}

#[test]
fn notes_on_things_are_shown_as_they_are_now() {
    let mut shown = Shown::new(Edition::SR5);
    let quality = json!({
        "id": "q", "name": "Tall", "quality_type": "Positive", "cost": 1, "source": "", "page": "",
        "improvements": [], "incompatible_with": [], "data": {"guid": "g"},
    });
    shown.character.base.qualities = vec![serde_json::from_value(quality).unwrap()];
    // From Chummer, by the ids of its file.
    shown.extras.chummer = Some(json!({"notes": {"g": "old", "Big box": "old box"}}));
    assert_eq!(noted(&shown, "qualities", "Tall"), "old");
    assert_eq!(noted(&shown, "gear", "Big box"), "old box");
    let write = |shown: &mut Shown, text: &str| {
        let notes = &mut shown.extras.details.thing_notes;
        notes.insert("q".to_string(), text.to_string());
    };
    write(&mut shown, "new");
    assert_eq!(noted(&shown, "qualities", "Tall"), "new");
    // Cleared is cleared: the old one doesn't come back.
    write(&mut shown, "");
    assert_eq!(noted(&shown, "qualities", "Tall"), "");
    shown.character.base.items[0].by_hand.notes = "mine".to_string();
    assert_eq!(noted(&shown, "gear", "Big box"), "mine");
}

#[test]
fn an_ai_has_its_own_section_and_monitors() {
    let mut shown = Shown::new(Edition::SR5);
    let monitors = |shown: &Shown| {
        let made = shown.sheet(&kind(Kind::Monitors));
        let blocks = made.sections.into_iter().flat_map(|s| s.blocks);
        let all = blocks.filter_map(|b| match b {
            Block::Monitor(monitor) => Some(monitor.label),
            _ => None,
        });
        all.collect::<Vec<_>>()
    };
    assert_eq!(monitors(&shown)[..2], ["Physical", "Stun"]);
    assert!(!ids(&shown.sheet(&Options::default())).contains(&"ai"));
    shown.character.computed_attributes.depth = Some(4);
    shown.character.ai = Some(engine::ai::Ai {
        programs: vec![engine::ai::KnownProgram {
            name: "Think".to_string(),
            advanced: true,
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(monitors(&shown)[..2], ["Core", "Matrix"]);
    let made = shown.sheet(&Options::default());
    assert_eq!(table(&made, "ai").rows[0].cells, ["Think", "Advanced"]);
    shown.character.ai = None;
    shown.character.stun_condition_monitor = 0;
    assert_eq!(monitors(&shown)[..2], ["Condition Monitor", "Edge"]);
}

#[test]
fn the_sheet_names_the_house_rules() {
    let mut shown = Shown::new(Edition::SR5);
    assert!(!ids(&shown.sheet(&Options::default())).contains(&"house_rules"));
    let mut build = BuildSettings::standard(Edition::SR5);
    build.house = HouseRules {
        name: "Our table".to_string(),
        books: Some(vec!["AA".to_string(), "BB".to_string()]),
        // The second one is what the rulebook says anyway.
        rules: [(Rule::AttributeKarma, 4), (Rule::SkillKarma, 2)].into(),
        data: vec![CustomRef {
            name: "Homemade".to_string(),
            version: "1.2".to_string(),
            ..Default::default()
        }],
    };
    shown.character.base.build = Some(build);
    let made = shown.sheet(&Options::default());
    let rows = &table(&made, "house_rules").rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].cells[1..], ["4", "5"]);
    let written = text::render(&[made]);
    for part in ["Our table", "AA, BB", "Homemade (1.2)"] {
        assert!(written.contains(part), "{part}: {written}");
    }
}

#[test]
fn sr6_powers_are_shown_and_states_that_anyone_can_have_only_when_in_one() {
    let mut shown = Shown::new(Edition::SR6);
    let state = |id: &str, source: &str| Sr6State {
        id: id.to_string(),
        source: source.to_string(),
        label: format!("is {id}"),
        ..Default::default()
    };
    let mut sr6 = Sr6Sheet::default();
    sr6.arts.tests = vec![Sr6PowerTest {
        name: "Breathe glitter".to_string(),
        dice: 9,
        against: "Body".to_string(),
        ..Default::default()
    }];
    sr6.play.states = vec![
        state("wet", "p. 1"),
        state("cold", "p. 1"),
        state("odd", "Oddity"),
    ];
    shown.character.sr6 = Some(sr6);
    shown
        .character
        .condition
        .states
        .insert("cold".to_string(), 1);
    let made = shown.sheet(&Options::default());
    assert_eq!(
        table(&made, "power_tests").rows[0].cells,
        ["Breathe glitter", "9", "Body"]
    );
    let states = &table(&made, "reminders").rows;
    let states: Vec<_> = states.iter().map(|r| r.cells[1].as_str()).collect();
    assert_eq!(states, ["is cold", "is odd"]);

    // Those of other books are open to anyone too, and a level is told.
    let mut wobbly = state("wobbly", "Odd Book p. 9");
    (wobbly.most, wobbly.status) = (3, Some(Default::default()));
    let all = &mut shown.character.sr6.as_mut().unwrap().play.states;
    all.push(wobbly);
    let says = |shown: &Shown| {
        let rows = table(&shown.sheet(&Options::default()), "reminders")
            .rows
            .clone();
        rows.iter().map(|r| r.cells[1].clone()).collect::<Vec<_>>()
    };
    assert_eq!(says(&shown), ["is cold", "is odd"]);
    let on = &mut shown.character.condition.states;
    on.insert("wobbly".to_string(), 2);
    assert_eq!(says(&shown), ["is cold", "is odd", "is wobbly 2"]);
}

#[test]
fn sr6_has_its_own_words_in_other_languages() {
    let mut shown = Shown::new(Edition::SR6);
    let words = json!({
        "Dice": "Würfel", "Body": "Konstitution", "Defense": "Verteidigung",
        "{score} + {dice}d6": "{score} + {dice}W6",
        "Broken after {n} days": "Kaputt nach {n} Tagen",
    });
    shown.language = Language::new(
        "de",
        serde_json::from_value(words).unwrap(),
        Default::default(),
        Box::new(|a, b| a.cmp(b)),
    );
    let mut sr6 = Sr6Sheet::default();
    sr6.arts.tests = vec![Sr6PowerTest {
        name: "Breathe glitter".to_string(),
        dice: 9,
        against: "Body + Defense".to_string(),
        ..Default::default()
    }];
    sr6.play.reminders = vec![Sr6Reminder {
        source: "Oddity".to_string(),
        text: say!("Broken after {n} days", n = 3),
        ..Default::default()
    }];
    shown.character.sr6 = Some(sr6);
    let made = shown.sheet(&Options::default());
    let tests = table(&made, "power_tests");
    assert_eq!(
        tests.rows[0].cells,
        ["Breathe glitter", "9", "Konstitution + Verteidigung"]
    );
    assert_eq!(tests.columns[1].label, "Würfel");
    assert_eq!(
        table(&made, "reminders").rows[0].cells[1],
        "Kaputt nach 3 Tagen"
    );
    assert!(text::render(&[made]).contains("1W6"));
}

#[test]
fn kinds_choices_and_order_change_what_is_shown() {
    let shown = Shown::new(Edition::SR5);
    let monitors = shown.sheet(&kind(Kind::Monitors));
    assert_eq!(ids(&monitors), ["monitors"]);
    let offered = choices(&shown.subject(), Kind::Contacts);
    assert_eq!(offered, [("contacts".to_string(), "Contacts".to_string())]);

    let mut options = kind(Kind::Full);
    options.without = vec!["gear".to_string()];
    options.skills = SkillOrder::Rating;
    let made = shown.sheet(&options);
    assert!(!ids(&made).contains(&"gear"));
    assert_eq!(table(&made, "skills").rows[0].cells[0], "Juggling");
}

#[test]
fn a_dossier_has_no_numbers() {
    let shown = Shown::new(Edition::SR5);
    let made = shown.sheet(&kind(Kind::Dossier));
    assert_eq!(ids(&made), ["portrait", "dossier"]);
    let text = text::render(&[made]).replace("SR5", "");
    assert!(text.contains("Raised by bakers"));
    assert!(!text.contains(|c: char| c.is_ascii_digit()), "{text}");
}

#[test]
fn broken_monitors_stay_small() {
    let monitor = Monitor::new(String::new(), i64::MAX, u32::MAX);
    assert_eq!((monitor.boxes, monitor.filled), (MOST_BOXES, MOST_BOXES));
    assert_eq!(Monitor::new(String::new(), -3, 2).filled, 0);
}

#[test]
fn text_has_its_columns_under_each_other() {
    let row = |cells: [&str; 2], depth| Row {
        cells: cells.map(str::to_string).to_vec(),
        details: vec!["more".to_string()],
        depth,
    };
    let rows = vec![row(["Pan", "2"], 0), row(["Handle", "10"], 1)];
    let shown = Shown::new(Edition::SR5);
    let s = shown.subject();
    let columns = vec![s.wide("name", "Name"), s.number("rating", "Rating")];
    let mut monitor = Monitor::new("Stun".to_string(), 4, 1);
    monitor.line = 3;
    let made = Document {
        title: "Testa".to_string(),
        subtitle: "Human".to_string(),
        sections: vec![Section {
            id: "gear".to_string(),
            title: "Gear".to_string(),
            blocks: vec![
                Table::block("", columns, rows).unwrap(),
                Block::Monitor(monitor),
            ],
        }],
    };
    let wanted = "\
Testa
Human
=====

GEAR
Name      Rating
--------  ------
Pan            2
    more
  Handle      10
      more

Stun: [x][ ][ ] [ ]
";
    assert_eq!(text::render(&[made]), wanted);
}

#[test]
fn a_sheet_can_be_in_another_language_and_plugins_still_get_english() {
    let mut shown = Shown::new(Edition::SR5);
    let ids = |shown: &Shown| {
        let sheet = shown.sheet(&Options::default());
        let ids = ids(&sheet).into_iter().map(String::from);
        ids.collect::<Vec<_>>()
    };
    let (english, plain) = (ids(&shown), plain::plain(&shown.subject()));
    shown.language = crate::language::tests::german();
    let sheet = shown.sheet(&Options::default());
    let section = sheet.sections.iter().find(|s| s.id == "skills").unwrap();
    assert_eq!(section.title, "Fertigkeiten");
    let skills = table(&sheet, "skills");
    assert_eq!(skills.columns[0].label, "Fertigkeit");
    assert_eq!(skills.rows[0].cells[0], "Ährenkunde");
    assert_eq!(ids(&shown), english);
    assert_eq!(plain::plain(&shown.subject()), plain);
}

#[test]
fn sr6_damage_has_the_letters_of_the_language_and_plugins_keep_the_english_ones() {
    let mut shown = Shown::new(Edition::SR6);
    let sr6 = Sr6Sheet {
        weapons: vec![Sr6Weapon {
            name: "Ladle".to_string(),
            damage: "2S".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    shown.character.sr6 = Some(sr6);
    let plain = plain::plain(&shown.subject());
    let damage = |shown: &Shown| {
        let sheet = shown.sheet(&Options::default());
        table(&sheet, "weapons").rows[0].cells[2].clone()
    };
    assert_eq!(damage(&shown), "2S");
    shown.language = crate::language::tests::german();
    assert_eq!(damage(&shown), "2B");
    assert_eq!(plain::plain(&shown.subject()), plain);
}

#[test]
fn stacked_foci_and_sides_are_translated() {
    let mut shown = Shown::new(Edition::SR5);
    shown.character.base.items[0].choice = "Right".to_string();
    shown.character.magic.foci = vec![crate::engine::magic::FocusCost {
        name: "Small box + My own".to_string(),
        ..Default::default()
    }];
    shown.language = crate::language::tests::german();
    let sheet = shown.sheet(&Options::default());
    assert_eq!(table(&sheet, "gear").rows[0].cells[0], "Big box (rechts)");
    let text = text::render(&[sheet]);
    assert!(text.contains("Kistchen + My own"), "{text}");
}
