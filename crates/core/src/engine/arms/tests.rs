//! Worked examples. Character files don't store a weapon's final numbers, so these follow the
//! rules and what Chummer does by hand.

use super::*;
use crate::engine::pools::{Pool, Pools, SkillPool};
use crate::engine::sheet::tests::base;
use crate::model::{character::CharacterBase, skills::Specialization};

fn facts() -> Facts {
    let range = |name: &str, bands: [&str; 5]| {
        let [min, short, medium, long, extreme] = bands;
        let table = json!({
            "min": min, "short": short, "medium": medium, "long": long, "extreme": extreme,
        });
        (name.to_string(), table)
    };
    let types = [("Heavy Pistols", "gun"), ("Assault Rifles", "gun")];
    Facts {
        ranges: HashMap::from([
            range("Heavy Pistols", ["0", "5", "20", "40", "60"]),
            range("Assault Rifles", ["0", "50", "150", "350", "550"]),
            range("Knife", ["0", "STR", "STR*2", "STR*3", "-1"]),
        ]),
        range_modifiers: vec![0, -1, -3, -6],
        weapon_types: types.map(|(c, t)| (c.to_string(), t.to_string())).into(),
        weapons: HashMap::from([(
            UNARMED.to_string(),
            json!({
                "category": "Unarmed", "type": "Melee", "damage": "(STR/2)S", "ap": "-",
                "reach": "0", "accuracy": "Physical",
            }),
        )]),
    }
}

fn item(kind: &str, name: &str, data: Value) -> OwnedItem {
    OwnedItem {
        id: name.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        wireless: true,
        data,
        ..Default::default()
    }
}

fn weapon(name: &str, data: Value) -> OwnedItem {
    item("weapons/weapons", name, data)
}

fn part(name: &str, data: Value) -> OwnedItem {
    item("weapons/accessories", name, data)
}

fn ware(bonus: Value) -> OwnedItem {
    item("cyberware/cyberwares", "ware", json!({ "bonus": bonus }))
}

/// A character with 8 dice in the skills used here.
fn arms(edition: Edition, items: Vec<OwnedItem>) -> Arms {
    of(&character(edition, items), &facts())
}

fn character(edition: Edition, items: Vec<OwnedItem>) -> ComputedCharacter {
    let base = CharacterBase {
        items,
        ..base(edition)
    };
    let mut c = match edition {
        Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
        _ => SR5Rules.apply_improvements(&base, &[]),
    };
    let skills = [
        "Pistols",
        "Automatics",
        "Blades",
        "Unarmed Combat",
        "Throwing Weapons",
    ];
    c.pools = Pools {
        skills: skills
            .map(|name| SkillPool {
                name: name.to_string(),
                attribute: "AGI".to_string(),
                pool: Some(8),
                specializations: vec![Specialization {
                    name: "Semi-Automatics".to_string(),
                    bonus: 2,
                    karma: false,
                    free: false,
                }],
                ..Default::default()
            })
            .into(),
        limits: vec![Pool {
            name: "Physical".to_string(),
            value: 6,
            ..Default::default()
        }],
        ..Default::default()
    };
    c
}

fn first(edition: Edition, items: Vec<OwnedItem>) -> WeaponStats {
    let stats = arms(edition, items).weapons.remove(0);
    assert!(stats.problems.is_empty(), "{:?}", stats.problems);
    stats
}

fn pistol(edition: Edition) -> OwnedItem {
    let mut gun = weapon(
        "Gun",
        json!({
            "category": "Heavy Pistols", "type": "Ranged", "damage": "8P", "ap": "-1",
            "mode": "SA", "rc": "0", "ammo": "15(c)", "conceal": "4", "accuracy": "5",
            "spec": "Semi-Automatics",
        }),
    );
    if edition == Edition::SR4 {
        gun.data["damage"] = json!("5P");
    }
    gun
}

