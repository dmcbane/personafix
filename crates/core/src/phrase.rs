//! Texts as the parts they are made of, so that somebody else can read them in another language.
//! A [`Language`] that records gives marks instead of texts, whatever makes texts puts those
//! together as always, and the marks are found again in what comes out.
//!
//! What is read comes from others. So it has a form of its own instead of [`Said`], in which
//! nothing is there twice, and reading it costs [`Room`] for all that it takes to make a text.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

use crate::language::{Language, without_tag};
use crate::model::said::{Arg, Joint, Said, filled};

/// Around the place of a part. No text of a player's means anything by these.
const MARKS: [char; 2] = ['\u{e000}', '\u{e001}'];

/// A piece of a text, in English.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// The same in every language.
    Text(String),
    /// One of our own words, after what tells apart those with two meanings.
    Word(String, String),
    /// Of the game data, after the kinds it can be of.
    Name(Vec<String>, String),
    /// Short codes such as "10P", after what they are for.
    Codes(String, String),
    Whole(i64),
    Number(f64, usize),
    Grouped(i64),
    Sentence(Sentence),
    /// See [`Language::reminder`].
    Reminder(Box<Part>),
}

pub type Phrase = Vec<Part>;

/// Like [`Said`], but it only has the English template, as the finished text follows from it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sentence {
    /// The template for one, if `n` is counted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    one: String,
    template: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parts: BTreeMap<String, Phrase>,
}

impl Part {
    pub(crate) fn of(said: &Said) -> Self {
        if said.template().is_empty() {
            return Part::Text(said.to_string());
        }
        // Translations have the same places, so no others are ever asked for.
        let used = |place: &str| {
            let place = format!("{{{place}}}");
            place == "{n}" || said.template().contains(&place) || said.one().contains(&place)
        };
        let args = said.args().iter().filter(|(place, _)| used(place));
        Part::Sentence(Sentence {
            one: said.one().to_string(),
            template: said.template().to_string(),
            parts: args.map(|(k, arg)| (k.clone(), phrase_of(arg))).collect(),
        })
    }
}

fn phrase_of(arg: &Arg) -> Phrase {
    vec![match arg {
        Arg::Whole(n) => Part::Whole(*n),
        Arg::Text(text) => Part::Text(text.clone()),
        Arg::Decimal { number, digits } => Part::Number(*number, *digits),
        Arg::Name { name, kind } => Part::Name(vec![kind.clone()], name.clone()),
        Arg::Word { word, context } => Part::Word(context.clone(), word.clone()),
        Arg::Said(said) => Part::of(said),
        Arg::List { list, with } => {
            let between = match with {
                Joint::And | Joint::Or => Part::Word(String::new(), with.english().to_string()),
                _ => Part::Text(with.english().to_string()),
            };
            let mut out = vec![];
            for (i, one) in list.iter().enumerate() {
                out.extend((i > 0).then(|| between.clone()));
                out.extend(phrase_of(one));
            }
            return out;
        }
    }]
}

#[derive(Default)]
pub(crate) struct Recorder(Mutex<Vec<Part>>);

impl Recorder {
    pub fn mark(&self, part: Part) -> String {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(part);
        format!("{}{}{}", MARKS[0], all.len() - 1, MARKS[1])
    }

    fn part(&self, place: &str) -> Option<Part> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(place.parse::<usize>().ok()?).cloned()
    }

    pub fn phrase(&self, text: &str) -> Phrase {
        let mut out = vec![];
        for piece in text.split_inclusive(MARKS[1]) {
            let marked = piece
                .strip_suffix(MARKS[1])
                .and_then(|p| p.rsplit_once(MARKS[0]))
                .and_then(|(before, place)| Some((before, self.part(place)?)));
            let (plain, part) = match marked {
                Some((before, part)) => (before, Some(part)),
                None => (piece, None),
            };
            match out.last_mut() {
                _ if plain.is_empty() => {}
                Some(Part::Text(last)) => last.push_str(plain),
                _ => out.push(Part::Text(plain.to_string())),
            }
            out.extend(part);
        }
        out
    }
}

// -- What comes from others --

/// Our own sentences and lists of kinds are much shorter than this.
const LONGEST_SENTENCE: usize = 1_000;
const MOST_PLACES: usize = 20;
const LONGEST_ID: usize = 60;
const MOST_KINDS: usize = 10;
const MOST_DIGITS: usize = 10;
/// Sentences inside sentences.
const DEEPEST: usize = 6;

impl Part {
    /// Whether it can be one of ours.
    pub fn is_fine(&self) -> bool {
        self.is_fine_at(0)
    }

