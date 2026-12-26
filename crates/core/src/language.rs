//! What is needed to say something in the player's language. It is made by the app and handed to
//! what shows texts to a player; the rules never ask for it.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde::Deserialize;

use crate::model::said::{Arg, Joint, Said, filled};
use crate::phrase::{Part, Phrase, Recorder};

/// The marks that the made-up language for tests puts around every text it is given.
pub const MARKS: [&str; 2] = ["⟦", "⟧"];

/// The translation of a text, or one for each form a number asks for.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Translation {
    Text(String),
    Forms(HashMap<String, String>),
}

pub type Words = HashMap<String, Translation>;
/// By kind and English name.
pub type Names = HashMap<String, HashMap<String, String>>;
type Order = Box<dyn Fn(&str, &str) -> Ordering + Send + Sync>;

/// The default is English.
#[derive(Default)]
pub struct Language {
    /// Like "de" or "pt-BR". "": English.
    code: String,
    words: Words,
    names: Names,
    order: Option<Order>,
    marked: bool,
    recorder: Option<Recorder>,
}

/// The key of a text in a language's files. The context tells apart what is one word in English.
pub fn key(context: &str, english: &str) -> String {
    match context {
        "" => english.to_string(),
        context => format!("{english} @{context}"),
    }
}

/// The key of a sentence that has another form for one.
pub fn counted_key(one: &str, many: &str) -> String {
    format!("{one} | {many}")
}

/// See [`Language::reminder`].
pub(crate) fn without_tag(said: &str) -> String {
    let tag = |part: &&str| part.is_empty() || part.contains(|c: char| !c.is_ascii_lowercase());
    said.split(": ").filter(tag).collect::<Vec<_>>().join(": ")
}

impl Language {
    pub fn new(code: &str, words: Words, names: Names, order: Order) -> Self {
        Language {
            code: code.to_string(),
            words,
            names,
            order: Some(order),
            ..Default::default()
        }
    }

    /// One that writes down what it is asked for, see [`crate::phrase`]. It needs the words that
    /// are known, but not what they are in any language.
    pub fn recorder(words: Words) -> Self {
        Language {
            words,
            recorder: Some(Recorder::default()),
            ..Default::default()
        }
    }

    /// The parts of a text that was made with a recorder.
    pub fn phrase(&self, text: &str) -> Phrase {
        match &self.recorder {
            Some(recorder) => recorder.phrase(text),
            None => vec![Part::Text(text.to_string())],
        }
    }

    /// The mark for a part, if this one records. Nothing stays nothing.
    fn recorded(&self, english: &str, part: impl FnOnce() -> Part) -> Option<String> {
        let recorder = self.recorder.as_ref()?;
        Some(match english {
            "" => String::new(),
            _ => recorder.mark(part()),
        })
    }

    /// The made-up language of the tests.
    pub fn marked() -> Self {
        Language {
            marked: true,
            ..Default::default()
        }
    }

    /// Marks what this language has, and every name, to find what it lacks.
    pub fn with_marks(self) -> Self {
        Language {
            marked: true,
            ..self
        }
    }

    pub fn is_english(&self) -> bool {
        self.code.is_empty() && !self.marked && self.recorder.is_none()
    }

    pub fn code(&self) -> &str {
        match self.code.as_str() {
            "" => "en",
            code => code,
        }
    }

    pub(crate) fn shown(&self, text: String) -> String {
        match self.marked && !text.is_empty() {
            true => format!("{}{text}{}", MARKS[0], MARKS[1]),
            false => text,
        }
    }

    pub fn t(&self, english: &str) -> String {
        self.t_in("", english)
    }

    /// Whether it is a word of our own that this language has.
    pub fn has(&self, english: &str) -> bool {
        self.words.contains_key(english)
    }