#[test]
fn a_pistol_with_a_smartgun_system() {
    let mut gun = pistol(Edition::SR5);
    gun.children = vec![
        part(
            "Smartgun System, External",
            json!({"accuracy": "2", "conceal": "2"}),
        ),
        part("Laser Sight", json!({"accuracy": "1"})),
    ];
    let stats = first(Edition::SR5, vec![gun.clone()]);
    // Aiming devices don't add up, and without a smartlink there are no more dice.
    assert_eq!((stats.accuracy.as_str(), stats.pool), ("7", Some(10)));
    assert_eq!(stats.specialization, "Semi-Automatics");
    assert_eq!((stats.damage.as_str(), stats.ap.as_str()), ("8P", "-1"));
    // 1, and a third of Strength 3.
    assert_eq!(stats.recoil.unwrap().normal, 2);
    assert_eq!((stats.conceal, stats.ammo.as_str()), (6, "15(c)"));
    assert_eq!(stats.ranges[0].bands, ["0-5", "6-20", "21-40", "41-60"]);

    let link = ware(json!({"smartlink": "2"}));
    let goggles = ware(json!({"smartlink": "1"}));
    let linked = vec![gun.clone(), link.clone(), goggles.clone()];
    assert_eq!(first(Edition::SR5, linked).pool, Some(12));
    gun.children[0].wireless = false;
    assert_eq!(first(Edition::SR5, vec![gun, link, goggles]).pool, Some(10));
}

#[test]
fn sr4_smartlinks_give_two_dice() {
    let mut gun = pistol(Edition::SR4);
    gun.children = vec![part("Smartgun System", json!({}))];
    let link = ware(json!({"smartlink": ""}));
    assert_eq!(first(Edition::SR4, vec![gun.clone()]).pool, Some(10));
    assert_eq!(first(Edition::SR4, vec![gun, link]).pool, Some(12));
}

#[test]
fn loaded_ammunition_changes_the_weapon() {
    let ammo = |id: &str, choice: &str, data: Value| {
        let mut ammo = item("gear/gears", &format!("Ammo: {id}"), data);
        ammo.id = id.to_string();
        ammo.choice = choice.to_string();
        ammo
    };
    let shock = json!({
        "category": "Ammunition", "ammoforweapontype": "gun",
        "weaponbonus": {"apreplace": "-5", "damage": "-2", "damagetype": "S(e)"},
    });
    let arrows = json!({"category": "Ammunition", "ammoforweapontype": "bow"});
    let mut gun = pistol(Edition::SR5);
    let gear = [
        ammo("shock", "Heavy Pistols", shock.clone()),
        ammo("rifle", "Assault Rifles", shock),
        ammo("arrows", "", arrows),
    ];
    let all = |gun: &OwnedItem| [vec![gun.clone()], gear.to_vec()].concat();
    let stats = first(Edition::SR5, all(&gun));
    let fits: Vec<_> = stats.loadable.iter().map(|a| a.id.as_str()).collect();
    assert_eq!((fits, stats.damage.as_str()), (vec!["shock"], "8P"));
    gun.loaded = "shock".to_string();
    let stats = first(Edition::SR5, all(&gun));
    assert_eq!((stats.damage.as_str(), stats.ap.as_str()), ("6S(e)", "-5"));
    assert_eq!(stats.loaded, "shock");
    // It doesn't fit, or was sold.
    gun.loaded = "rifle".to_string();
    assert_eq!(first(Edition::SR5, all(&gun)).loaded, "");

    let replace = json!({
        "category": "Ammunition", "weaponbonus": {"apreplace": "-half", "damagereplace": "6S(e)"},
    });
    let mut gun = pistol(Edition::SR4);
    gun.loaded = "sns".to_string();
    let stats = first(
        Edition::SR4,
        vec![gun, ammo("sns", "Heavy Pistols", replace)],
    );
    assert_eq!(
        (stats.damage.as_str(), stats.ap.as_str()),
        ("6S(e)", "-half")
    );
}

#[test]
fn sr4_flechette_bonuses_are_not_counted_twice() {
    let mut gun = pistol(Edition::SR4);
    gun.data["damage"] = json!("7P(f)");
    gun.data["ap"] = json!("+5");
    gun.loaded = "f".to_string();
    let bonus = json!({"ap": "5", "damage": "2", "damagetype": "P(f)"});
    let data = json!({"category": "Ammunition", "weaponbonus": bonus});
    let stats = first(Edition::SR4, vec![gun, item("gear/gears", "f", data)]);
    assert_eq!((stats.damage.as_str(), stats.ap.as_str()), ("7P(f)", "+5"));
}

