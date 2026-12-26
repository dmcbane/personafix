//! What still counts when a critter is made: it is taken as the game data has it, and nothing is
//! paid for.

use crate::engine::{critter, fit};
use crate::model::said::{Said, name, word};
use crate::model::{
    attributes::RacialLimits,
    character::CharacterDraft,
    validation::{ValidationError, ValidationSeverity},
};
use crate::say;

pub fn is_one(draft: &CharacterDraft) -> bool {
    let limits = draft.racial_limits.as_ref();
    limits.is_some_and(|l| l.critter.is_some())
}

/// None: it isn't a critter.
pub fn problems(draft: &CharacterDraft) -> Option<Vec<ValidationError>> {
    let limits = draft.racial_limits.as_ref()?;
    let critter = limits.critter.as_ref()?;
    let error = |field: &str, message: Said| ValidationError {
        severity: ValidationSeverity::Error,
        field: field.to_string(),
        message,
    };
    let mut out = vec![];
    let a = &draft.attributes;
    let RacialLimits {
        body,
        agility,
        reaction,
        strength,
        willpower,
        logic,
        intuition,
        charisma,
        edge,
        ..
    } = limits;
    let none = (0, 0);
    for (attribute, value, (min, max)) in [
        ("body", a.body, *body),
        ("agility", a.agility, *agility),
        ("reaction", a.reaction, *reaction),
        ("strength", a.strength, *strength),
        ("willpower", a.willpower, *willpower),
        ("logic", a.logic, *logic),
        ("intuition", a.intuition, *intuition),
        ("charisma", a.charisma, *charisma),
        ("edge", a.edge, *edge),
        ("magic", a.magic.unwrap_or(0), critter.magic.unwrap_or(none)),
        (
            "resonance",
            a.resonance.unwrap_or(0),
            critter.resonance.unwrap_or(none),
        ),
    ] {
        if !(min..=max).contains(&value) {
            out.push(error(
                &format!("attributes.{attribute}"),
                say!(
                    "{name} is {value}; a {metatype} has {min} to {max}",
                    name = word(attribute),
                    value,
                    metatype = name("metatypes/metatypes", limits.metatype.name()),
                    min,
                    max
                ),
            ));
        }
    }
    for problem in draft.gear_account().problems {
        out.push(error("nuyen", say!("No price for {problem}", problem)));
    }
    for problem in fit::problems(&draft.items, draft.edition) {
        out.push(error("items", problem));
    }
    for message in critter::creation_problems(draft) {
        out.push(error("critter", message));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use crate::engine::sheet::tests::base;
    use crate::model::{critter::Critter, edition::Edition};
    use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};

    #[test]
    fn a_critter_pays_for_nothing_but_keeps_to_its_attributes() {
        for (edition, rules) in [
            (Edition::SR4, &SR4Rules as &dyn CharacterRules),
            (Edition::SR5, &SR5Rules),
        ] {
            let mut draft = base(edition).as_draft();
            let mut limits = rules.racial_limits(&draft.metatype).unwrap();
            (limits.body, draft.attributes.body) = ((8, 14), 12);
            // Two attributes at the most, no Logic, and Essence that isn't 6.
            (limits.strength, draft.attributes.strength) = ((14, 14), 14);
            (limits.logic, draft.attributes.logic) = ((0, 0), 0);
            draft.attributes.essence = 0;
            draft.attributes.magic = Some(9);
            limits.critter = Some(Critter {
                magic: Some((6, 9)),
                ..Default::default()
            });
            draft.racial_limits = Some(limits);
            assert!(rules.validate_creation(&draft).is_empty());
            assert!(rules.budget(&draft).is_empty());
            let now = rules.apply_improvements(&draft.as_base(), &[]);
            assert_eq!(now.computed_attributes.logic, 0);
            draft.attributes.body = 15;
            draft.attributes.magic = Some(10);
            assert_eq!(rules.validate_creation(&draft).len(), 2);
        }
    }
}