    /// For words with two meanings: `t_in("spirit", "Force")`.
    pub fn t_in(&self, context: &str, english: &str) -> String {
        let part = || Part::Word(context.to_string(), english.to_string());
        if let Some(mark) = self.recorded(english, part) {
            return mark;
        }
        let found = match self.words.get(&key(context, english)) {
            Some(Translation::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        match found {
            None if !self.words.is_empty() => english.to_string(),
            found => self.shown(found.unwrap_or(english).to_string()),
        }
    }

    /// Short codes of the game data, such as "10P" or "SA/BF". They are translated word by word,
    /// as one letter means something else in every context.
    pub fn codes(&self, context: &str, text: &str) -> String {
        let part = || Part::Codes(context.to_string(), text.to_string());
        if let Some(mark) = self.recorded(text, part) {
            return mark;
        }
        let one = |text: &str| {
            let keys = [key(context, text), text.to_string()];
            let mut found = keys.iter().filter_map(|key| self.words.get(key));
            match found.next() {
                Some(Translation::Text(text)) => Some(text.clone()),
                _ => None,
            }
        };
        let made = one(text).unwrap_or_else(|| {
            let mut made = String::new();
            for part in text.split_inclusive(|c: char| !c.is_ascii_alphabetic()) {
                let word = part.trim_end_matches(|c: char| !c.is_ascii_alphabetic());
                made += &one(word).unwrap_or_else(|| word.to_string());
                made += &part[word.len()..];
            }
            made
        });
        self.shown(made)
    }

    /// The name of something of the game data. Kinds are asked in turn; without any that has the
    /// name, it stays as it is.
    pub fn name(&self, kinds: &[&str], english: &str) -> String {
        let all = || kinds.iter().map(|k| k.to_string()).collect();
        let part = || Part::Name(all(), english.to_string());
        if let Some(mark) = self.recorded(english, part) {
            return mark;
        }
        let mut named = kinds.iter().filter_map(|kind| self.names.get(*kind));
        let found = named.find_map(|names| names.get(english));
        self.shown(found.map_or(english, String::as_str).to_string())
    }

    pub fn number(&self, n: f64, digits: usize) -> String {
        if let Some(mark) = self.recorded("0", || Part::Number(n, digits)) {
            return mark;
        }
        self.with_comma(&format!("{n:.digits$}"))
    }

    fn with_comma(&self, number: &str) -> String {
        match self.code.split('-').next() {
            Some("de" | "fr" | "pt" | "es" | "it" | "ru" | "pl") => number.replace('.', ","),
            _ => number.to_string(),
        }
    }

    /// "12,500"
    pub fn grouped(&self, n: i64) -> String {
        if let Some(mark) = self.recorded("0", || Part::Grouped(n)) {
            return mark;
        }
        let between = match self.code.split('-').next() {
            Some("de" | "pt" | "es" | "it") => '.',
            Some("fr" | "ru" | "pl") => '\u{202f}',
            _ => ',',
        };
        let digits = n.unsigned_abs().to_string();
        let mut out = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(between);
            }
            out.push(digit);
        }
        if n < 0 { format!("-{out}") } else { out }
    }