#[test]
fn fists_and_what_hardens_them() {
    let fists = |edition, items| {
        let arms = arms(edition, items);
        arms.weapons
            .into_iter()
            .find(|w| w.name == UNARMED)
            .unwrap()
    };
    // Half of Strength 3, rounded up once.
    let plain = fists(Edition::SR4, vec![]);
    assert_eq!((plain.damage.as_str(), plain.ap.as_str()), ("2S", "-"));
    assert_eq!((plain.reach, plain.pool), (Some(0), Some(8)));
    let bones = json!({
        "unarmeddv": "2", "unarmeddvphysical": "", "unarmedap": "-1", "reach": "1",
        "weaponcategorydv": {"name": "Unarmed", "bonus": "1"},
    });
    let hard = fists(Edition::SR4, vec![ware(bones)]);
    assert_eq!((hard.damage.as_str(), hard.ap.as_str()), ("5P", "-1"));
    assert_eq!(hard.reach, Some(1));

    let kick = ware(json!({"unarmedreach": "1"}));
    let mut strike = ware(json!({
        "weaponcategorydv": {"bonus": "1", "selectcategory": {"category": "Unarmed Combat"}},
    }));
    strike.choice = "Unarmed Combat".to_string();
    let stats = fists(Edition::SR5, vec![kick, strike]);
    assert_eq!((stats.reach, stats.damage.as_str()), (Some(1), "3S"));
    assert_eq!(stats.accuracy, "6"); // the Physical limit
}

#[test]
fn an_arms_own_blades_use_its_strength() {
    let blades = json!({
        "category": "Cyberweapon", "cyberware": "True", "type": "Melee", "useskill": "Blades",
        "damage": "({STR}+2)P", "ap": "-2", "reach": "0", "accuracy": "Physical",
    });
    let limb = |weapon: Vec<OwnedItem>| {
        let grown = |name: &str, rating| OwnedItem {
            rating,
            ..item("cyberware/cyberwares", name, json!({}))
        };
        let mut arm = item("cyberware/cyberwares", "Arm", json!({"limbslot": "arm"}));
        arm.children = vec![
            grown("Customized Strength", 6),
            grown("Enhanced Strength", 2),
            grown("Customized Agility", 5),
        ];
        arm.children.extend(weapon);
        arm
    };
    let inside = first(
        Edition::SR5,
        vec![limb(vec![weapon("Spurs", blades.clone())])],
    );
    assert_eq!(inside.damage, "10P");
    // The pool here is made for the average Agility, 4.
    assert_eq!(inside.pool, Some(9));
    // Imported weapons only name the implant.
    let mut beside = blades;
    beside["parentid"] = json!("Arm");
    let beside = first(Edition::SR5, vec![weapon("Spurs", beside), limb(vec![])]);
    assert_eq!(beside.damage, "10P");
}

#[test]
fn natural_weapons_come_from_what_gives_them() {
    let bite = json!({"name": "Bite", "damage": "({STR}+1)P", "ap": "-1", "reach": "-1",
        "accuracy": "Physical", "useskill": "Unarmed Combat"});
    let quality = |data| crate::model::qualities::Quality {
        data: Some(data),
        ..Default::default()
    };
    let mut c = character(
        Edition::SR5,
        vec![ware(json!({"naturalweapon": bite.clone()}))],
    );
    let claws = json!({"naturalweapons": {"naturalweapon": {"name": "Claws"}}});
    c.base.qualities = vec![quality(claws)];
    let find = |c: &ComputedCharacter| of(c, &facts()).weapons;
    let all = find(&c);
    let names: Vec<_> = all.iter().map(|w| w.name.as_str()).collect();
    assert_eq!(names, ["Claws", "Bite", UNARMED]);
    assert_eq!((all[1].damage.as_str(), all[1].reach), ("4P", Some(-1)));
    assert_eq!((all[0].damage.as_str(), all[0].pool), ("3S", Some(8)));
    // An imported one isn't listed again.
    c.base.items.push(weapon("Bite", bite));
    assert_eq!(find(&c).len(), 3);
}

