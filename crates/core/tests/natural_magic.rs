//! Magic a character has by nature, without being a magician: Run Faster p. 102 and 141; for SR4,
//! Runner's Companion p. 75-87 and Street Magic p. 24-26. The entries are invented.

use personafix_core::engine::{learning, magic, pools};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
};
use personafix_core::rules::{
    sr4::SR4Rules, sr4_bp::cost_special, sr5::SR5Rules, traits::CharacterRules,
};
use serde_json::{Value, json};

fn rules(edition: Edition) -> &'static dyn CharacterRules {
    match edition {
        Edition::SR4 => &SR4Rules,
        _ => &SR5Rules,
    }
}

/// Raised in priority, everything at its least, with `more` on top. No magic priority.
fn draft(edition: Edition, more: Value) -> CharacterDraft {
    let mut all = json!({
        "name": "Test", "edition": edition, "metatype": "Human",
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "nuyen_spent": 0, "creation_points_spent": 0, "magic_tradition": null,
        "priority_selection": if edition == Edition::SR5 {
            json!({"metatype": "C", "attributes": "A", "magic_or_resonance": "E", "skills": "B",
                "resources": "D"})
        } else {
            Value::Null
        },
    });
    for (key, value) in more.as_object().unwrap() {
        match (key.as_str(), value) {
            ("attributes" | "priority_selection", Value::Object(some)) => {
                for (k, v) in some {
                    all[key][k] = v.clone();
                }
            }
            _ => all[key] = value.clone(),
        }
    }
    serde_json::from_value(all).unwrap()
}

fn quality(name: &str, bonus: Value) -> Value {
    json!({"id": name, "name": name, "quality_type": "Positive", "cost": 5, "source": "",
        "page": "", "improvements": [], "incompatible_with": [], "data": {"bonus": bonus}})
}

/// A being that is Awakened by nature.
fn fey(edition: Edition) -> Value {
    let bonus = match edition {
        Edition::SR4 => json!({"enabletab": {"name": "critter"},
            "addattribute": {"name": "MAG", "min": "1", "max": "6", "aug": "6", "val": "1"}}),
        _ => json!({"enabletab": {"name": "critter"}, "enableattribute": {"name": "MAG"}}),
    };
    quality("Fey", bonus)
}

/// A disease that costs a point of Essence and brings Magic.
fn sick() -> Value {
    quality(
        "Sick",
        json!({"enabletab": {"name": "critter"}, "enableattribute": {"name": "MAG"},
            "essencepenalty": "-1"}),
    )
}

fn limited(max: &str) -> Value {
    quality(
        "Glimpse",
        json!({"addattribute": {"name": "MAG", "min": "1", "max": max, "aug": max, "val": "1"}}),
    )
}

fn ware(ess: &str) -> Value {
    json!({"id": "w", "kind": "cyberware/cyberwares", "name": "Test Ware", "rating": 0,
        "quantity": 1, "equipped": true, "data": {"ess": ess}})
}

fn power(name: &str, bonus: Value) -> Value {
    json!({"id": name, "kind": "critterpowers/powers", "name": name, "rating": 0, "quantity": 1,
        "equipped": true, "data": {"bonus": bonus}})
}

fn computed(d: &CharacterDraft) -> ComputedCharacter {
    let mut c = rules(d.edition).apply_improvements(&d.as_base(), &[]);
    c.pools = pools::of(&c, &[]);
    c.magic = magic::of(&c);
    c.learning = learning::of(&c, &[]);
    c.total_karma_earned = 100;
    c
}

fn magic_of(d: &CharacterDraft) -> Option<u8> {
    computed(d).computed_attributes.magic
}

fn special_spent(d: &CharacterDraft) -> i32 {
    let lines = rules(d.edition).budget(d);
    lines.iter().find(|b| b.key == "special").unwrap().spent as i32
}

fn wrong(d: &CharacterDraft, field: &str) -> bool {
    let errors = rules(d.edition).validate_creation(d);
    errors.iter().any(|e| e.field == field)
}

