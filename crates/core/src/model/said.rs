//! What the rules say to the player, so that it can be said in every language: an English
//! sentence with places for its parts, and the parts. It can be used like the finished English
//! text. The other languages are in `apps/desktop/src/lang/`, see `docs/translations.md`.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Said {
    english: String,
    /// "Needs {what}". Empty: only the English text is there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    template: String,
    /// The template for one, if `n` is counted.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    one: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    args: BTreeMap<String, Arg>,
}

/// A part of a sentence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum Arg {
    Whole(#[ts(type = "number")] i64),
    /// As it is in every language, such as what a player wrote.
    Text(String),
    Decimal {
        number: f64,
        digits: usize,
    },
    /// Something of the game data, by its English name.
    Name {
        name: String,
        /// Of the catalogue, such as "spells/spells". "": it isn't known.
        kind: String,
    },
    /// One of our own words, listed with [`k`].
    Word {
        word: String,
        /// For one with two meanings.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        context: String,
    },
    List {
        list: Vec<Arg>,
        with: Joint,
    },
    Said(Said),
}

/// What stands between the parts of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Joint {
    Comma,
    Semicolon,
    Space,
    /// Each in a line of its own.
    Lines,
    And,
    Or,
}

impl Joint {
    pub fn english(self) -> &'static str {
        match self {
            Joint::Comma => ", ",
            Joint::Semicolon => "; ",
            Joint::Space => " ",
            Joint::Lines => "\n- ",
            Joint::And => k(" and "),
            Joint::Or => k(" or "),
        }
    }
}

/// Puts an English word on the list of those to translate. It is translated where it is shown.
pub const fn k(english: &'static str) -> &'static str {
    english
}

/// A word of our own that was listed with [`k`].
pub fn word(english: impl Into<String>) -> Arg {
    word_in("", english)
}

/// A word with two meanings: `word_in("vehicle", "Body")`.
pub fn word_in(context: &str, english: impl Into<String>) -> Arg {
    Arg::Word {
        word: english.into(),
        context: context.to_string(),
    }
}

/// The name of an entry of the game data. `kind` can be "" where it isn't known.
pub fn name(kind: &str, name: impl Into<String>) -> Arg {
    Arg::Name {
        name: name.into(),
        kind: kind.to_string(),
    }
}

/// The name of a skill.
pub fn skill_name(name: impl Into<String>) -> Arg {
    self::name("skills/skills", name)
}

pub fn decimal(number: f64, digits: usize) -> Arg {
    Arg::Decimal { number, digits }
}

pub fn list<A: IntoArg>(parts: impl IntoIterator<Item = A>, with: Joint) -> Arg {
    Arg::List {
        list: parts.into_iter().map(IntoArg::into_arg).collect(),
        with,
    }
}

pub fn names<N: Into<String>>(kind: &str, all: impl IntoIterator<Item = N>) -> Arg {
    list(all.into_iter().map(|n| name(kind, n)), Joint::Comma)
}

/// What can be a part of a sentence as it is.
pub trait IntoArg {
    fn into_arg(self) -> Arg;
}

macro_rules! whole {
    ($($number:ty),*) => {$(
        impl IntoArg for $number {
            fn into_arg(self) -> Arg {
                Arg::Whole(self as i64)
            }
        }
    )*};
}
whole!(i8, u8, i32, u32, i64, usize);

impl IntoArg for f64 {
    fn into_arg(self) -> Arg {
        let digits = self.to_string().split_once('.').map_or(0, |(_, d)| d.len());
        decimal(self, digits)
    }
}

impl IntoArg for &str {
    fn into_arg(self) -> Arg {
        Arg::Text(self.to_string())
    }
}

impl IntoArg for String {
    fn into_arg(self) -> Arg {
        Arg::Text(self)
    }
}

impl IntoArg for Said {
    fn into_arg(self) -> Arg {
        Arg::Said(self)
    }
}

impl IntoArg for Arg {
    fn into_arg(self) -> Arg {
        self
    }
}

impl<T: IntoArg + Clone> IntoArg for &T {
    fn into_arg(self) -> Arg {
        self.clone().into_arg()
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arg::Whole(n) => write!(f, "{n}"),
            Arg::Decimal { number, digits } => write!(f, "{number:.digits$}"),
            Arg::Text(text) | Arg::Name { name: text, .. } | Arg::Word { word: text, .. } => {
                f.write_str(text)
            }
            Arg::Said(said) => f.write_str(said),
            Arg::List { list, with } => {
                for (i, part) in list.iter().enumerate() {
                    f.write_str(if i > 0 { with.english() } else { "" })?;
                    part.fmt(f)?;
                }
                Ok(())
            }
        }
    }
}

