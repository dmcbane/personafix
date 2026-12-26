//! What a table's own rules make of prices of magic and Resonance, worked out by hand.

mod house;

use house::{build, item, items, karma_on, points, problems, rules, runner};
use personafix_core::engine::{learning, magic, resonance};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    build::BuildMethod,
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    magic::{ComplexForm, FormOption, GradeStep, MagicTradition},
    rule_table::Rule,
};
use serde_json::json;

/// In play, with karma to spend.
fn play(d: &CharacterDraft) -> ComputedCharacter {
    let mut now = rules(d.edition).apply_improvements(&d.as_base(), &[]);
    now.total_karma_earned = 500;
    now.magic = magic::of(&now);
    now.resonance = resonance::of(&now);
    now.learning = learning::of(&now, &[]);
    now
}

fn awakened(edition: Edition, talent: MagicTradition) -> CharacterDraft {
    let mut d = runner(edition, BuildMethod::Karma);
    d.magic_tradition = Some(talent);
    d.attributes.magic = Some(5);
    d
}

fn technomancer() -> CharacterDraft {
    let mut d = runner(Edition::SR4, BuildMethod::Karma);
    d.magic_tradition = Some(MagicTradition::Technomancer);
    d.attributes.resonance = Some(5);
    d.attributes.logic = 4;
    d
}

fn form(rating: u8, options: &[(&str, u8, u8)]) -> ComplexForm {
    let option = |(name, rating, most): &(&str, u8, u8)| FormOption {
        name: name.to_string(),
        rating: *rating,
        most: *most,
        ..Default::default()
    };
    ComplexForm {
        id: "f".to_string(),
        name: "Spike".to_string(),
        category: "Hacking".to_string(),
        rating,
        options: options.iter().map(option).collect(),
        ..Default::default()
    }
}

fn change(form: ComplexForm, karma_cost: i32) -> LedgerEvent {
    LedgerEvent::FormChanged {
        form: Box::new(form),
        karma_cost,
    }
}

#[test]
fn options_of_complex_forms_are_paid_by_rating() {
    let mut d = technomancer();
    // 2 for the form, 2 + 3 + 4 for raising it, 2 for each rating of the options.
    d.complex_forms = vec![form(4, &[("Sharp", 3, 3), ("Wide", 0, 0)])];
    assert_eq!(karma_on(&d, "complex_forms"), 2 + 9 + 2 * 4);
    build(&mut d).insert(Rule::FormOptionKarma, 5);
    assert_eq!(karma_on(&d, "complex_forms"), 2 + 9 + 5 * 4);
    d.build.as_mut().unwrap().method = BuildMethod::BuildPoints;
    assert_eq!(points(&d, "complex_forms"), 4 + 4);
    build(&mut d).insert(Rule::FormOptionPoints, 3);
    assert_eq!(points(&d, "complex_forms"), 4 + 3 * 4);
}

#[test]
fn a_form_has_room_for_half_its_rating_in_options() {
    let mut d = technomancer();
    d.complex_forms = vec![form(3, &[("Sharp", 1, 3), ("Wide", 0, 0)])];
    let says = |d: &_, text: &str| problems(d).iter().any(|m| m.contains(text));
    assert!(!says(&d, "options"));
    d.complex_forms = vec![form(2, &[("Sharp", 4, 3), ("Wide", 0, 0)])];
    assert!(says(&d, "has 2 options; its rating allows 1"));
    assert!(says(&d, "Sharp can't be above rating 3"));
}