    /// Which form of a word goes with a number.
    fn form(&self, n: i64) -> &'static str {
        match (self.code.split('-').next(), n) {
            (Some("ja" | "zh" | "ko"), _) => "other",
            (Some("fr" | "pt"), 0 | 1) => "one",
            (_, 1) => "one",
            _ => "other",
        }
    }

    fn arg(&self, arg: &Arg) -> String {
        match arg {
            Arg::Whole(n) => n.to_string(),
            Arg::Text(text) => text.clone(),
            Arg::Decimal { number, digits } => self.number(*number, *digits),
            Arg::Name { name, kind } => self.name(&[kind.as_str()], name),
            Arg::Word { word, context } if context.is_empty() => self.t(word),
            Arg::Word { word, context } => self.t_in(context, word),
            Arg::Said(said) => self.said(said),
            Arg::List { list, with } => {
                let with = match with {
                    Joint::And | Joint::Or => self.t(with.english()),
                    _ => with.english().to_string(),
                };
                let all: Vec<_> = list.iter().map(|a| self.arg(a)).collect();
                all.join(&with)
            }
        }
    }

    pub fn said(&self, said: &Said) -> String {
        if let Some(mark) = self.recorded(said, || Part::of(said)) {
            return mark;
        }
        if said.template().is_empty() || self.is_english() {
            return said.to_string();
        }
        let n = match said.args().get("n") {
            Some(Arg::Whole(n)) => Some(*n),
            _ => None,
        };
        let template = self.sentence(said.one(), said.template(), n);
        let value = |place: &str| said.args().get(place).map(|a| self.arg(a));
        self.shown(filled(template, value).unwrap_or_else(|| said.to_string()))
    }

    /// The sentence with places for its parts, in this language if it has it. `one` can be "".
    pub(crate) fn sentence<'a>(&'a self, one: &'a str, many: &'a str, n: Option<i64>) -> &'a str {
        let found = match one {
            "" => self.words.get(many),
            one => self.words.get(&counted_key(one, many)),
        };
        let found = match found {
            Some(Translation::Text(text)) => Some(text.as_str()),
            Some(Translation::Forms(forms)) => {
                let form = forms.get(self.form(n.unwrap_or(0)));
                form.or_else(|| forms.get("other")).map(String::as_str)
            }
            None => None,
        };
        found.unwrap_or(match n {
            Some(1) if !one.is_empty() => one,
            _ => many,
        })
    }

    /// What the rules couldn't do for the character. "Thing: tag: problem" is for those who look
    /// after the game data, so the tag is left out.
    pub fn reminder(&self, said: &Said) -> String {
        if let Some(mark) = self.recorded(said, || Part::Reminder(Box::new(Part::of(said)))) {
            return mark;
        }
        without_tag(&self.said(said))
    }

    /// The order of names in a list, by what is shown. In English it stays that of the letters.
    pub fn order(&self, a: &str, b: &str) -> Ordering {
        match &self.order {
            Some(order) => order(a, b),
            None => a.cmp(b),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::said::{k, name, word};
    use crate::{say, say_n};
    use serde_json::json;

    /// With invented entries.
    pub(crate) fn german() -> Language {
        let words = json!({
            "Skill": "Fertigkeit", "Skills": "Fertigkeiten", "Force @spirit": "Kraftstufe",
            "Needs {what}": "Braucht {what}", " or ": " oder ", "Grenade": "Granate",
            "Right @side": "rechts", "P @damage": "K", "S @damage": "B", "S @duration": "A", "Per Spell @range": "wie Zauber",
            "{n} point left | {n} points left": {"one": "Noch {n} Punkt", "other": "Noch {n} Punkte"},
        });
        let names = json!({"gear/gears": {"Small box": "Kistchen"}, "skills/skills": {"Baking": "Ährenkunde", "Juggling": "Balancieren"}});
        Language::new(
            "de",
            serde_json::from_value(words).unwrap(),
            serde_json::from_value(names).unwrap(),
            Box::new(|a, b| a.replace('Ä', "A").cmp(&b.replace('Ä', "A"))),
        )
    }

    #[test]
    fn words_names_and_numbers_are_translated_and_the_rest_stays() {
        let de = german();
        assert_eq!(de.t(k("Skill")), "Fertigkeit");
        assert_eq!(de.t("Unknown"), "Unknown");
        assert_eq!(de.t_in("spirit", "Force"), "Kraftstufe");
        assert_eq!(de.t("Force"), "Force");
        assert_eq!(
            de.name(&["gear/gears", "skills/skills"], "Baking"),
            "Ährenkunde"
        );
        assert_eq!(de.name(&["gear/gears"], "Baking"), "Baking");
        assert_eq!(
            (de.number(0.5, 2), de.grouped(-12500)),
            ("0,50".into(), "-12.500".into())
        );
        let en = Language::default();
        assert_eq!(
            (en.number(0.5, 2), en.grouped(1234567)),
            ("0.50".into(), "1,234,567".into())
        );
        assert!(de.order("Ährenkunde", "Balancieren").is_lt());
        assert_eq!((en.code(), de.code()), ("en", "de"));
    }

    #[test]
    fn codes_are_translated_word_by_word() {
        let de = german();
        assert_eq!(de.codes("damage", "(9P(f)/5S"), "(9K(f)/5B");
        assert_eq!(de.codes("damage", "Grenade"), "Granate");
        assert_eq!(de.codes("duration", "S"), "A");
        assert_eq!(de.codes("range", "Per Spell"), "wie Zauber");
        assert_eq!(de.codes("damage", "PS 3 m"), "PS 3 m");
        assert_eq!(Language::default().codes("damage", "9P"), "9P");
    }

    #[test]
    fn sentences_are_translated_with_their_parts() {
        let de = german();
        let what =
            crate::model::said::list([name("skills/skills", "Baking"), word("Skill")], Joint::Or);
        let said = say!("Needs {what}", what);
        assert_eq!(said, "Needs Baking or Skill");
        assert_eq!(de.said(&said), "Braucht Ährenkunde oder Fertigkeit");
        let left = |n: i32| de.said(&say_n!(n, "{n} point left", "{n} points left"));
        assert_eq!([left(1), left(3)], ["Noch 1 Punkt", "Noch 3 Punkte"]);
        assert_eq!(de.said(&Said::untranslated("As it is")), "As it is");
        assert_eq!(de.said(&say!("Not there: {n}", n = 2)), "Not there: 2");
    }

    #[test]
    fn the_marked_language_shows_what_went_through_here() {
        let marked = Language::marked();
        assert_eq!(marked.t("Skill"), "⟦Skill⟧");
        assert_eq!(marked.t(""), "");
        assert_eq!(
            marked.said(&say!("Not there: {n}", n = 2)),
            "⟦Not there: 2⟧"
        );
    }
}