    fn is_fine_at(&self, depth: usize) -> bool {
        let id = |id: &String| id.len() <= LONGEST_ID;
        match self {
            Part::Text(_) | Part::Whole(_) | Part::Grouped(_) => true,
            Part::Number(_, digits) => *digits <= MOST_DIGITS,
            Part::Word(context, _) | Part::Codes(context, _) => id(context),
            Part::Name(kinds, _) => kinds.len() <= MOST_KINDS && kinds.iter().all(id),
            Part::Sentence(s) => {
                let parts = s.parts.values().flatten();
                depth < DEEPEST
                    && s.one.len().max(s.template.len()) <= LONGEST_SENTENCE
                    && s.parts.len() <= MOST_PLACES
                    && s.parts.keys().all(id)
                    && parts.into_iter().all(|p| p.is_fine_at(depth + 1))
            }
            Part::Reminder(part) => depth < DEEPEST && part.is_fine_at(depth + 1),
        }
    }

    /// Letters that are looked at to make its text, whether they are shown or not. Those of the
    /// parts of a sentence come on top when they are needed.
    fn cost(&self) -> usize {
        1 + match self {
            Part::Text(text) => text.len(),
            Part::Word(context, english) => context.len() + english.len(),
            // It is looked for once for each kind.
            Part::Name(kinds, english) => {
                let all = kinds.iter().map(|k| 1 + k.len() + english.len());
                english.len() + all.sum::<usize>()
            }
            // The context is looked up with each word.
            Part::Codes(context, text) => {
                let words = 1 + text.split(|c: char| !c.is_ascii_alphabetic()).count();
                text.len()
                    .saturating_add(words.saturating_mul(context.len()))
            }
            Part::Number(..) | Part::Whole(_) | Part::Grouped(_) | Part::Reminder(_) => 0,
            Part::Sentence(s) => s.one.len() + s.template.len(),
        }
    }
}

/// How much may still be done. A sentence can have others in it, and say each of them many times,
/// so a short one can stand for a text without end, or for much work that shows nothing.
pub struct Room(Cell<Option<usize>>);

impl Room {
    pub fn new(letters: usize) -> Self {
        Room(Cell::new(Some(letters)))
    }

    /// Before something is done. None: there isn't enough, and never will be again.
    fn pay(&self, letters: usize) -> Option<()> {
        let left = self.0.get().and_then(|left| left.checked_sub(letters));
        self.0.set(left);
        left.map(|_| ())
    }
}

impl Language {
    /// None: there was no room for it, or it makes no sense.
    pub fn read(&self, phrase: &[Part], room: &Room) -> Option<String> {
        phrase
            .iter()
            .map(|part| self.read_part(part, room))
            .collect()
    }

