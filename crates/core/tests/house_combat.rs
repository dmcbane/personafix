//! What a table decides about weapons and armor.

mod house;

use house::{item, items, rules};
use personafix_core::engine::{arms, fit, magic};
use personafix_core::ledger::events::ItemChange;
use personafix_core::model::said::{Joint, list};
use personafix_core::model::{
    build::BuildMethod, character::CharacterBase, edition::Edition, rule_table::Rule,
};
use serde_json::{Value, json};

fn someone(edition: Edition, own: Vec<Value>, house: &[(Rule, i32)]) -> CharacterBase {
    let mut draft = house::runner(edition, BuildMethod::Karma);
    draft.items = items(own);
    *house::build(&mut draft) = house.iter().copied().collect();
    draft.as_base()
}

fn weapon(base: &CharacterBase) -> arms::WeaponStats {
    let now = rules(base.edition).apply_improvements(base, &[]);
    arms::of(&now, &Default::default()).weapons.remove(0)
}

fn gun(parts: Vec<Value>) -> Value {
    let data = json!({"category": "Assault Rifles", "type": "Ranged", "damage": "6P", "ap": "-1",
                      "mode": "SA", "rc": "0", "ammo": "38(c)"});
    item("weapons/weapons", "Rifle", 0, data, parts)
}

fn vent(name: &str, rc: &str) -> Value {
    let data = json!({"rc": rc, "rcgroup": "2"});
    item("weapons/accessories", name, 0, data, vec![])
}

#[test]
fn recoil_parts_of_a_kind_can_add_up() {
    for (edition, body) in [(Edition::SR4, 0), (Edition::SR5, 2)] {
        let own = || vec![gun(vec![vent("Vent 2", "2"), vent("Vent 3", "3")])];
        let normal = |house: &[_]| {
            weapon(&someone(edition, own(), house))
                .recoil
                .unwrap()
                .normal
        };
        assert_eq!(normal(&[]), 3 + body);
        assert_eq!(normal(&[(Rule::RecoilGroups, 0)]), 5 + body);
    }
}

#[test]
fn weapons_can_be_deadlier() {
    for edition in [Edition::SR4, Edition::SR5] {
        let damage = |house: &[_]| weapon(&someone(edition, vec![gun(vec![])], house)).damage;
        assert_eq!(damage(&[]), "6P");
        assert_eq!(damage(&[(Rule::MoreDamage, 2)]), "8P");
    }
}

#[test]
fn unarmed_bonuses_can_count_for_weapons() {
    let bonus = json!({"bonus": {"unarmeddv": "2"}});
    let own = || {
        let gloves = json!({"category": "Unarmed", "type": "Melee", "damage": "3P", "ap": "-",
                            "reach": "0", "useskill": "Unarmed Combat"});
        vec![
            item("weapons/weapons", "Gloves", 0, gloves, vec![]),
            item("cyberware/cyberwares", "Bones", 0, bonus.clone(), vec![]),
        ]
    };
    let damage = |house: &[_]| weapon(&someone(Edition::SR5, own(), house)).damage;
    assert_eq!(damage(&[]), "3P");
    assert_eq!(damage(&[(Rule::UnarmedForWeapons, 1)]), "5P");
}

#[test]
fn armor_over_armor_can_count_beyond_strength() {
    let own = || {
        let plate = |armor: &str| json!({"armor": armor, "category": "Armor"});
        vec![
            item("armor/armors", "Coat", 0, plate("9"), vec![]),
            item("armor/armors", "Shield", 0, plate("+6"), vec![]),
        ]
    };
    let armor = |house: &[_]| {
        let base = someone(Edition::SR5, own(), house);
        rules(Edition::SR5)
            .apply_improvements(&base, &[])
            .effective_armor
    };
    assert_eq!(armor(&[]), 12);
    assert_eq!(armor(&[(Rule::AddedPastStrength, 1)]), 15);
}

#[test]
fn damaged_armor_protects_less() {
    let armor = |edition, by: [i32; 2], house: &[_]| {
        let coat = match edition {
            Edition::SR4 => json!({"b": "8", "i": "6", "category": "Armor"}),
            _ => json!({"armor": "9", "category": "Armor"}),
        };
        let coat = item("armor/armors", "Coat", 0, coat, vec![]);
        let mut base = someone(edition, vec![coat], house);
        let change = ItemChange {
            damage: Some(by),
            ..Default::default()
        };
        change.apply(&mut base.items[0]);
        let now = rules(edition).apply_improvements(&base, &[]);
        (now.effective_armor, now.impact_armor)
    };
    let on = [(Rule::ArmorWears, 1)];
    assert_eq!(armor(Edition::SR5, [2, 0], &on).0, 7);
    // Files keep the damage while the table doesn't use it.
    assert_eq!(armor(Edition::SR5, [2, 0], &[]).0, 9);
    assert_eq!(armor(Edition::SR5, [99, 0], &on).0, 0);
    assert_eq!(armor(Edition::SR4, [3, 1], &on), (5, Some(5)));
}

#[test]
fn sr4_armor_can_run_out_of_room() {
    let filled = |capacity: &str, parts: Vec<Value>| {
        let coat = json!({"b": "5", "i": "3", "armorcapacity": capacity, "category": "Armor"});
        vec![item("armor/armors", "Coat", 0, coat, parts)]
    };
    let part = |rating| {
        let data = json!({"armorcapacity": "[3]"});
        item("armor/mods", "Lining", rating, data, vec![])
    };
    let told = |own: Vec<Value>, house: &[_]| {
        let base = someone(Edition::SR4, own, house);
        list(fit::problems(&base.items, base.rules()), Joint::Space).to_string()
    };
    // Half as much again as the better rating, at least 6; each part takes its rating or 1.
    let plain = |parts| filled("0", parts);
    let room = [(Rule::ArmorRoom, 1)];
    assert_eq!(told(plain(vec![part(6), part(6)]), &[]), "");
    assert_eq!(told(plain(vec![part(6), part(0), part(1)]), &room), "");
    let full = told(plain(vec![part(6), part(0), part(2)]), &room);
    assert!(
        full.contains("capacity 8") && full.contains("take 9"),
        "{full}"
    );
    // Suits say how much they take.
    let suit = [(Rule::SuitRoom, 1)];
    let parts = || vec![part(1), part(1), part(1)];
    assert_eq!(told(filled("8", parts()), &room), "");
    let full = told(filled("8", parts()), &suit);
    assert!(full.contains("take 9"), "{full}");
    assert_eq!(told(filled("9", parts()), &suit), "");
}

#[test]
fn astral_initiative_has_its_own_dice() {
    let astral = |edition, magic, house: &[_]| {
        let mut base = someone(edition, vec![], house);
        base.attributes.magic = magic;
        let now = rules(edition).apply_improvements(&base, &[]);
        let astral = magic::of(&now).astral;
        astral.map(|a| (a.score, a.dice))
    };
    assert_eq!(astral(Edition::SR5, Some(3), &[]), Some((6, 3)));
    assert_eq!(astral(Edition::SR4, Some(3), &[]), Some((6, 3)));
    assert_eq!(astral(Edition::SR5, None, &[]), None);
    let house = [(Rule::AstralDice, 6)];
    assert_eq!(astral(Edition::SR5, Some(3), &house), Some((6, 5)));
    let house = [(Rule::AstralDice, 6), (Rule::AstralDiceMost, 7)];
    assert_eq!(astral(Edition::SR5, Some(3), &house), Some((6, 6)));
}