#[test]
fn options_are_added_and_raised_in_play() {
    let mut d = technomancer();
    d.complex_forms = vec![form(3, &[("Sharp", 1, 2)])];
    let now = play(&d);
    let ok = |f, karma| learning::check(&now, &change(f, karma));
    assert_eq!(ok(form(3, &[("Sharp", 2, 2)]), 2), Ok(()));
    assert_eq!(ok(form(3, &[("Sharp", 1, 2), ("Wide", 0, 0)]), 2), Ok(()));
    assert_eq!(ok(form(4, &[("Sharp", 1, 2)]), 4), Ok(()));
    // Too cheap, too high, too many at once, one gone, one too many.
    assert!(ok(form(3, &[("Sharp", 2, 2)]), 1).is_err());
    assert!(ok(form(3, &[("Sharp", 3, 2)]), 2).is_err());
    assert!(ok(form(4, &[("Sharp", 2, 2)]), 2).is_err());
    assert!(ok(form(3, &[("Wide", 0, 0)]), 2).is_err());
    let full = [("Sharp", 1, 2), ("Wide", 0, 0), ("Long", 0, 0)];
    assert!(ok(form(3, &full), 2).is_err());
}

#[test]
fn complex_forms_can_cost_what_spells_do() {
    let mut d = technomancer();
    d.complex_forms = vec![form(4, &[])];
    build(&mut d).insert(Rule::FormsLikeSpells, 1);
    assert_eq!(karma_on(&d, "complex_forms"), 5);
    let now = play(&d);
    assert_eq!(learning::check(&now, &change(form(2, &[]), 0)), Ok(()));
    assert!(learning::check(&now, &change(form(6, &[]), 0)).is_err());
    let another = ComplexForm {
        id: "g".to_string(),
        ..form(3, &[])
    };
    assert_eq!(learning::check(&now, &change(another, 5)), Ok(()));
    d.build.as_mut().unwrap().method = BuildMethod::BuildPoints;
    assert_eq!(points(&d, "complex_forms"), 3);
}

#[test]
fn special_attributes_can_stay_out_of_the_half_for_attributes() {
    let mut d = awakened(Edition::SR4, MagicTradition::Magician);
    // Each of eight from 1 to 5 is 5 x (2 + 3 + 4 + 5) = 70, together 560 more than half of 750.
    let a = &mut d.attributes;
    (a.body, a.agility, a.reaction, a.strength, a.willpower) = (5, 5, 5, 5, 5);
    (a.logic, a.intuition, a.charisma, a.edge) = (1, 1, 1, 2);
    d.build.as_mut().unwrap().points = 750;
    let half = |d: &_| {
        problems(d)
            .iter()
            .any(|m| m.contains("may be spent on them"))
    };
    // 350 for these, and 70 for Magic: 375 is half.
    assert!(half(&d));
    build(&mut d).insert(Rule::SpecialInHalf, 0);
    assert!(!half(&d));
}

#[test]
fn joining_a_magical_group_costs_karma() {
    let mut d = awakened(Edition::SR4, MagicTradition::Magician);
    d.purchases.initiations = vec![GradeStep::default()];
    assert_eq!(karma_on(&d, "initiation"), 13);
    d.purchases.group_member = true;
    assert_eq!(karma_on(&d, "initiation"), 13 + 5);
    build(&mut d).insert(Rule::JoinGroupKarma, 9);
    build(&mut d).insert(Rule::LeaveGroupKarma, 3);
    assert_eq!(karma_on(&d, "initiation"), 13 + 9);

    let change = |d: &_, member, karma_cost| {
        let event = LedgerEvent::GroupMembershipChanged { member, karma_cost };
        learning::check(&play(d), &event)
    };
    assert_eq!(change(&d, false, 3), Ok(()));
    assert!(change(&d, false, 1).is_err());
    assert!(change(&d, true, 9).is_err());
    d.purchases.group_member = false;
    assert_eq!(change(&d, true, 9), Ok(()));
    assert!(change(&d, false, 3).is_err());

    let mut t = technomancer();
    assert_eq!(change(&t, true, 0), Ok(()));
    t.magic_tradition = None;
    t.attributes.resonance = None;
    assert!(change(&t, true, 0).is_err());
}