const BOTH: [Edition; 2] = [Edition::SR4, Edition::SR5];

#[test]
fn a_natural_being_has_magic_and_others_do_not() {
    for edition in BOTH {
        assert_eq!(magic_of(&draft(edition, json!({}))), None);
        let d = draft(edition, json!({"qualities": [fey(edition)]}));
        assert_eq!(magic_of(&d), Some(1), "{edition:?}");
        assert!(!wrong(&d, "attributes.magic"));
        assert!(!wrong(&d, "magic_tradition"));
    }
}

#[test]
fn other_special_attributes_do_not_count() {
    let depth = quality("Program", json!({"enableattribute": {"name": "DEP"}}));
    let d = draft(Edition::SR5, json!({"qualities": [depth]}));
    assert_eq!(magic_of(&d), None);
}

#[test]
fn it_is_raised_with_special_points() {
    let raised = |magic: Value| {
        draft(
            Edition::SR5,
            json!({"qualities": [fey(Edition::SR5)], "attributes": {"magic": magic, "edge": 1}}),
        )
    };
    assert_eq!(special_spent(&raised(json!(null))), 0);
    assert_eq!(special_spent(&raised(json!(1))), 0);
    assert_eq!(special_spent(&raised(json!(3))), 2);
    assert_eq!(magic_of(&raised(json!(3))), Some(3));
    assert!(!wrong(&raised(json!(6)), "attributes.magic"));
    assert!(wrong(&raised(json!(7)), "attributes.magic"));
}

#[test]
fn magic_without_a_reason_is_an_error() {
    let d = draft(Edition::SR5, json!({"attributes": {"magic": 3}}));
    assert!(wrong(&d, "attributes.magic"));
}

#[test]
fn a_magic_priority_replaces_it() {
    let d = draft(
        Edition::SR5,
        json!({"qualities": [fey(Edition::SR5)], "magic_tradition": "Magician",
            "priority_selection": {"magic_or_resonance": "C", "metatype": "E"},
            "attributes": {"magic": 3}}),
    );
    assert_eq!(magic_of(&d), Some(3));
    assert!(!wrong(&d, "attributes.magic"));
    assert_eq!(
        special_spent(&d),
        special_spent(&draft(Edition::SR5, json!({})))
    );
}

#[test]
fn it_rules_out_resonance() {
    let d = draft(
        Edition::SR5,
        json!({"qualities": [fey(Edition::SR5)], "magic_tradition": "Technomancer",
            "priority_selection": {"magic_or_resonance": "C", "metatype": "E"},
            "attributes": {"resonance": 3}}),
    );
    assert!(wrong(&d, "magic_tradition"));
}

#[test]
fn augmentations_take_it_but_the_disease_that_brought_it_does_not() {
    let with = |quality: Value, items: Value, more: Value| {
        draft(
            Edition::SR5,
            json!({"qualities": [quality], "items": items, "attributes": more}),
        )
    };
    let none = || json!({});
    assert_eq!(
        magic_of(&with(fey(Edition::SR5), json!([ware("1")]), none())),
        Some(0)
    );
    assert_eq!(magic_of(&with(sick(), json!([]), none())), Some(1));
    assert_eq!(magic_of(&with(sick(), json!([ware("1")]), none())), Some(0));
    // The most is what Essence is left.
    assert!(!wrong(
        &with(sick(), json!([]), json!({"magic": 5})),
        "attributes.magic"
    ));
    assert!(wrong(
        &with(sick(), json!([]), json!({"magic": 6})),
        "attributes.magic"
    ));
    // One who was a magician before loses a point as for anything else.
    let before = draft(
        Edition::SR5,
        json!({"qualities": [sick()], "magic_tradition": "Magician",
            "priority_selection": {"magic_or_resonance": "C", "metatype": "E"},
            "attributes": {"magic": 3}}),
    );
    assert_eq!(magic_of(&before), Some(2));
}

