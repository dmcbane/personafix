//! What a table's own rules change for new SR5 characters and for some of their talents, with the
//! numbers worked out by hand.

mod house;

use house::{build, item, items, karma_on, points, problems, rules, runner};
use personafix_core::engine::{
    learning, magic,
    pools::{self, SkillFacts},
};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    build::BuildMethod,
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    magic::{GradeStep, MagicTradition},
    qualities::{Quality, QualityType},
    rule_table::Rule,
};
use serde_json::{Value, json};

fn priority() -> CharacterDraft {
    runner(Edition::SR5, BuildMethod::Priority)
}

fn compute(d: &CharacterDraft) -> ComputedCharacter {
    let mut now = rules(d.edition).apply_improvements(&d.as_base(), &[]);
    now.total_karma_earned = 500;
    now.magic = magic::of(&now);
    now.learning = learning::of(&now, &[]);
    now
}

fn quality(bonus: Value) -> Quality {
    Quality {
        name: "Test".to_string(),
        data: Some(json!({ "bonus": bonus })),
        ..Default::default()
    }
}

fn enemy(connection: u8, loyalty: u8) -> Value {
    json!({"id": "e", "name": "Eve", "connection": connection, "loyalty": loyalty,
           "archetype": "", "notes": "", "enemy": true})
}

#[test]
fn points_can_pay_the_last_levels_of_an_attribute() {
    let mut d = priority();
    // From 1 to 5: two levels with karma.
    d.attributes.body = 5;
    d.purchases.attribute_karma = [("body".to_string(), 2)].into();
    assert_eq!(karma_on(&d, "attributes"), 5 * (4 + 5));
    let used = points(&d, "attributes");
    build(&mut d).insert(Rule::PointsOnTop, 1);
    assert_eq!(karma_on(&d, "attributes"), 5 * (2 + 3));
    assert_eq!(points(&d, "attributes"), used);
}

#[test]
fn bonuses_can_count_for_free_points() {
    let mut d = priority();
    let raise = |name: &str| json!({"name": name, "val": "2"});
    let all = ["CHA", "INT", "LOG"].map(raise).to_vec();
    d.qualities = vec![quality(json!({ "specificattribute": all }))];
    let available = |d: &CharacterDraft, key: &str| {
        let all = rules(d.edition).budget(d);
        all.iter().find(|b| b.key == key).unwrap().available
    };
    assert_eq!(available(&d, "contacts"), Some(3 * 3));
    assert_eq!(available(&d, "knowledge"), Some(2 * 6));
    build(&mut d).insert(Rule::ContactsWithBonuses, 1);
    build(&mut d).insert(Rule::KnowledgeWithBonuses, 1);
    assert_eq!(available(&d, "contacts"), Some(3 * 5));
    assert_eq!(available(&d, "knowledge"), Some(2 * 10));
}

#[test]
fn enemies_give_karma_if_the_table_has_them() {
    let mut d = priority();
    d.contacts = serde_json::from_value(json!([enemy(3, 2)])).unwrap();
    let before = karma_on(&d, "enemies");
    build(&mut d).insert(Rule::Enemies, 1);
    assert_eq!(karma_on(&d, "enemies"), before - 5);
    build(&mut d).insert(Rule::EnemyKarma, 3);
    assert_eq!(karma_on(&d, "enemies"), before - 15);
    // They are no contacts to pay for.
    assert_eq!(points(&d, "contacts"), 0);
    assert_eq!(points(&d, "qualities.negative"), 15);
    build(&mut d).insert(Rule::EnemiesInLimit, 0);
    assert_eq!(points(&d, "qualities.negative"), 0);
    build(&mut d).remove(&Rule::EnemiesInLimit);
    d.qualities = vec![Quality {
        quality_type: QualityType::Negative,
        cost: -20,
        ..quality(json!({}))
    }];
    assert_eq!(points(&d, "qualities.negative"), 35);
    // What is beyond 25 can count for nothing.
    let gained = karma_on(&d, "enemies");
    build(&mut d).insert(Rule::NothingBeyondLimit, 1);
    assert_eq!(karma_on(&d, "enemies"), gained + 10);
}

#[test]
fn attributes_start_at_nothing_unless_the_table_lets_them_go_below() {
    let mut d = priority();
    // From a minimum of 1 down to -2, and 4 bought.
    d.qualities = vec![quality(
        json!({"specificattribute": {"name": "BOD", "min": "-3"}}),
    )];
    d.attributes.body = 5;
    assert_eq!(compute(&d).computed_attributes.body, 4);
    build(&mut d).insert(Rule::MinimumBelowNothing, 1);
    assert_eq!(compute(&d).computed_attributes.body, 2);
}