#[test]
fn magic_can_be_raised_from_what_essence_leaves() {
    let mut d = awakened(Edition::SR4, MagicTradition::Magician);
    let ware = item(
        "cyberware/cyberwares",
        "Plate",
        0,
        json!({"ess": "1.5"}),
        vec![],
    );
    d.items = items(vec![ware]);
    let next = |d: &_| {
        let learning = play(d).learning;
        let magic = learning.attributes.iter().find(|r| r.name == "magic");
        magic.unwrap().karma
    };
    assert_eq!(next(&d), 5 * 6);
    // Two points are lost, so it goes from 3 to 4.
    build(&mut d).insert(Rule::SpecialAfterLoss, 1);
    assert_eq!(next(&d), 5 * 4);
}

#[test]
fn a_mystic_adept_buys_power_points_in_play_only_if_the_table_says_so() {
    let mut d = awakened(Edition::SR5, MagicTradition::MysticAdept);
    d.purchases.power_points = Some(2);
    let buy = |d: &_, points, karma_cost| {
        let event = LedgerEvent::PowerPointsChanged { points, karma_cost };
        learning::check(&play(d), &event)
    };
    assert!(buy(&d, 3, 0).is_err());
    assert!(buy(&d, 3, 5).is_err());
    build(&mut d).insert(Rule::PowerPointsInPlay, 1);
    assert_eq!(buy(&d, 3, 5), Ok(()));
    assert!(buy(&d, 3, 0).is_err());
    assert!(buy(&d, 4, 5).is_err());
    d.purchases.power_points = Some(5);
    assert!(buy(&d, 6, 5).is_err());
    // In SR4 it is only another share of Magic.
    let d = awakened(Edition::SR4, MagicTradition::MysticAdept);
    assert_eq!(buy(&d, 3, 0), Ok(()));
}

#[test]
fn grades_in_play_cost_what_the_table_says() {
    for (edition, talent) in [
        (Edition::SR4, MagicTradition::Magician),
        (Edition::SR5, MagicTradition::Adept),
    ] {
        let mut d = awakened(edition, talent);
        build(&mut d).insert(Rule::GradeKarma, 20);
        build(&mut d).insert(Rule::MetamagicKarma, 8);
        let now = play(&d);
        assert_eq!(now.magic.next_grade[0], 23);
        assert_eq!(now.magic.prices.lesson, 8);
        let grade = |karma_cost| LedgerEvent::Initiated {
            new_grade: 1,
            karma_cost,
            step: GradeStep::default(),
            nuyen: 0,
        };
        assert_eq!(learning::check(&now, &grade(23)), Ok(()));
        assert!(learning::check(&now, &grade(13)).is_err());
    }
}

#[test]
fn drawbacks_can_be_bought_off_for_what_they_gave() {
    let of = |edition, house: &[(Rule, i32)]| {
        let mut d = house::runner(edition, BuildMethod::Karma);
        *build(&mut d) = house.iter().copied().collect();
        d.rules().buying_off()
    };
    assert_eq!(of(Edition::SR5, &[]), 2);
    assert_eq!(of(Edition::SR5, &[(Rule::DoubleBuyOff, 0)]), 1);
    assert_eq!(of(Edition::SR5, &[(Rule::DoubleQualities, 0)]), 2);
    assert_eq!(of(Edition::SR4, &[]), 2);
}

#[test]
fn essence_can_be_rounded_otherwise() {
    let of = |decimals| {
        let mut d = house::runner(Edition::SR5, BuildMethod::Karma);
        let ware = |name| {
            item(
                "cyberware/cyberwares",
                name,
                0,
                json!({"ess": "0.134"}),
                vec![],
            )
        };
        d.items = items(vec![ware("One"), ware("Two")]);
        build(&mut d).insert(Rule::EssenceDecimals, decimals);
        d.essence().essence.0
    };
    assert_eq!([0, 1, 2, 3].map(of), [600, 580, 574, 573]);
}

#[test]
fn technomancers_can_be_taught() {
    let of = |on| {
        let mut d = house::runner(Edition::SR5, BuildMethod::Karma);
        build(&mut d).insert(Rule::TechnomancerSchooling, on);
        let taught = GradeStep {
            schooling: true,
            ..Default::default()
        };
        resonance::grade_karma(d.rules(), 1, taught)
    };
    assert_eq!([0, 1].map(of), [13, 12]);
}