#[test]
fn it_does_not_make_a_magician() {
    for edition in BOTH {
        let dual = match edition {
            Edition::SR4 => json!(null),
            _ => json!({"unlockskills": [{"$text": "Name", "@name": "Assensing"}]}),
        };
        let can = |more: Value, skill: &str, group: &str| {
            let c = computed(&draft(edition, more));
            learning::unlocked(&c.base, &c.effects, skill, "Magical Active", group)
        };
        let plain = || json!({"qualities": [fey(edition)]});
        let both =
            || json!({"qualities": [fey(edition)], "items": [power("Dual Natured", dual.clone())]});
        assert!(!can(plain(), "Spellcasting", "Sorcery"), "{edition:?}");
        assert!(!can(plain(), "Assensing", ""));
        assert!(!can(both(), "Spellcasting", "Sorcery"));
        assert!(can(both(), "Assensing", ""));
        assert!(
            magic::of(&computed(&draft(edition, plain())))
                .astral
                .is_none()
        );

        let mut graded = plain();
        graded["purchases"] = json!({"initiations": [{}]});
        assert!(wrong(&draft(edition, graded), "initiations"));

        let real = json!({"qualities": [fey(edition)], "magic_tradition": "Magician",
            "attributes": {"magic": 3}, "priority_selection": {"magic_or_resonance": "C"}});
        let mut real = real;
        if edition == Edition::SR4 {
            real["priority_selection"] = Value::Null;
        }
        assert!(can(real.clone(), "Spellcasting", "Sorcery"));
        assert!(magic::of(&computed(&draft(edition, real))).astral.is_some());
    }
}

#[test]
fn in_play_it_is_raised_with_karma() {
    for (edition, karma) in [(Edition::SR4, 10), (Edition::SR5, 10)] {
        let d = draft(edition, json!({"qualities": [fey(edition)]}));
        let before = computed(&d);
        let event = LedgerEvent::AttributeImproved {
            attribute: "magic".to_string(),
            from: 1,
            to: 2,
            karma_cost: karma,
        };
        assert_eq!(learning::check(&before, &event), Ok(()), "{edition:?}");
        let after = project(&d.as_base(), &[event], rules(edition));
        assert_eq!(after.computed_attributes.magic, Some(2));
    }
}

#[test]
fn sr4_says_where_it_starts_and_ends() {
    let glimpse = |magic: Value| {
        draft(
            Edition::SR4,
            json!({"qualities": [limited("1")], "attributes": {"magic": magic}}),
        )
    };
    assert_eq!(magic_of(&glimpse(json!(null))), Some(1));
    assert!(!wrong(&glimpse(json!(1)), "attributes.magic"));
    assert!(wrong(&glimpse(json!(2)), "attributes.magic"));

    let spirit = quality(
        "Free",
        json!({"addattribute": {"name": "MAG", "min": "2", "max": "6", "aug": "6", "val": "2"}}),
    );
    let cost = |magic: Value| {
        let d = draft(
            Edition::SR4,
            json!({"qualities": [spirit.clone()], "attributes": {"magic": magic}}),
        );
        let limits = SR4Rules.racial_limits(&d.metatype).unwrap();
        cost_special(&d, &limits)
    };
    assert_eq!(cost(json!(2)), cost(json!(null)));
    assert_eq!(cost(json!(3)), cost(json!(null)) + 10);
}

#[test]
fn a_recorded_start_is_what_essence_is_lost_from() {
    // A talent that isn't a tradition gave 5 with its priority; the ware costs 4.
    let explorer = quality(
        "Scout",
        json!({"enableattribute": {"name": "MAG"}, "unlockskills": "Explorer"}),
    );
    let d = draft(
        Edition::SR5,
        json!({"qualities": [fey(Edition::SR5), explorer], "items": [ware("4")],
            "purchases": {"special_start": 5}, "attributes": {"magic": 5}}),
    );
    assert_eq!(magic_of(&d), Some(1));
    assert!(!wrong(&d, "attributes.magic"));
}