#[test]
fn recoil_counts_the_best_of_each_group() {
    let rifle = json!({
        "category": "Assault Rifles", "type": "Ranged", "damage": "6P", "ap": "-1",
        "mode": "SA/BF/FA", "rc": "1", "ammo": "38(c) or belt", "conceal": "4",
    });
    let mut gun = weapon("Rifle", rifle.clone());
    let rc = |name: &str, rc: &str, group: &str| part(name, json!({"rc": rc, "rcgroup": group}));
    gun.children = vec![
        rc("Gas-Vent 2", "2", "2"),
        rc("Gas-Vent 3", "3", "2"),
        rc("Bipod", "(2)", "3"),
        rc("Shock Pad", "1", ""),
        part("Clip", json!({"ammobonus": "25"})),
        part("Selector", json!({"addmode": "SS"})),
    ];
    let stats = first(Edition::SR4, vec![gun.clone()]);
    let recoil = stats.recoil.unwrap();
    assert_eq!((recoil.normal, recoil.deployed), (5, 7));
    assert_eq!(
        (stats.ammo.as_str(), stats.modes.as_str()),
        ("48(c) or belt", "SS/SA/BF/FA")
    );
    gun.children = vec![rc("Foregrip", "1", "1"), rc("Sling", "1", "1")];
    assert_eq!(
        first(Edition::SR4, vec![gun.clone()])
            .recoil
            .unwrap()
            .normal,
        3
    );
    // Taken off.
    gun.children[0].equipped = false;
    assert_eq!(first(Edition::SR4, vec![gun]).recoil.unwrap().normal, 2);
}

#[test]
fn thrown_weapons_go_as_far_as_strength_takes_them() {
    let knife = json!({
        "category": "Throwing Weapons", "type": "Ranged", "useskill": "Throwing Weapons",
        "range": {"$text": "Knife", "@multiply": "2"}, "damage": "(STR/2)P", "ap": "-",
        "mode": "0", "rc": "0", "ammo": "1", "conceal": "0",
    });
    let power = ware(json!({"throwstr": "4", "throwrange": "2"}));
    let stats = first(Edition::SR4, vec![weapon("Knife", knife), power]);
    assert_eq!(stats.damage, "4P");
    assert_eq!(stats.ranges[0].bands, ["0-10", "11-20", "21-30", ""]);
    assert!(stats.recoil.is_none());
}

#[test]
fn bonuses_for_a_skill_or_one_weapon() {
    let mut focus = ware(json!({"weaponspecificdice": {"$text": "Rating", "@type": "Melee"}}));
    (focus.rating, focus.choice) = (3, "Sword".to_string());
    let skill = ware(json!({"weaponskillaccuracy": {"name": "Blades", "value": "1"}}));
    let part = ware(json!({"weaponaccuracy": {"name": "[contains]Swo", "value": "2"}}));
    let sword = json!({
        "category": "Blades", "type": "Melee", "damage": "({STR}+3)P", "ap": "-2", "reach": "1",
        "accuracy": "5",
    });
    let stats = first(
        Edition::SR5,
        vec![weapon("Sword", sword), focus, skill, part],
    );
    assert_eq!((stats.pool, stats.accuracy.as_str()), (Some(11), "8"));
}

#[test]
fn armor_against_one_kind_of_damage() {
    let jacket = item("armor/armors", "Jacket", json!({"armor": "12"}));
    let mut lined = jacket.clone();
    let lining = json!({"armor": "0", "bonus": {"firearmor": "Rating"}});
    lined.children = vec![OwnedItem {
        rating: 4,
        ..item("armor/mods", "Lining", lining)
    }];
    let skin = ware(json!({"armor": "2", "coldarmor": "1", "firearmor": "1"}));
    let c = character(Edition::SR5, vec![lined, skin]);
    assert_eq!(c.effective_armor, 14);
    let special = of(&c, &facts()).special_armor;
    let special: Vec<_> = special
        .iter()
        .map(|s| (s.against.as_str(), s.rating))
        .collect();
    assert_eq!(special, [("Cold", 15), ("Fire", 19)]);
}

