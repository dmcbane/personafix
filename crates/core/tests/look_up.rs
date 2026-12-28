//! Bonuses that only the books' words had: fear, goods of one's own contact, a skill rolled with an
//! attribute as it was born, and lines that say what to look up. The entries are invented.

use personafix_core::engine::{market, people, pools};
use personafix_core::model::{
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

fn draft(edition: &str, bonus: Value) -> CharacterDraft {
    let quality = json!({"id": "q", "name": "Odd", "quality_type": "Positive", "cost": 5,
        "source": "XX", "page": "1", "improvements": [], "incompatible_with": [], "choice": "Boats",
        "data": {"name": "Odd", "bonus": bonus}});
    serde_json::from_value(json!({
        "name": "Test", "edition": edition, "metatype": "Human",
        "attributes": {
            "body": 5, "agility": 3, "reaction": 3, "strength": 3, "willpower": 4, "logic": 2,
            "intuition": 3, "charisma": 2, "edge": 2, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [{"id": "s", "name": "Intimidation", "linked_attribute": "CHA", "group": null,
            "rating": 3, "specializations": []}],
        "skill_groups": [], "qualities": [quality], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
        "items": [{"id": "i", "kind": "cyberware/cyberwares", "name": "Plates", "equipped": true,
            "data": {"name": "Plates", "bonus": {"specificattribute": {"name": "BOD", "val": "2"}}}}],
    }))
    .unwrap()
}

fn made(edition: &str, bonus: Value) -> ComputedCharacter {
    compute(&draft(edition, bonus))
}

fn compute(d: &CharacterDraft) -> ComputedCharacter {
    let rules: &dyn CharacterRules = match d.edition {
        Edition::SR4 => &SR4Rules,
        _ => &SR5Rules,
    };
    let mut c = rules.apply_improvements(&d.as_base(), &[]);
    c.pools = pools::of(&c, &[]);
    c
}

fn test(c: &ComputedCharacter, name: &str) -> i32 {
    c.pools.tests.iter().find(|t| t.name == name).unwrap().value
}

/// SR4A p. 295, SR5 p. 397 and 141
#[test]
fn fear_has_a_test() {
    let brave = json!({"fearresist": "3"});
    assert_eq!(test(&made("SR4", brave.clone()), "Resist fear"), 4 + 3);
    assert_eq!(test(&made("SR5", brave.clone()), "Resist fear"), 4 + 2 + 3);
    let firm = made("SR5", json!({"intimidationresist": "1"}));
    assert_eq!(test(&firm, "Resist Intimidation"), 2 + 4 + 1);
    // SR4 rolls the skill against it.
    assert!(
        !made("SR4", brave)
            .pools
            .tests
            .iter()
            .any(|t| t.name == "Resist Intimidation")
    );
}

/// The Way of the Samurai p. 10
#[test]
fn a_skill_can_use_an_attribute_without_its_implants() {
    for (bonus, more) in [
        (json!({"skill": "Intimidation", "attribute": "BOD"}), 5),
        (
            json!({"skill": "Intimidation", "attribute": "BOD", "unaugmented": "yes"}),
            3,
        ),
    ] {
        for edition in ["SR4", "SR5"] {
            let c = made(edition, json!({"rollwith": bonus.clone()}));
            assert!(c.unapplied.is_empty(), "{:?}", c.unapplied);
            let skill = c
                .pools
                .skills
                .iter()
                .find(|s| s.name == "Intimidation")
                .unwrap();
            assert_eq!(skill.pool, Some(3 + 2));
            assert_eq!(skill.situational[0].value, more, "{edition} {bonus}");
        }
    }
}

/// The Way of the Samurai p. 10
#[test]
fn a_contact_sells_one_kind_of_goods_for_less() {
    let d = draft("SR4", json!({"contactdiscount": "weapons"}));
    let from = |kind: &str| market::dealers(&d, kind, "", "").len();
    assert_eq!(["weapons/weapons", "weapons/accessories"].map(from), [1, 1]);
    assert_eq!(
        ["armor/armors", "vehicles/vehicles", "gear/gears"].map(from),
        [0, 0, 0]
    );
    // Rounds and grenades are gear by its lists.
    assert_eq!(market::dealers(&d, "gear/gears", "Ammunition", "").len(), 1);
    let d = draft("SR4", json!({"contactdiscount": "vehicles"}));
    assert_eq!(market::dealers(&d, "vehicles/mods", "", "").len(), 1);
    let odd = made("SR4", json!({"contactdiscount": "fish"}));
    assert_eq!(odd.unapplied.len(), 1);
}

#[test]
fn what_has_no_number_is_said() {
    for edition in ["SR4", "SR5"] {
        let c = made(edition, json!({"lookup": ["Runs on water", "Never sinks"]}));
        assert!(c.unapplied.is_empty(), "{:?}", c.unapplied);
        let said: Vec<_> = c
            .pools
            .look_up
            .iter()
            .map(|l| (l.from.as_str(), l.choice.as_str(), l.what.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                ("Odd", "Boats", "Runs on water"),
                ("Odd", "Boats", "Never sinks")
            ]
        );
    }
}

/// Run Faster p. 146-147 and 151, Runner's Companion p. 97-98
#[test]
fn fame_raises_wages_and_nothing_else() {
    for edition in ["SR4", "SR5"] {
        let income = |all: &[Value]| {
            let mut d = draft(edition, json!({}));
            for (i, bonus) in all.iter().enumerate() {
                let mut q = d.qualities[0].clone();
                q.id = i.to_string();
                q.data = Some(json!({"bonus": bonus}));
                d.qualities.push(q);
            }
            let c = compute(&d);
            assert!(c.unapplied.is_empty(), "{:?}", c.unapplied);
            people::of(&c, Default::default()).income
        };
        let job = json!({"income": {"$text": "70", "@job": "yes"}});
        let fund = json!({"income": "11"});
        let known = json!({"wages": "3"});
        assert_eq!(income(std::slice::from_ref(&known)), 0);
        assert_eq!(income(&[job.clone(), fund.clone()]), 81);
        assert_eq!(income(&[job, known, fund]), 221);
    }
}

/// Two of the same name keep what the player wrote for each.
#[test]
fn each_line_has_its_own_choice() {
    let mut d = draft("SR4", json!({"lookup": "Runs on water"}));
    let mut other = d.qualities[0].clone();
    (other.id, other.choice) = ("other".to_string(), "Skates".to_string());
    d.qualities.push(other);
    let c = compute(&d);
    let choices: Vec<_> = c.pools.look_up.iter().map(|l| l.choice.as_str()).collect();
    assert_eq!(choices, ["Boats", "Skates"]);
}
