//! The two forms of SR5 shapeshifters: Run Faster p. 102-103. The numbers are invented.

use personafix_core::engine::{learning, two_forms};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::CharacterDraft,
    edition::Edition,
};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

/// Metahuman: everything 1 to 6. Animal: Body 3 to 5, Reaction 2 to 7, Charisma 1 to 3.
fn draft(more: Value) -> CharacterDraft {
    let r = |least: u8, most: u8| json!([least, most]);
    let mut limits = json!({"metatype": "Shapeshifter: Test", "edition": "SR5",
        "metavariant": "Human", "category": "Shapeshifter", "edge": r(1, 5)});
    for name in two_forms::NAMES {
        limits[name] = r(1, 6);
    }
    limits["animal"] = json!({"limits": [
        r(3, 5),
        r(1, 6),
        r(2, 7),
        r(1, 6),
        r(1, 6),
        r(1, 6),
        r(1, 6),
        r(1, 3)
    ]});
    let mut all = json!({
        "name": "Test", "edition": "SR5", "metatype": "Shapeshifter: Test",
        "racial_limits": limits, "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 1, "reaction": 4, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 2, "charisma": 1, "edge": 1, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "nuyen_spent": 0, "creation_points_spent": 0,
        "priority_selection": {"metatype": "C", "attributes": "A", "magic_or_resonance": "E",
            "skills": "B", "resources": "D"},
    });
    for (key, value) in more.as_object().unwrap() {
        match key.as_str() {
            "attributes" => {
                for (k, v) in value.as_object().unwrap() {
                    all[key][k] = v.clone();
                }
            }
            _ => all[key] = value.clone(),
        }
    }
    serde_json::from_value(all).unwrap()
}

#[test]
fn points_count_for_both_forms() {
    let now = SR5Rules.apply_improvements(&draft(json!({})).as_base(), &[]);
    assert_eq!(now.computed_attributes.body, 3);
    let animal = now.animal.unwrap();
    // As far above the least: Body 3 + 2, Reaction 2 + 3, Intuition 1 + 1.
    assert_eq!(animal.natural, [5, 1, 5, 1, 1, 1, 2, 1]);
    assert_eq!(animal.limits[0], (3, 5));
    assert_eq!(now.initiative, 6);
    assert_eq!(animal.initiative, 7);
    // 8 and half of Body, rounded up.
    assert_eq!(now.physical_condition_monitor, 10);
    assert_eq!(animal.physical_condition_monitor, 11);
    // (2 Strength + Body + Reaction) / 3.
    assert_eq!(animal.physical_limit, 4);
}

#[test]
fn augmentations_help_both() {
    let muscle = json!({"id": "m", "kind": "bioware/biowares", "name": "Test Muscle", "rating": 0,
        "quantity": 1, "equipped": true,
        "data": {"ess": "0", "bonus": {"specificattribute": {"name": "BOD", "val": "2"}}}});
    let now = SR5Rules.apply_improvements(&draft(json!({"items": [muscle]})).as_base(), &[]);
    assert_eq!(now.computed_attributes.body, 5);
    let animal = now.animal.unwrap();
    assert_eq!((animal.attributes[0], animal.natural[0]), (7, 5));
}

#[test]
fn others_have_one_form() {
    let mut d = draft(json!({}));
    d.racial_limits.as_mut().unwrap().animal = None;
    assert_eq!(SR5Rules.apply_improvements(&d.as_base(), &[]).animal, None);
}

#[test]
fn the_animals_limits_count_in_creation() {
    let wrong = |attributes: Value| {
        let errors = SR5Rules.validate_creation(&draft(json!({"attributes": attributes})));
        errors
            .iter()
            .any(|e| e.message.to_string().contains("Animal form"))
    };
    assert!(!wrong(json!({})));
    assert!(wrong(json!({"body": 4})));
    assert!(!wrong(json!({"charisma": 3})));
    assert!(wrong(json!({"charisma": 4})));
}

/// Body 3 is the animal's maximum. Agility 6 is the maximum of both.
#[test]
fn only_one_can_start_at_the_animals_maximum() {
    let wrong = |attributes: Value| {
        let errors = SR5Rules.validate_creation(&draft(json!({"attributes": attributes})));
        errors.iter().any(|e| e.field == "attributes")
    };
    assert!(!wrong(json!({})));
    assert!(!wrong(json!({"body": 2, "agility": 6})));
    assert!(wrong(json!({"agility": 6})));
}

#[test]
fn karma_pays_for_the_animal() {
    let mut build = BuildSettings::standard(Edition::SR5);
    build.method = BuildMethod::Karma;
    let spent = |reaction: u8| {
        let mut d = draft(json!({"attributes": {"body": 1, "intuition": 1, "reaction": reaction}}));
        (d.build, d.priority_selection) = (Some(build.clone()), None);
        let lines = SR5Rules.budget(&d);
        lines.iter().find(|b| b.key == "attributes").unwrap().spent
    };
    // From 2 to 3 for the animal, not from 1 to 2.
    assert_eq!(spent(1), 0);
    assert_eq!(spent(2), 15);
}

/// Charisma 3 of the animal, where the metahuman has 2.
#[test]
fn free_contacts_come_from_the_animal() {
    let mut d = draft(json!({"attributes": {"charisma": 2}}));
    d.racial_limits
        .as_mut()
        .unwrap()
        .animal
        .as_mut()
        .unwrap()
        .limits[7] = (2, 6);
    let lines = SR5Rules.budget(&d);
    let contacts = lines.iter().find(|b| b.key == "contacts").unwrap();
    assert_eq!(contacts.available, Some(9));
}

#[test]
fn in_play_each_is_raised_by_itself() {
    let base = draft(json!({})).as_base();
    let raise = |attribute: &str, from: u8, karma_cost: i32| LedgerEvent::AttributeImproved {
        attribute: attribute.to_string(),
        from,
        to: from + 1,
        karma_cost,
    };
    let earned = LedgerEvent::KarmaReceived {
        amount: 100,
        reason: String::new(),
        run_id: None,
    };
    let mut before = project(&base, std::slice::from_ref(&earned), &SR5Rules);
    before.learning = learning::of(&before, &[]);
    let animal = raise("animal_agility", 1, 10);
    assert_eq!(learning::check(&before, &animal), Ok(()));
    // The animal is at its highest already.
    assert!(learning::check(&before, &raise("animal_body", 5, 30)).is_err());

    let after = project(&base, &[earned.clone(), animal], &SR5Rules);
    assert_eq!(after.computed_attributes.agility, 1);
    assert_eq!(after.animal.unwrap().natural[1], 2);

    let after = project(&base, &[earned, raise("reaction", 4, 25)], &SR5Rules);
    assert_eq!(after.computed_attributes.reaction, 5);
    assert_eq!(after.animal.unwrap().natural[2], 5);
}
