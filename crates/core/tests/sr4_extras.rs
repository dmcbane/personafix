//! SR4: tests without a skill, armor against the elements, trust funds, regular income and
//! contacts that come with a quality. All entries are invented.

mod house;

use house::rules;
use personafix_core::engine::{arms, people, pools};
use personafix_core::model::{
    build::BuildMethod,
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    qualities::Quality,
};
use serde_json::{Value, json};

fn runner() -> CharacterDraft {
    let mut d = house::runner(Edition::SR4, BuildMethod::BuildPoints);
    d.qualities.clear();
    d.items.clear();
    let a = &mut d.attributes;
    (a.body, a.agility, a.reaction, a.strength) = (5, 3, 4, 2);
    (a.charisma, a.intuition, a.logic, a.willpower) = (1, 3, 2, 6);
    d
}

fn quality(id: &str, bonus: Value) -> Quality {
    Quality {
        id: id.to_string(),
        name: id.to_string(),
        data: Some(json!({ "bonus": bonus })),
        ..Default::default()
    }
}

fn play(d: &CharacterDraft) -> ComputedCharacter {
    let mut now = rules(Edition::SR4).apply_improvements(&d.as_base(), &[]);
    now.pools = pools::of(&now, &[]);
    now.arms = arms::of(&now, &Default::default());
    now.people = people::of(&now, Default::default());
    now
}

fn test(d: &CharacterDraft, name: &str) -> i32 {
    let all = play(d).pools.tests;
    let found = all.iter().find(|t| t.name == name);
    found.unwrap_or_else(|| panic!("no {name}")).value
}

/// SR4A p. 165, 204-210, 252-256: mostly one attribute, where SR5 has two.
#[test]
fn tests_have_the_attributes_of_the_edition() {
    let d = runner();
    for (name, dice) in [
        ("Surprise", 7),
        ("Recover from stun", 11),
        ("Recover from injury", 10),
        ("Resist toxin: inhaled", 5),
        ("Resist disease: contact", 5),
        ("Resist physical addiction", 11),
        ("Resist mental addiction", 8),
        ("Resist direct mana spells", 6),
        ("Resist direct physical spells", 5),
        ("Resist physical illusions", 3),
        ("Resist Decrease Reaction", 4),
    ] {
        assert_eq!(test(&d, name), dice, "{name}");
    }
}

/// Nothing of SR5 and nothing twice.
#[test]
fn only_the_tests_of_the_edition_are_listed() {
    let names = |d: &CharacterDraft| -> Vec<String> {
        play(d).pools.tests.into_iter().map(|t| t.name).collect()
    };
    let mundane = names(&runner());
    let first = [
        "Composure",
        "Judge intentions",
        "Memory",
        "Lift and carry",
        "Defense",
        "Resist damage: ballistic",
        "Resist damage: impact",
        "Surprise",
        "Recover from stun",
        "Recover from injury",
    ];
    assert_eq!(mundane[..first.len()], first);
    assert_eq!(mundane.len(), 35);
    let mut once = mundane.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), mundane.len());
    for of_sr5 in ["fatigue", "radiation", "sound", "addicted", "judged"] {
        assert!(!mundane.iter().any(|t| t.contains(of_sr5)), "{of_sr5}");
    }

    let mut technomancer = runner();
    technomancer.attributes.resonance = Some(4);
    let more: Vec<_> = names(&technomancer);
    let more: Vec<_> = more.iter().filter(|t| !mundane.contains(t)).collect();
    assert_eq!(more, ["Fading"]);
}

#[test]
fn bonuses_add_to_them() {
    let mut d = runner();
    d.qualities = vec![quality(
        "Tough",
        json!({"spellresistance": "2", "surprise": "1", "physicalcmrecovery": "-2",
            "toxininhalationresist": "3"}),
    )];
    assert_eq!(test(&d, "Resist direct physical spells"), 7);
    assert_eq!(test(&d, "Resist Decrease Reaction"), 6);
    assert_eq!(test(&d, "Surprise"), 8);
    assert_eq!(test(&d, "Recover from injury"), 8);
    assert_eq!(test(&d, "Resist toxin: inhaled"), 8);
    assert_eq!(test(&d, "Resist toxin: injected"), 5);
    assert!(play(&d).unapplied.is_empty());
}

fn item(kind: &str, name: &str, rating: i32, data: Value) -> OwnedItem {
    OwnedItem {
        id: name.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        rating: rating as _,
        quantity: 1.0,
        equipped: true,
        data,
        ..Default::default()
    }
}

/// Half the Impact armor, rounded up, and all of the lining (SR4A p. 163-164, 327).
#[test]
fn linings_count_fully_against_their_element() {
    let mut d = runner();
    let mut coat = item("armor/armors", "Coat", 0, json!({"b": "6", "i": "5"}));
    let lining = json!({"b": "0", "i": "0", "bonus": {"firearmor": "Rating"}});
    coat.children = vec![item("armor/mods", "Lining", 4, lining)];
    d.items = vec![coat];
    let shown = |d: &CharacterDraft| -> Vec<(String, i32)> {
        let all = play(d).arms.special_armor.into_iter();
        all.map(|a| (a.against, a.rating)).collect()
    };
    assert_eq!(play(&d).impact_armor, Some(5));
    assert_eq!(shown(&d), [("Fire".to_string(), 3 + 4)]);
    d.items[0].equipped = false;
    assert!(shown(&d).is_empty());
}

#[test]
fn a_trust_fund_pays_for_the_lifestyle() {
    let mut d = runner();
    let home =
        |name: &str, cost: &str| item("lifestyles/lifestyles", name, 0, json!({"cost": cost}));
    d.items = vec![home("Middle", "700"), home("High", "1100")];
    assert_eq!(d.items_price().0, 1_800.0);
    d.qualities = vec![quality("Fund", json!({"trustfund": "1"}))];
    assert_eq!(d.items_price().0, 1_100.0);
    d.qualities = vec![quality("Fund", json!({"trustfund": "3"}))];
    assert_eq!(d.items_price().0, 700.0);
}

#[test]
fn regular_income_adds_up() {
    let mut d = runner();
    assert_eq!(play(&d).people.income, 0);
    d.qualities = vec![
        quality("Fund", json!({"income": "130"})),
        quality("Job", json!({"income": "245"})),
    ];
    assert_eq!(play(&d).people.income, 375);
    assert!(play(&d).unapplied.is_empty());
}

#[test]
fn a_quality_can_bring_a_contact() {
    let bonus = json!({"addcontact":
        {"connection": "5", "forcedloyalty": "2", "free": "", "group": ""}});
    let mut d = runner();
    d.qualities = vec![quality("Member", bonus)];
    let mut contacts = vec![];
    people::contacts::settle(&mut contacts, &d.qualities);
    let one = &contacts[0];
    assert_eq!((one.connection, one.loyalty), (5, 2));
    assert!(one.free && one.group);
    assert!(play(&d).unapplied.is_empty());
}
