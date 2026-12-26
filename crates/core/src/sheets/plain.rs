//! What our sheets say, without how it is laid out, for plugins. The names are those of
//! `docs/own-sheets.md`.

use crate::language::Language;
use std::collections::BTreeMap;

use serde::Serialize;

use super::template::{Fields, lists, stats};
use super::{Block, Options, Subject, about, sections};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plain {
    pub name: String,
    /// Edition, metatype and kind of magic.
    pub about: String,
    pub parts: BTreeMap<String, Part>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Part {
    pub title: String,
    pub numbers: BTreeMap<String, String>,
    pub things: Vec<Fields>,
    pub texts: Vec<String>,
    pub monitors: Vec<Boxes>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Boxes {
    pub label: String,
    pub boxes: u32,
    pub filled: u32,
}

/// Always in English: plugins and own sheets go by it.
pub fn plain(s: &Subject) -> Plain {
    let language = Language::default();
    let s = &Subject {
        language: &language,
        ..*s
    };
    let parts = sections(s, &Options::default()).into_iter().map(|section| {
        let mut part = Part {
            numbers: stats(&section.blocks)
                .map(|s| (s.id.clone(), s.value.clone()))
                .collect(),
            things: lists(&section.blocks).into_iter().flatten().collect(),
            title: section.title,
            ..Default::default()
        };
        for block in section.blocks {
            match block {
                Block::Text { text, .. } => part.texts.push(text),
                Block::Monitor(m) => part.monitors.push(Boxes {
                    label: m.label,
                    boxes: m.boxes,
                    filled: m.filled,
                }),
                _ => {}
            }
        }
        (section.id, part)
    });
    Plain {
        parts: parts.collect(),
        name: s.character.base.name.clone(),
        about: about(s),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Shown;
    use super::*;
    use crate::model::edition::Edition;

    #[test]
    fn it_has_what_the_sheets_say_by_the_names_of_own_sheets() {
        let shown = Shown::new(Edition::SR5);
        let plain = plain(&shown.subject());
        assert_eq!(plain.name, "Testa");
        assert_eq!(plain.parts["attributes"].numbers["body"], "3");
        let baking = &plain.parts["skills"].things[0];
        assert_eq!(
            (baking["skill"].as_str(), baking["dice"].as_str()),
            ("Baking", "5")
        );
        let physical = &plain.parts["monitors"].monitors[0];
        assert!(physical.boxes > 0 && physical.filled <= physical.boxes);
        assert!(!plain.parts.contains_key("spells"));
    }
}