/// The template with something for each `{place}`. What is put in is never read again. None: a
/// place has nothing.
pub(crate) fn filled(template: &str, value: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once('{') {
        let (place, after) = after.split_once('}')?;
        out.push_str(before);
        out.push_str(&value(place)?);
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

impl Said {
    /// Use [`say!`], which the list of texts to translate is made from.
    pub fn new<const N: usize>(template: &'static str, args: [(&str, Arg); N]) -> Self {
        Said::counted("", template, args)
    }

    /// Use [`say_n!`]. `n` says how many there are.
    pub fn counted<const N: usize>(
        one: &'static str,
        template: &'static str,
        args: [(&str, Arg); N],
    ) -> Self {
        let args: BTreeMap<_, _> = args.map(|(key, arg)| (key.to_string(), arg)).into();
        let single = !one.is_empty() && args.get("n") == Some(&Arg::Whole(1));
        let used = if single { one } else { template };
        let english = filled(used, |place| args.get(place).map(Arg::to_string));
        debug_assert!(english.is_some(), "\"{used}\" has a place without a part");
        Said {
            english: english.unwrap_or_else(|| used.to_string()),
            template: template.to_string(),
            one: one.to_string(),
            args,
        }
    }

    /// A text that is only there in English so far. `tools/words.mjs` counts these.
    pub fn untranslated(english: impl Into<String>) -> Self {
        Said {
            english: english.into(),
            ..Default::default()
        }
    }

    /// A part by itself, such as a name or a list.
    pub fn of(part: Arg) -> Self {
        match part {
            Arg::Said(said) => said,
            part => Said {
                english: part.to_string(),
                template: "{it}".to_string(),
                one: String::new(),
                args: [("it".to_string(), part)].into(),
            },
        }
    }

    pub fn template(&self) -> &str {
        &self.template
    }

    pub fn one(&self) -> &str {
        &self.one
    }

    pub fn args(&self) -> &BTreeMap<String, Arg> {
        &self.args
    }
}

/// The finished English sentence.
impl Deref for Said {
    type Target = str;

    fn deref(&self) -> &str {
        &self.english
    }
}

/// So that a list of them can be joined.
impl Borrow<str> for Said {
    fn borrow(&self) -> &str {
        &self.english
    }
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self)
    }
}

impl From<Said> for String {
    fn from(said: Said) -> String {
        said.english
    }
}

impl PartialEq for Said {
    fn eq(&self, other: &Said) -> bool {
        self.english == other.english
    }
}

impl Eq for Said {}

impl PartialOrd for Said {
    fn partial_cmp(&self, other: &Said) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Said {
    fn cmp(&self, other: &Said) -> std::cmp::Ordering {
        self.english.cmp(&other.english)
    }
}

impl PartialEq<str> for Said {
    fn eq(&self, other: &str) -> bool {
        self.english == other
    }
}

impl PartialEq<&str> for Said {
    fn eq(&self, other: &&str) -> bool {
        self.english == *other
    }
}

impl PartialEq<String> for Said {
    fn eq(&self, other: &String) -> bool {
        self.english == *other
    }
}

/// A sentence and its parts: `say!("{name} can't start above {most}", name = &group.name, most)`.
#[macro_export]
macro_rules! say {
    ($template:literal $(, $key:ident $(= $value:expr)?)* $(,)?) => {
        $crate::model::said::Said::new(
            $template,
            [$((stringify!($key), $crate::part!($key $(= $value)?))),*],
        )
    };
}

/// The same with a number `n` that decides between two sentences:
/// `say_n!(left, "{n} point left", "{n} points left")`.
#[macro_export]
macro_rules! say_n {
    ($n:expr, $one:literal, $many:literal $(, $key:ident $(= $value:expr)?)* $(,)?) => {
        $crate::model::said::Said::counted(
            $one,
            $many,
            [("n", $crate::part!(n = $n)) $(, (stringify!($key), $crate::part!($key $(= $value)?)))*],
        )
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! part {
    ($key:ident = $value:expr) => {
        $crate::model::said::IntoArg::into_arg($value)
    };
    ($key:ident) => {
        $crate::model::said::IntoArg::into_arg(&$key)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_sentence_is_its_english_text_and_keeps_its_parts() {
        let most = 4;
        let said = say!(
            "Skill {name} can't start above {most}",
            name = name("skills/skills", "Baking"),
            most
        );
        assert_eq!(said, "Skill Baking can't start above 4");
        assert!(said.contains("above 4"));
        let sent = serde_json::to_value(&said).unwrap();
        assert_eq!(
            sent,
            json!({
                "english": "Skill Baking can't start above 4",
                "template": "Skill {name} can't start above {most}",
                "args": {"name": {"name": "Baking", "kind": "skills/skills"}, "most": 4},
            })
        );
        let back: Said = serde_json::from_value(sent).unwrap();
        assert_eq!(back.args(), said.args());
    }

    #[test]
    fn parts_can_be_sentences_lists_and_numbers_and_are_never_read_again() {
        let odd = "{most}";
        let inner = say!("a {odd} thing", odd);
        let all = list([word("Magic").into_arg(), inner.into_arg()], Joint::Or);
        let said = say!("Needs {all}: {rest}", all, rest = decimal(0.5, 2));
        assert_eq!(said, "Needs Magic or a {most} thing: 0.50");
        let back: Said = serde_json::from_value(serde_json::to_value(&said).unwrap()).unwrap();
        assert_eq!(back.args(), said.args());
    }

    #[test]
    fn one_and_many_have_their_own_sentence() {
        let left = |n: i32| say_n!(n, "{n} point left", "{n} points left");
        assert_eq!(
            [left(0), left(1), left(2)],
            ["0 points left", "1 point left", "2 points left"]
        );
        assert_eq!(left(2).one(), "{n} point left");
    }

    #[test]
    fn a_part_can_stand_by_itself() {
        let said = Said::of(names("gear/gears", ["Rope", "Lamp"]));
        assert_eq!((&*said, said.template()), ("Rope, Lamp", "{it}"));
        assert_eq!(Said::of(word_in("vehicle", "Body")), "Body");
        assert_eq!(Said::of(say!("As it is").into_arg()).template(), "As it is");
    }

    #[test]
    fn a_text_without_parts_is_sent_as_it_is() {
        let sent = serde_json::to_value(Said::untranslated("As it is")).unwrap();
        assert_eq!(sent, json!({"english": "As it is"}));
    }
}