    fn read_part(&self, part: &Part, room: &Room) -> Option<String> {
        room.pay(part.cost())?;
        let text = match part {
            Part::Text(text) => text.clone(),
            Part::Word(context, english) => self.t_in(context, english),
            Part::Name(kinds, english) => {
                let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
                self.name(&kinds, english)
            }
            Part::Codes(context, text) => self.codes(context, text),
            Part::Whole(n) => n.to_string(),
            Part::Number(n, digits) => self.number(*n, (*digits).min(MOST_DIGITS)),
            Part::Grouped(n) => self.grouped(*n),
            Part::Reminder(part) => without_tag(&self.read_part(part, room)?),
            Part::Sentence(s) => {
                let n = match s.parts.get("n").map(Vec::as_slice) {
                    Some([Part::Whole(n)]) => Some(*n),
                    _ => None,
                };
                let template = self.sentence(&s.one, &s.template, n);
                let value = |place: &str| self.read(s.parts.get(place)?, room);
                self.shown(filled(template, value)?)
            }
        };
        // It can be longer than the English one.
        room.pay(text.len())?;
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::tests::german;
    use crate::model::said::{IntoArg, list, name, word};
    use crate::{say, say_n};
    use serde_json::{Value, json};

    fn part(json: Value) -> Part {
        serde_json::from_value(json).unwrap()
    }

    fn languages() -> [Language; 3] {
        [Language::default(), german(), Language::marked()]
    }

    #[test]
    fn what_was_recorded_is_read_in_any_language() {
        let recorder = Language::recorder(Default::default());
        let left = say_n!(1, "{n} point left", "{n} points left");
        let what = list(
            [
                word("Skill"),
                name("skills/skills", "Baking"),
                left.clone().into_arg(),
            ],
            Joint::Or,
        );
        let said = say!("Needs {what}", what);
        let made = |l: &Language| {
            format!(
                "{} \"Bob\": {} / {} – {}{}, {}, {}, {}",
                l.t("Skill"),
                l.name(&["skills/skills"], "Baking"),
                l.number(0.5, 2),
                l.grouped(12500),
                l.said(&said),
                l.said(&left),
                l.said(&say_n!(3, "{n} point left", "{n} points left")),
                l.reminder(&Said::untranslated("Rope: tag: Too long")),
            )
        };
        let phrase = recorder.phrase(&made(&recorder));
        assert!(phrase.iter().all(Part::is_fine));
        let sent = serde_json::to_string(&phrase).unwrap();
        assert_eq!(serde_json::from_str::<Phrase>(&sent).unwrap(), phrase);
        for language in languages() {
            let read = language.read(&phrase, &Room::new(2000));
            assert_eq!(read, Some(made(&language)));
            assert!(language.read(&phrase, &Room::new(100)).is_none());
        }
    }

    #[test]
    fn marks_in_a_players_text_are_only_text() {
        let recorder = Language::recorder(Default::default());
        let odd = "a\u{e000}7\u{e001}b\u{e001}\u{e000}";
        assert_eq!(recorder.phrase(odd), [Part::Text(odd.to_string())]);
        let text = format!("{odd}{}", recorder.t("Skill"));
        let word = Part::Word(String::new(), "Skill".to_string());
        assert_eq!(recorder.phrase(&text), [Part::Text(odd.to_string()), word]);
    }

    /// Each says the next one ten times.
    #[test]
    fn a_text_that_grows_when_it_is_shown_has_an_end() {
        let grows = |times: usize, depth: usize| {
            (0..depth).fold(json!({"text": "ab"}), |inside, _| {
                json!({"sentence": {"template": "{a}".repeat(times), "parts": {"a": [inside]}}})
            })
        };
        let (long, deep) = (part(grows(10, 6)), part(grows(1, 7)));
        assert!(long.is_fine() && !deep.is_fine());
        for language in languages() {
            assert!(
                language
                    .read(std::slice::from_ref(&long), &Room::new(100_000))
                    .is_none()
            );
            let short = part(grows(2, 6));
            assert!(language.read(&[short], &Room::new(100_000)).is_some());
        }
        // A translation can say a place more often than English does.
        let words = json!({"See {a}": "{a}".repeat(1000)});
        let words = serde_json::from_value(words).unwrap();
        let again = Language::new("de", words, Default::default(), Box::new(|a, b| a.cmp(b)));
        let text = "a".repeat(1000);
        let see =
            part(json!({"sentence": {"template": "See {a}", "parts": {"a": [{"text": text}]}}}));
        let room = || Room::new(100_000);
        assert!(
            Language::default()
                .read(std::slice::from_ref(&see), &room())
                .is_some()
        );
        assert!(again.read(&[see], &room()).is_none());
    }

    /// What is repeated looks at much and shows nothing. With this much room, that can't be done
    /// a thousand times.
    #[test]
    fn work_that_shows_nothing_is_paid_for_too() {
        let long = "x".repeat(2_000);
        let nothing = json!({"e": []});
        let all = [
            json!({"sentence": {"template": "{e}", "one": long, "parts": nothing}}),
            json!({"sentence": {"template": format!("{}{{e", "{e}".repeat(600)), "parts": nothing}}),
            json!({"word": [long, ""]}),
            json!({"name": [[long], ""]}),
            json!({"name": [vec!["x"; 1000], ""]}),
            json!({"codes": [long, ""]}),
            json!({"codes": ["x".repeat(60), "- ".repeat(100)]}),
            json!({"reminder": {"word": [long, ""]}}),
        ];
        for inner in all {
            let sentence = json!({"template": "{a}".repeat(300), "parts": {"a": [inner]}});
            let sentence = part(json!({ "sentence": sentence }));
            for language in languages() {
                let read = language.read(std::slice::from_ref(&sentence), &Room::new(100_000));
                assert!(read.is_none(), "{inner:.60}");
            }
        }
        // Many parts with nothing in them.
        let empty = vec![json!({"text": ""}); 1000];
        let sentence = json!({"template": "{a}".repeat(300), "parts": {"a": empty}});
        let sentence = part(json!({ "sentence": sentence }));
        let read = german().read(&[sentence], &Room::new(100_000));
        assert!(read.is_none());
    }

    #[test]
    fn parts_that_cannot_be_ours_are_found() {
        let long = "x".repeat(LONGEST_SENTENCE + 1);
        let many: BTreeMap<String, Value> = (0..21).map(|i| (i.to_string(), json!([]))).collect();
        let sentence = |s: Value| json!({ "sentence": s });
        for bad in [
            json!({"number": [1.5, 99_999_999]}),
            json!({"word": [long, "a"]}),
            json!({"codes": [long, "a"]}),
            json!({"name": [[long], "a"]}),
            json!({"name": [vec!["a"; 11], "a"]}),
            sentence(json!({ "template": long })),
            sentence(json!({"template": "", "one": long})),
            sentence(json!({"template": "", "parts": many})),
            sentence(json!({"template": "", "parts": {long.as_str(): []}})),
            sentence(json!({"template": "", "parts": {"a": [{"number": [1.5, 11]}]}})),
            json!({"reminder": {"number": [1.5, 11]}}),
        ] {
            assert!(!part(bad.clone()).is_fine(), "{bad:.60}");
        }
        // A place without a part.
        let odd = part(sentence(json!({"template": "{a}"})));
        assert!(german().read(&[odd], &Room::new(1000)).is_none());
    }

    #[test]
    fn parts_that_no_sentence_says_are_left_out() {
        let said = say!("Needs {what}", what = "a", more = "private");
        let sent = serde_json::to_string(&Part::of(&said)).unwrap();
        assert!(!sent.contains("private"));
    }
}
