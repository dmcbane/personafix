//! What a module is asked and what it may answer. Panels are drawn by the app's own components,
//! from texts and nothing else.

use std::collections::{BTreeMap, BTreeSet};

use personafix_core::engine::learning::Raise;
use personafix_core::model::{build::Budget, character::ComputedCharacter, edition::Edition};
use personafix_core::say;
use personafix_core::sheets::plain::Plain;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::changes::{Change, Kind, MOST_CHANGES};
use super::manifest::{Manifest, Want};
use super::run::{self, Limits};
use super::{INTERFACE, is_line, odd};
use crate::error::AppError;

const BIGGEST_INPUT: usize = 2 << 20;
/// What a player writes in the fields of a panel.
const BIGGEST_FIELDS: usize = 64 << 10;
const MOST_PARTS: usize = 200;
/// Cells, numbers and options too, as each has to be drawn.
const MOST_PIECES: usize = 3000;
const MOST_COLUMNS: usize = 12;
const MOST_PROBLEMS: usize = 20;
const LONGEST_LINE: usize = 200;
const LONGEST_TEXT: usize = 5000;

/// What happened. `Press` only follows a click of the player.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Event {
    Open,
    Press {
        button: String,
        fields: BTreeMap<String, String>,
    },
}

/// Something karma can raise.
#[derive(Debug, Serialize)]
struct Raisable<'a> {
    what: Kind,
    name: &'a str,
    subject: &'a str,
    from: u8,
    karma: i32,
    /// Why it can't be raised. Empty: it can.
    blocked: &'a str,
}

/// A skill the character doesn't have.
#[derive(Debug, Serialize)]
struct Learnable<'a> {
    what: Kind,
    /// Of knowledge skills only the category is known.
    name: &'a str,
    subject: &'a str,
    /// Whether it has to be said what it is for.
    exotic: bool,
    karma: i32,
    blocked: &'a str,
}

#[derive(Debug, Serialize)]
pub struct Shown<'a> {
    #[serde(flatten)]
    plain: Plain,
    /// None: it is still being made, and `budget` says what there is instead.
    karma: Option<i32>,
    nuyen: Option<i64>,
    raises: Vec<Raisable<'a>>,
    learns: Vec<Learnable<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget: Option<&'a [Budget]>,
}

impl<'a> Shown<'a> {
    /// One that is still being made. Its attributes and skills aren't raised by plugins.
    pub fn draft(plain: Plain, budget: &'a [Budget]) -> Self {
        Shown {
            plain,
            karma: None,
            nuyen: None,
            raises: vec![],
            learns: vec![],
            budget: Some(budget),
        }
    }

    pub fn new(c: &'a ComputedCharacter, plain: Plain) -> Self {
        let raises = Kind::ALL.into_iter().flat_map(|what| {
            what.list(c).iter().map(move |r| Raisable {
                what,
                name: &r.name,
                subject: &r.subject,
                from: r.from,
                karma: r.karma,
                blocked: &r.blocked,
            })
        });
        let learnable = |what: Kind, r: &'a Raise| Learnable {
            what,
            name: match what {
                Kind::Knowledge => "",
                _ => &r.name,
            },
            subject: match what {
                Kind::Knowledge => &r.category,
                _ => "",
            },
            exotic: r.exotic,
            karma: r.karma,
            blocked: &r.blocked,
        };
        let new = c.learning.skills.iter();
        let new = new.filter(|r| r.from == 0 && r.subject.is_empty());
        let known = c.learning.new_knowledge.iter();
        let learns = new.map(|r| learnable(Kind::Skill, r));
        let learns = learns.chain(known.map(|r| learnable(Kind::Knowledge, r)));
        Shown {
            plain,
            karma: Some(c.total_karma_earned - c.total_karma_spent),
            nuyen: Some(c.nuyen),
            raises: raises.filter(|r| r.from > 0).collect(),
            learns: learns.collect(),
            budget: None,
        }
    }
}

#[derive(Debug, Serialize)]
struct Question<'a> {
    interface: u32,
    event: &'a Event,
    edition: Edition,
    /// Whether the character is still being made.
    creation: bool,
    /// Only for one that wants to read it.
    character: Option<&'a Shown<'a>>,
    data: Option<&'a Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Number {
    label: String,
    value: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    #[default]
    Line,
    Text,
    Number,
    /// "yes" or "".
    Tick,
    Choice,
}

