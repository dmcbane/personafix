//! The two forms of SR5 shapeshifters: Run Faster p. 102-103. The numbers are invented.

use personafix_core::engine::{arms, learning, movement, pools, two_forms};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::{CharacterBase, CharacterDraft},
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

/// What the game data marks for one form does nothing in the other; the rest works in both.
#[test]
fn some_things_belong_to_one_form() {
    let quality = |name: &str, choice: &str, armor: &str| {
        json!({"id": name, "name": name, "quality_type": "Positive", "cost": 0, "source": "XX",
            "page": "1", "improvements": [], "incompatible_with": [], "choice": choice,
            "data": {"name": name, "addweapon": format!("{name} weapon"),
                "bonus": {"armor": armor}}})
    };
    let mut d = draft(json!({"qualities": [
        quality("Horns", "Shapeshifter Form Only", "1"),
        quality("Hat", "Red; Metahuman Form Only", "20"),
        quality("Hide", "", "300"),
    ]}));
    let weapon = |name: &str| json!({"name": name, "damage": "({STR})P", "type": "Melee"});
    d.racial_limits.as_mut().unwrap().bonus = Some(json!({"naturalweapon": [
        weapon("Bite (Test Form)"), weapon("Claws"), weapon("Talons (Test Form)")
    ]}));
    let base = d.as_base();
    let seen = |base: &CharacterBase| {
        let now = SR5Rules.apply_improvements(base, &[]);
        let own = arms::of(&now, &Default::default()).weapons;
        let own: Vec<String> = own.into_iter().map(|w| w.name).collect();
        let mut named = arms::needed(&now);
        named.retain(|n| n.ends_with(" weapon"));
        (now.effective_armor, own, named)
    };
    let (armor, own, named) = seen(&base);
    assert_eq!(armor, 320);
    assert!(
        own.contains(&"Claws".into()) && own.contains(&"Talons".into()),
        "{own:?}"
    );
    assert!(!own.iter().any(|n| n.starts_with("Bite")), "{own:?}");
    assert_eq!(named, ["Hat weapon", "Hide weapon"]);

    let (armor, own, named) = seen(&two_forms::as_animal(&base).unwrap());
    assert_eq!(armor, 301);
    for name in ["Bite (Test Form)", "Claws", "Talons (Test Form)"] {
        assert!(own.contains(&name.to_string()), "{own:?}");
    }
    assert_eq!(named, ["Horns weapon", "Hide weapon"]);

    // Saved before there were two forms: everything counts, as it did.
    let mut old = base.clone();
    old.racial_limits.as_mut().unwrap().animal = None;
    let (armor, own, named) = seen(&old);
    assert_eq!((armor, named.len()), (321, 3));
    assert!(own.contains(&"Bite (Test Form)".to_string()));
}

/// Everything is worked out for both, and damage is the same whatever the form.
#[test]
fn the_animal_is_whole() {
    let base = draft(json!({})).as_base();
    let hurt = LedgerEvent::ConditionChanged {
        now: Box::new(serde_json::from_value(json!({"physical": 4, "animal": true})).unwrap()),
    };
    let now = project(&base, &[hurt], &SR5Rules);
    assert!(now.condition.animal);
    let animal = now.as_animal.unwrap();
    assert_eq!(animal.condition, now.condition);
    assert_eq!(animal.computed_attributes.body, 5);
    assert_eq!(animal.physical_condition_monitor, 11);
    assert!(animal.as_animal.is_none());
    let resists = |c| {
        let tests = pools::of(c, &[]).tests;
        tests
            .iter()
            .find(|t| t.name == "Resist damage")
            .unwrap()
            .value
    };
    // Body.
    let human = SR5Rules.apply_improvements(&base, &[]);
    assert_eq!((resists(&human), resists(&animal)), (3, 5));
}

/// Files of Chummer have the weapons of the body among what was bought.
#[test]
fn bodily_weapons_of_files_follow_the_form() {
    let item = |name: &str| {
        json!({"id": name, "kind": "weapons/weapons", "name": name, "rating": 0, "quantity": 1,
            "equipped": true, "data": {"type": "Melee", "damage": "({STR})P"}})
    };
    let mut d = draft(json!({"items": [
        item("Bite (Test Form)"), item("Talons (Test Form)"), item("Knife")
    ]}));
    d.racial_limits.as_mut().unwrap().bonus = Some(json!({"naturalweapon": [
        {"name": "Bite (Test Form)", "damage": "({STR})P"},
        {"name": "Talons (Test Form)", "damage": "({STR})P"},
    ]}));
    let names = |base: &CharacterBase| {
        let now = SR5Rules.apply_improvements(base, &[]);
        let all = arms::of(&now, &Default::default()).weapons.into_iter();
        let all = all.map(|w| w.name).filter(|n| n != "Unarmed Attack");
        all.collect::<Vec<_>>()
    };
    let base = d.as_base();
    let talons = "Talons (Test Form)";
    assert_eq!(names(&base), [talons, "Knife"]);
    let animal = two_forms::as_animal(&base).unwrap();
    assert_eq!(names(&animal), ["Bite (Test Form)", talons, "Knife"]);

    // The same in lists of both forms, whether the weapons are among its things or not.
    let mut made = base.clone();
    made.items.retain(|i| i.name == "Knife");
    for (base, metahuman) in [(base, [talons, "Knife"]), (made, ["Knife", "Talons"])] {
        let mut now = SR5Rules.apply_improvements(&base, &[]);
        let mut animal = *now.as_animal.take().unwrap();
        animal.arms = arms::of(&animal, &Default::default());
        now.arms = arms::of(&now, &Default::default());
        let now = two_forms::joined(now, Some(animal));
        let names = |all: &[arms::WeaponStats]| {
            let all = all.iter().map(|w| w.name.clone());
            all.filter(|n| n != "Unarmed Attack").collect::<Vec<_>>()
        };
        let own = &now.animal.as_ref().unwrap().weapons;
        assert_eq!(names(own), ["Bite (Test Form)", talons]);
        let every = names(&two_forms::every_weapon(&now));
        assert_eq!(every[..2], metahuman);
        assert_eq!(every[2..], ["Bite (Test Form)"]);
    }
}

#[test]
fn each_form_moves_its_own_way() {
    let base = draft(json!({})).as_base();
    let ways = |human: &str| {
        let mut c = SR5Rules.apply_improvements(&base, &[]);
        let line = |form: &str, walk| movement::Movement {
            form: form.to_string(),
            walk,
            ..Default::default()
        };
        c.movement = vec![line("Animal form", 1.0), line(human, 2.0)];
        let mut animal = *c.as_animal.take().unwrap();
        animal.movement = vec![line("Animal form", 3.0), line(human, 4.0)];
        let c = two_forms::joined(c, Some(animal));
        let walks = |all: &[movement::Movement]| all.iter().map(|m| m.walk).collect::<Vec<_>>();
        (walks(&c.movement), walks(&c.as_animal.unwrap().movement))
    };
    assert_eq!(ways("Metahuman form"), (vec![3.0, 2.0], vec![3.0]));
}
