//! The languages of the app, for what is made in Rust: character sheets.

use std::sync::OnceLock;

use icu_collator::{Collator, options::CollatorOptions};
use icu_locale_core::Locale;
use personafix_core::language::{Language, Names, Words};

use crate::error::AppError;

include!(concat!(env!("OUT_DIR"), "/words.rs"));

/// The made-up language that shows which texts can be translated.
pub const MARKED: &str = "x-marked";

pub fn language(code: &str, names: Names) -> Result<Language, AppError> {
    match code {
        "" | "en" => return Ok(Language::default()),
        MARKED => return Ok(Language::marked()),
        _ => {}
    }
    let words = WORDS.iter().find(|(language, _)| *language == code);
    let words: Words = match words {
        Some((_, words)) => serde_json::from_str(words)
            .map_err(|e| AppError::validation(format!("The texts for {code}: {e}")))?,
        // One that only has names for the game data so far.
        None => Words::new(),
    };
    let unknown = |e: &dyn std::fmt::Display| AppError::validation(format!("{code}: {e}"));
    let locale: Locale = code.parse().map_err(|e| unknown(&e))?;
    let order =
        Collator::try_new(locale.into(), CollatorOptions::default()).map_err(|e| unknown(&e))?;
    let order = Box::new(move |a: &str, b: &str| order.compare(a, b));
    Ok(Language::new(code, words, names, order))
}

/// Which texts of our own there are, for a [`Language::recorder`]. German has all of them.
pub fn known() -> Result<Words, AppError> {
    static KNOWN: OnceLock<Words> = OnceLock::new();
    if let Some(known) = KNOWN.get() {
        return Ok(known.clone());
    }
    let german = WORDS.iter().find(|(code, _)| *code == "de");
    let (_, words) = german.ok_or_else(|| AppError::not_found("language", "de"))?;
    let words = serde_json::from_str(words)?;
    Ok(KNOWN.get_or_init(|| words).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_can_be_used_and_sorts_its_own_way() {
        for (code, _) in WORDS {
            assert_eq!(language(code, Names::new()).unwrap().code(), *code);
        }
        let de = language("de", Names::new()).unwrap();
        assert!(de.order("Ähre", "Baum").is_lt());
        let en = language("en", Names::new()).unwrap();
        assert!(en.is_english() && en.order("Ähre", "Baum").is_gt());
        assert!(language("not a language", Names::new()).is_err());
    }
}