/// A part of a panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
pub enum Part {
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    Numbers {
        numbers: Vec<Number>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Field {
        id: String,
        label: String,
        #[serde(default)]
        input: Input,
        #[serde(default)]
        value: String,
        /// Of a choice.
        #[serde(default)]
        options: Vec<String>,
    },
    Button {
        id: String,
        label: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Answer {
    pub panel: Vec<Part>,
    /// Shown among what is wrong with the character.
    pub problems: Vec<String>,
    pub changes: Vec<Change>,
    /// What it keeps from now on. None: what it has.
    pub data: Option<Value>,
}

fn line(text: &str) -> Result<(), String> {
    match is_line(text, LONGEST_LINE) {
        true => Ok(()),
        false => Err(format!(
            "a line is longer than {LONGEST_LINE} letters, or has characters that can't be shown"
        )),
    }
}

fn is_part_id(id: &str) -> bool {
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    (1..=40).contains(&id.len()) && id.chars().all(fine)
}

impl Part {
    /// How many pieces it has, if it can be drawn.
    fn check<'a>(&'a self, ids: &mut BTreeSet<&'a str>) -> Result<usize, String> {
        let mut own = |id: &'a str| match is_part_id(id) && ids.insert(id) {
            true => Ok(()),
            false => Err("a field or button has no id, an odd one or another's".to_string()),
        };
        match self {
            Part::Heading { text } => line(text)?,
            Part::Text { text } => {
                if odd(text) || text.chars().count() > LONGEST_TEXT {
                    return Err(format!(
                        "a text is longer than {LONGEST_TEXT} letters, or has characters that \
                         can't be shown"
                    ));
                }
            }
            Part::Numbers { numbers } => {
                for n in numbers {
                    line(&n.label)?;
                    line(&n.value)?;
                }
                return Ok(1 + numbers.len());
            }
            Part::Table { columns, rows } => {
                if columns.is_empty() || columns.len() > MOST_COLUMNS {
                    return Err(format!("a table has 1 to {MOST_COLUMNS} columns"));
                }
                if rows.iter().any(|r| r.len() != columns.len()) {
                    return Err("a table has a row with more or fewer cells than columns".into());
                }
                for cell in columns.iter().chain(rows.iter().flatten()) {
                    line(cell)?;
                }
                return Ok(1 + (1 + rows.len()) * (1 + columns.len()));
            }
            Part::Field {
                id,
                label,
                value,
                options,
                ..
            } => {
                own(id)?;
                line(label)?;
                if odd(value) || value.chars().count() > LONGEST_TEXT {
                    return Err("a field's value is too long or odd".to_string());
                }
                for option in options {
                    line(option)?;
                }
                return Ok(1 + options.len());
            }
            Part::Button { id, label } => {
                own(id)?;
                line(label)?;
            }
        }
        Ok(1)
    }
}

impl Answer {
    /// Nothing but what the plugin has asked for, and only after a click.
    fn check(&self, manifest: &Manifest, event: &Event) -> Result<(), String> {
        let (changes, keeps) = (!self.changes.is_empty(), self.data.is_some());
        if *event == Event::Open && (changes || keeps) {
            return Err("it wants to change something without a click".to_string());
        }
        if changes && !manifest.wants(Want::ProposeChanges) {
            return Err("it proposes changes, which it hasn't asked for".to_string());
        }
        if keeps && !manifest.wants(Want::KeepData) {
            return Err("it wants to keep data, which it hasn't asked for".to_string());
        }
        for (count, most, what) in [
            (self.panel.len(), MOST_PARTS, "parts"),
            (self.problems.len(), MOST_PROBLEMS, "problems"),
            (self.changes.len(), MOST_CHANGES, "changes"),
        ] {
            if count > most {
                return Err(format!("its answer has more than {most} {what}"));
            }
        }
        let (mut ids, mut pieces) = (BTreeSet::new(), 0);
        for part in &self.panel {
            pieces += part.check(&mut ids)?;
        }
        if pieces > MOST_PIECES {
            return Err(format!("its panel has more than {MOST_PIECES} pieces"));
        }
        self.problems.iter().try_for_each(|p| line(p))
    }
}

/// Messages can repeat what a plugin has written.
pub fn tidy(message: &str) -> String {
    let fine = message.chars().filter(|c| !odd(&c.to_string()));
    fine.take(300).collect()
}

/// What a module is given: only what the player was told it reads.
pub fn question(
    manifest: &Manifest,
    event: &Event,
    edition: Edition,
    character: &Shown,
    data: Option<&Value>,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&Question {
        interface: INTERFACE,
        event,
        edition,
        creation: character.budget.is_some(),
        character: manifest.wants(Want::ReadCharacter).then_some(character),
        data: data.filter(|_| manifest.wants(Want::KeepData)),
    })
}