/// Someone with priority C, which gives a mystic adept Magic 3.
fn mystic() -> CharacterDraft {
    let mut d = priority();
    d.magic_tradition = Some(MagicTradition::MysticAdept);
    let chosen = d.priority_selection.as_mut().unwrap();
    chosen.magic_or_resonance = serde_json::from_value(json!("C")).unwrap();
    d.attributes.magic = Some(3);
    d
}

#[test]
fn a_mystic_adept_can_have_a_second_magic() {
    let mut d = mystic();
    d.purchases.power_points = Some(2);
    let bought = karma_on(&d, "power_points");
    let special = points(&d, "special");
    build(&mut d).insert(Rule::SecondMagic, 1);
    // Points no longer cost 5 karma each; it starts at 3 as the other does.
    assert_eq!(karma_on(&d, "power_points"), bought - 10);
    let have = |d: &_| compute(d).magic.power_points.unwrap().available;
    assert_eq!(have(&d), 300);
    d.purchases.power_points = Some(5);
    assert_eq!(have(&d), 500);
    assert_eq!(points(&d, "special"), special + 2);
    d.purchases.attribute_karma = [("adept_magic".to_string(), 1)].into();
    assert_eq!(points(&d, "special"), special + 1);
    assert_eq!(karma_on(&d, "attributes"), bought - 10 + 5 * 5);
    // Lost Essence takes from both.
    let ware = item(
        "cyberware/cyberwares",
        "Plate",
        0,
        json!({"ess": "1.5"}),
        vec![],
    );
    d.items = items(vec![ware]);
    assert_eq!(have(&d), 300);
    d.purchases.power_points = Some(7);
    let above = |d: &_| {
        problems(d)
            .iter()
            .any(|m| m == "Magic for powers can't be above 6")
    };
    assert!(above(&d));
    d.purchases.initiations = vec![GradeStep::default()];
    assert!(!above(&d));

    let mut d = mystic();
    d.purchases.power_points = Some(4);
    build(&mut d).insert(Rule::SecondMagic, 1);
    let event = |points, karma_cost| LedgerEvent::PowerPointsChanged { points, karma_cost };
    assert_eq!(learning::check(&compute(&d), &event(5, 25)), Ok(()));
    assert!(learning::check(&compute(&d), &event(5, 5)).is_err());
}

#[test]
fn martial_arts_can_give_their_specializations() {
    let mut d = priority();
    let bonus = json!({"addskillspecializationoption": {"skill": "Blades", "spec": "Fencing"}});
    let art = item(
        "martialarts/martialarts",
        "Fencing",
        1,
        json!({ "bonus": bonus }),
        vec![],
    );
    d.items = items(vec![art]);
    let facts = [SkillFacts {
        name: "Blades".to_string(),
        attribute: "AGI".to_string(),
        defaults: true,
        ..Default::default()
    }];
    let known = |d: &CharacterDraft| {
        let pools = pools::of(&compute(d), &facts);
        let blades = pools.skills.into_iter().find(|s| s.name == "Blades");
        let all = blades.unwrap().specializations.into_iter();
        all.map(|s| (s.name, s.bonus)).collect::<Vec<_>>()
    };
    d.skills = serde_json::from_value(json!([
        {"id": "b", "name": "Blades", "linked_attribute": "AGI", "rating": 2, "group": null,
         "specializations": []}
    ]))
    .unwrap();
    assert_eq!(known(&d), []);
    build(&mut d).insert(Rule::ArtSpecializations, 1);
    assert_eq!(known(&d), [("Fencing".to_string(), 2)]);
    d.skills.clear();
    assert_eq!(known(&d), []);
}

#[test]
fn a_cyberadept_wins_back_resonance_unless_the_table_says_no() {
    let mut d = priority();
    d.magic_tradition = Some(MagicTradition::Technomancer);
    d.attributes.resonance = Some(5);
    d.purchases.submersions = vec![GradeStep::default()];
    d.qualities = vec![quality(json!({"cyberadeptdaemon": ""}))];
    let ware = item(
        "cyberware/cyberwares",
        "Plate",
        0,
        json!({"ess": "1.5"}),
        vec![],
    );
    d.items = items(vec![ware]);
    let resonance = |d: &_| compute(d).computed_attributes.resonance;
    let with = resonance(&d).unwrap();
    build(&mut d).insert(Rule::CyberadeptRecovers, 0);
    assert_eq!(resonance(&d), Some(with - 1));
}