#[test]
fn unknown_things_are_said_and_not_guessed() {
    let odd = json!({"category": "Oddities", "type": "Ranged", "damage": "Grenade", "ap": "-half",
        "rc": "lots", "ammo": "1"});
    let stats = arms(Edition::SR4, vec![weapon("Odd", odd)])
        .weapons
        .remove(0);
    assert_eq!(
        (stats.damage.as_str(), stats.ap.as_str()),
        ("Grenade", "-half")
    );
    assert_eq!((stats.pool, stats.problems.len()), (None, 3));
}

#[test]
fn weapons_from_before_items_offer_no_ammunition() {
    let data = json!({"category": "Ammunition", "ammoforweapontype": "gun"});
    let mut c = character(
        Edition::SR5,
        vec![item("gear/gears", "Ammo: Regular", data)],
    );
    let old = json!({
        "id": "old", "name": "Gun", "category": "Heavy Pistols", "damage": "8P", "ap": "-1",
        "mode": "SA", "recoil_comp": 0, "ammo": "15(c)", "availability": "", "cost": 0,
        "source": "", "page": "",
    });
    c.base.weapons = vec![serde_json::from_value(old).unwrap()];
    // They aren't items, so nothing can change them.
    assert!(of(&c, &facts()).weapons[0].loadable.is_empty());
}

#[test]
fn the_worse_hand_costs_two_dice() {
    // SR4A p. 150, 158; SR5 core p. 178
    for edition in [Edition::SR4, Edition::SR5] {
        let held = |off: &str, more: Vec<OwnedItem>| {
            let mut gun = pistol(edition);
            gun.data["offhand"] = json!(off);
            let mut items = vec![gun];
            items.extend(more);
            let gun = first(edition, items);
            (gun.off_hand, gun.pool)
        };
        let (better, pool) = held("False", vec![]);
        let less = pool.map(|p| p - 2);
        assert_eq!(better, Some(false));
        assert_eq!(held("True", vec![]), (Some(true), less));
        if edition == Edition::SR5 {
            let both = ware(json!({"ambidextrous": ""}));
            assert_eq!(held("True", vec![both]), (None, pool));
        }
    }
    // SR4 has nothing about it in the quality's data.
    let mut gun = pistol(Edition::SR4);
    gun.data["offhand"] = json!("True");
    let mut c = character(Edition::SR4, vec![gun]);
    c.base.qualities = vec![crate::model::qualities::Quality {
        name: "Ambidextrous".to_string(),
        ..Default::default()
    }];
    let found = of(&c, &facts());
    assert_eq!(found.weapons[0].off_hand, None);
}

#[test]
fn it_makes_no_difference_to_what_is_no_weapon_in_hand() {
    let blade = json!({
        "category": "Blades", "type": "Melee", "damage": "4P", "ap": "-", "cyberware": "True",
    });
    let found = first(Edition::SR5, vec![weapon("Built in", blade)]);
    assert_eq!(found.off_hand, None);
}

#[test]
fn half_a_range_is_rounded_up_in_sr4() {
    // Arsenal p. 19
    let mut net = weapon(
        "Net",
        json!({
            "category": "Throwing Weapons", "type": "Ranged", "damage": "0", "ap": "-",
            "range": {"$text": "Knife", "@multiply": "0.5"},
        }),
    );
    net.quantity = 1.0;
    let found = first(Edition::SR4, vec![net]);
    // Strength 3: 3, 6 and 9 meters.
    assert_eq!(found.ranges[0].bands, ["0-2", "3-3", "4-5", ""]);
}

#[test]
fn rifles_under_the_other_name_have_a_range() {
    let mut facts = facts();
    let table = facts.ranges["Assault Rifles"].clone();
    facts.ranges.insert("Sports Rifles".to_string(), table);
    let mut rifle = pistol(Edition::SR4);
    rifle.data["category"] = json!("Sporting Rifles");
    let found = of(&character(Edition::SR4, vec![rifle]), &facts);
    assert_eq!(found.weapons[0].ranges[0].bands[0], "0-50");
}