/// Asks a module. The outer error is ours, the inner one the plugin's.
pub fn ask(
    manifest: &Manifest,
    module: &[u8],
    event: &Event,
    edition: Edition,
    character: &Shown,
    data: Option<&Value>,
    limits: Limits,
) -> Result<Result<Answer, String>, AppError> {
    if let Event::Press { fields, .. } = event {
        let size: usize = fields.iter().map(|(id, text)| id.len() + text.len()).sum();
        if size > BIGGEST_FIELDS {
            return Err(AppError::validation(say!(
                "That is too much text for a plugin"
            )));
        }
    }
    let input = question(manifest, event, edition, character, data)?;
    if input.len() > BIGGEST_INPUT {
        return Err(AppError::validation(say!(
            "The character is too large for plugins"
        )));
    }
    let answer = run::call(module, &input, limits).and_then(|bytes| {
        let read = serde_json::from_slice::<Answer>(&bytes);
        let answer = read.map_err(|e| format!("its answer can't be read: {e}"))?;
        answer.check(manifest, event)?;
        Ok(answer)
    });
    Ok(answer.map_err(|e| tidy(&e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(answer: Value, wants: &[Want], event: &Event) -> Result<(), String> {
        let manifest = Manifest {
            interface: 1,
            id: "abc".to_string(),
            name: "A".to_string(),
            version: String::new(),
            author: String::new(),
            description: String::new(),
            editions: vec![],
            wants: wants.iter().copied().collect(),
        };
        let answer: Answer = serde_json::from_value(answer).map_err(|e| e.to_string())?;
        answer.check(&manifest, event)
    }

    const ALL: [Want; 3] = [Want::ReadCharacter, Want::ProposeChanges, Want::KeepData];

    fn press() -> Event {
        Event::Press {
            button: "a".to_string(),
            fields: BTreeMap::new(),
        }
    }

    #[test]
    fn a_panel_is_made_of_simple_parts() {
        let panel = json!({"panel": [
            {"kind": "heading", "text": "Log"},
            {"kind": "text", "text": "One\nTwo"},
            {"kind": "numbers", "numbers": [{"label": "Runs", "value": "3"}]},
            {"kind": "table", "columns": ["A", "B"], "rows": [["1", "2"]]},
            {"kind": "field", "id": "name", "label": "Name"},
            {"kind": "field", "id": "how", "label": "How", "input": "choice", "options": ["x"]},
            {"kind": "button", "id": "add", "label": "Add"}
        ], "problems": ["No run yet"]});
        check(panel, &[], &Event::Open).unwrap();
        check(json!({}), &[], &Event::Open).unwrap();
    }

    #[test]
    fn odd_panels_are_refused() {
        let field = json!({"kind": "field", "id": "a", "label": "A"});
        let table = |columns: usize, rows: usize| {
            let row = vec!["x"; columns];
            json!({"kind": "table", "columns": row, "rows": vec![row.clone(); rows]})
        };
        for (panel, why) in [
            (json!([{"kind": "html", "text": "<b>"}]), "unknown variant"),
            (
                json!([{"kind": "text", "text": "", "html": 1}]),
                "unknown field",
            ),
            (
                json!([{"kind": "text", "text": "a\u{202E}b"}]),
                "can't be shown",
            ),
            (
                json!([{"kind": "heading", "text": "x".repeat(201)}]),
                "longer than",
            ),
            (json!([field, field]), "another's"),
            (json!([{"kind": "button", "id": "a b", "label": ""}]), "odd"),
            (json!([table(0, 0)]), "columns"),
            (json!([table(13, 1)]), "columns"),
            (
                json!([{"kind": "table", "columns": ["a"], "rows": [[]]}]),
                "fewer cells",
            ),
            (json!([table(2, 1200)]), "more than 3000 pieces"),
            (
                json!(vec![json!({"kind": "text", "text": ""}); 201]),
                "200 parts",
            ),
        ] {
            let error = check(json!({"panel": panel}), &ALL, &press()).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
        let many = json!({"problems": vec!["x"; 21]});
        assert!(check(many, &ALL, &press()).is_err());
        assert!(check(json!({"script": ""}), &ALL, &press()).is_err());
        assert_eq!(tidy(&"a\u{202E}".repeat(400)), "a".repeat(300));
    }

    #[test]
    fn nothing_is_changed_without_leave_and_a_click() {
        let change = json!({"changes": [{"kind": "karma", "amount": 1, "reason": "x"}]});
        let data = json!({"data": {}});
        for (answer, wanted) in [(change, Want::ProposeChanges), (data, Want::KeepData)] {
            check(answer.clone(), &[wanted], &press()).unwrap();
            let without = check(answer.clone(), &[Want::ReadCharacter], &press());
            assert!(without.unwrap_err().contains("hasn't asked"));
            let early = check(answer, &ALL, &Event::Open).unwrap_err();
            assert!(early.contains("without a click"));
        }
    }
}
