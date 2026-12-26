//! Magic of a new character. p. 65-66.

use super::{
    grades, mentors, spells,
    tradition::{PREPARATION, SPIRIT},
};
use crate::model::{character::CharacterDraft, items::OwnedItem, said::Said};
use crate::say;

/// What can't be, and what is left to choose.
#[derive(Debug, Default, PartialEq)]
pub struct Findings {
    /// Where each belongs, and what it is.
    pub errors: Vec<(&'static str, Said)>,
    pub warnings: Vec<(&'static str, Said)>,
}

pub fn check(draft: &CharacterDraft) -> Findings {
    let mut out = Findings {
        errors: super::problems(&draft.as_base()),
        ..Default::default()
    };
    let initiate = grades::at_creation(draft);
    out.errors.extend(initiate.map(|p| ("initiation", p)));
    let made = |i: &OwnedItem| [SPIRIT, PREPARATION].contains(&i.kind.as_str());
    if draft.items.iter().any(made) {
        let problem = say!("Spirits and preparations are made in play");
        out.errors.push(("spirits", problem));
    }
    if mentors::is_missing(&draft.as_base()) {
        out.warnings
            .push(("mentor", say!("Choose a mentor spirit")));
    }
    let start = spells::start(draft);
    let (used, available) = (start.spells.used, start.spells.available);
    if start.spells.is_over() {
        let problem = say!(
            "{used} spells and rituals to start with, of {available}",
            used,
            available
        );
        out.errors.push(("spells", problem));
    }
    if used < start.free {
        let left = start.free - used;
        out.warnings
            .push(("spells", say!("Free spells or rituals left: {left}", left)));
    }
    let share = draft.purchases.power_points.unwrap_or(0);
    if start.most_for_powers < share.into() && super::has_powers(draft.magic_tradition) {
        let most = start.most_for_powers;
        out.errors.push((
            "adept_powers",
            say!(
                "Only {most} power points can be chosen, not {share}",
                most,
                share
            ),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{spells::tests::hum, tradition::tests::belief};
    use super::*;
    use crate::model::{magic::MagicTradition, priority::PriorityLevel};
    use crate::rules::sr6_creation::tests::blank;
    use serde_json::json;

    #[test]
    fn counts_the_spells_of_a_new_magician() {
        let mut draft = blank();
        let level = draft.priority_selection.as_mut().unwrap();
        level.magic_or_resonance = PriorityLevel::C;
        draft.magic_tradition = Some(MagicTradition::Magician);
        draft.attributes.magic = Some(1);
        draft.items = vec![belief(json!({"traditionAttribute": "INT"}))];
        draft.spells = vec![hum("Hum")];
        let found = check(&draft);
        assert!(found.errors.is_empty());
        assert_eq!(found.warnings[0].1, "Free spells or rituals left: 1");
        draft.spells = vec![hum("Hum"), hum("Whistle"), hum("Buzz")];
        let found = check(&draft);
        assert_eq!(
            found.errors[0].1,
            "3 spells and rituals to start with, of 2"
        );
        draft.magic_tradition = Some(MagicTradition::MysticAdept);
        draft.purchases.power_points = Some(2);
        let found = check(&draft).errors.into_iter();
        assert_eq!(found.filter(|e| e.0 == "adept_powers").count(), 1);
    }
}
