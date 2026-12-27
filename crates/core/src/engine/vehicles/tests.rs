//! Saved files hold only a vehicle's own numbers, not what its mods make of them, so these are
//! worked by hand from the rules.

use std::collections::HashMap;

use serde_json::json;

use super::*;
use crate::engine::effects::{Effect, EffectKind};
use crate::engine::fit;
use crate::engine::pools::SkillPool;
use crate::engine::sheet::tests::base;
use crate::model::build::BuildSettings;
use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};

fn item(kind: &str, name: &str, rating: i32, data: Value) -> OwnedItem {
    OwnedItem {
        id: format!("{name}-{rating}"),
        name: name.to_string(),
        kind: kind.to_string(),
        rating,
        equipped: true,
        data,
        ..Default::default()
    }
}

fn a_mod(name: &str, rating: i32, category: &str, slots: &str, bonus: Value) -> OwnedItem {
    let data = json!({"category": category, "slots": slots, "bonus": bonus});
    item("vehicles/mods", name, rating, data)
}

fn with(mut holder: OwnedItem, parts: Vec<OwnedItem>) -> OwnedItem {
    holder.children.extend(parts);
    holder
}

fn car() -> OwnedItem {
    let data = json!({"category": "Cars", "handling": "4/3", "speed": "3", "accel": "2",
        "body": "11", "armor": "6", "pilot": "1", "sensor": "2", "seats": "5"});
    item(VEHICLE, "Car", 0, data)
}

fn drone() -> OwnedItem {
    let data = json!({"category": "Drones: Medium", "handling": "4", "speed": "3", "accel": "1",
        "body": "4", "armor": "4", "pilot": "3", "sensor": "3", "seats": "0"});
    item(VEHICLE, "Drone", 0, data)
}

fn sr4_car() -> OwnedItem {
    let data = json!({"category": "Cars", "handling": "1", "speed": "120", "accel": "15/30",
        "body": "10", "armor": "6", "pilot": "2", "sensor": "1", "devicerating": "3"});
    item(VEHICLE, "Old car", 0, data)
}

fn now(vehicle: &OwnedItem, edition: Edition) -> Stats {
    let (stats, problems) = stats(vehicle, edition, None);
    assert_eq!(problems, Vec::<String>::new());
    stats
}

#[test]
fn sr5_mods_change_the_vehicle() {
    let own = now(&car(), Edition::SR5);
    assert_eq!(
        (
            own.handling,
            own.offroad_handling,
            own.speed,
            own.offroad_speed
        ),
        (4, 3, 3, 3)
    );
    assert_eq!(own.device_rating, 1, "its Pilot");
    let both = |v: &str| json!({"handling": v, "offroadhandling": v});
    let v = with(
        car(),
        vec![
            a_mod(
                "Handling Enhancement",
                2,
                "Powertrain",
                "4",
                both("+Rating"),
            ),
            a_mod("Armor", 9, "Protection", "18", json!({"armor": "+Rating"})),
            a_mod("Pilot", 3, "Powertrain", "1", json!({"pilot": "Rating"})),
            a_mod("Seating", 0, "Body", "1", json!({"seats": "+Seats * 0.5"})),
        ],
    );
    let s = now(&v, Edition::SR5);
    assert_eq!((s.handling, s.offroad_handling), (6, 5));
    assert_eq!((s.armor, s.pilot, s.device_rating), (15, 3, 3));
    assert_eq!(s.seats, 8, "5 and half of it, rounded up");
}

#[test]
fn mods_left_out_or_sold_with_it_change_nothing() {
    let m = || a_mod("Seating", 0, "Body", "1", json!({"seats": "+1"}));
    let v = with(
        car(),
        vec![
            OwnedItem {
                equipped: false,
                ..m()
            },
            OwnedItem {
                included: true,
                ..m()
            },
        ],
    );
    assert_eq!(now(&v, Edition::SR5).seats, 5);
    assert_eq!(slots(&v, Edition::SR5).unwrap()[3].used, 0);
}

#[test]
fn a_formula_that_cant_be_read_is_reported() {
    let v = with(
        car(),
        vec![a_mod("Odd", 0, "Body", "1", json!({"seats": "+Nonsense"}))],
    );
    let (_, problems) = stats(&v, Edition::SR5, None);
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn drone_upgrades_replace_and_heavy_armor_slows() {
    let v = with(
        drone(),
        vec![
            a_mod(
                "Handling (Drone)",
                6,
                "Handling",
                "1",
                json!({"handling": "Rating"}),
            ),
            // 22 against three times a Body of 4: 10 over, so 3 off the speed and 1 off the acceleration.
            a_mod(
                "Armor (Drone)",
                22,
                "Armor",
                "1",
                json!({"armor": "Rating"}),
            ),
        ],
    );
    // The table lets drones have any armor.
    let mut build = BuildSettings::standard(Edition::SR5);
    build.house.rules.insert(Rule::DroneArmor, 0);
    let rules = Rules {
        edition: Edition::SR5,
        build: Some(&build),
    };
    let (s, _) = stats(&v, rules, None);
    assert_eq!((s.handling, s.speed, s.accel, s.armor), (3, 0, 0, 22));
    assert_eq!(now(&v, Edition::SR5).armor, 8);
}

#[test]
fn sr5_slots_are_per_category() {
    let v = with(
        car(),
        vec![
            a_mod(
                "Handling Enhancement",
                1,
                "Powertrain",
                "Rating * 4",
                json!({}),
            ),
            a_mod(
                "Armor",
                3,
                "Protection",
                "Rating * 2",
                json!({"armor": "+Rating"}),
            ),
            with(
                item(MOUNT, "Heavy", 0, json!({"category": "Size", "slots": "4"})),
                vec![
                    item(
                        MOUNT,
                        "Turret",
                        0,
                        json!({"category": "Flexibility", "slots": "2"}),
                    ),
                    item(
                        MOUNT,
                        "Remote",
                        0,
                        json!({"category": "Control", "slots": "2"}),
                    ),
                ],
            ),
        ],
    );
    let all = slots(&v, Edition::SR5).unwrap();
    let used: Vec<_> = all
        .iter()
        .map(|s| (s.name.as_str(), s.used, s.total))
        .collect();
    assert_eq!(
        used[..3],
        [
            ("Powertrain", 4, 11),
            ("Protection", 6, 11),
            ("Weapons", 8, 11)
        ]
    );
    assert!(fit::problems(std::slice::from_ref(&v), Edition::SR5).is_empty());
    let v = with(
        v,
        vec![a_mod(
            "More armor",
            3,
            "Protection",
            "Rating * 2",
            json!({}),
        )],
    );
    let problems = fit::problems(&[v], Edition::SR5);
    assert_eq!(
        problems,
        ["Car has 11 Protection slots, but its mods take 12"]
    );
}

#[test]
fn drone_slots_grow_with_one_downgrade() {
    let slot = "(Rating - Handling - 1) * number(Rating - Handling - 1 >= 0)";
    let down = |name: &str| {
        let data = json!({"category": "Speed", "slots": "-1", "downgrade": ""});
        item("vehicles/mods", name, 0, data)
    };
    let v = with(
        drone(),
        vec![
            a_mod(
                "Handling (Drone)",
                7,
                "Handling",
                slot,
                json!({"handling": "Rating"}),
            ),
            down("Speed Downgrade"),
            down("Sensor Downgrade"),
        ],
    );
    let all = slots(&v, Edition::SR5).unwrap();
    assert_eq!((all[0].used, all[0].total), (2, 5));
    let v = with(v, vec![a_mod("Fragile", 0, "Body", "-1", json!({}))]);
    assert_eq!(slots(&v, Edition::SR5).unwrap()[0].total, 6);
}

#[test]
fn sr4_mods_change_shares_of_the_vehicle() {
    let v = with(
        sr4_car(),
        vec![
            a_mod(
                "Engine Customization",
                0,
                "",
                "1",
                json!({"speed": ".2", "accel": ".2"}),
            ),
            a_mod(
                "Turbocharger",
                2,
                "",
                "Rating",
                json!({"accel": "+(Rating * 5)/+(Rating * 10)"}),
            ),
            a_mod("Rigger", 0, "", "1", json!({"handling": "1"})),
        ],
    );
    let s = now(&v, Edition::SR4);
    assert_eq!(
        (s.handling, s.speed, s.accel, s.offroad_accel),
        (2, 144, 28, 56)
    );
    let all = slots(&v, Edition::SR4).unwrap();
    assert_eq!((all[0].used, all[0].total), (4, 10));
}

#[test]
fn sr4_armor_replaces_the_old_and_slows() {
    let armor = |rating| a_mod("Armor, Normal", rating, "", "1", json!({"armor": "Rating"}));
    let s = now(&with(sr4_car(), vec![armor(9)]), Edition::SR4);
    assert_eq!((s.armor, s.speed), (9, 120), "not above its Body");
    let s = now(&with(sr4_car(), vec![armor(25)]), Edition::SR4);
    assert_eq!(
        (s.armor, s.speed, s.accel, s.offroad_accel),
        (20, 96, 12, 24),
        "at most twice its Body"
    );
}

#[test]
fn a_mount_holds_one_weapon_of_the_right_size() {
    let gun = |name: &str, category: &str| {
        item(
            "weapons/weapons",
            name,
            0,
            json!({"name": name, "category": category, "type": "Ranged"}),
        )
    };
    let data = json!({"category": "Size", "slots": "1", "weaponcategories": "Holdouts,Light Pistols",
        "allowedweapons": "Big One"});
    let mount = || item(MOUNT, "Light", 0, data.clone());
    let problems = |guns| fit::problems(&[with(car(), vec![with(mount(), guns)])], Edition::SR5);
    assert!(problems(vec![gun("Pistol", "Light Pistols")]).is_empty());
    assert!(problems(vec![gun("Big One", "Assault Cannons")]).is_empty());
    assert_eq!(
        problems(vec![gun("Rifle", "Assault Rifles")]),
        ["Rifle doesn't fit in Light"]
    );
    let two = vec![
        gun("Pistol", "Light Pistols"),
        gun("Pistol", "Light Pistols"),
    ];
    assert_eq!(problems(two), ["Light holds one weapon, not 2"]);
}

fn owner(edition: Edition, items: Vec<OwnedItem>) -> ComputedCharacter {
    let mut c = base(edition);
    c.items = items;
    let mut c = match edition {
        Edition::SR4 => SR4Rules.apply_improvements(&c, &[]),
        _ => SR5Rules.apply_improvements(&c, &[]),
    };
    c.computed_attributes.reaction = 5;
    c.computed_attributes.intuition = 4;
    c.computed_attributes.agility = 3;
    c.computed_attributes.logic = 6;
    c
}

fn pool<'a>(pools: &'a [VehiclePool], name: &str) -> &'a VehiclePool {
    pools
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no {name} in {pools:?}"))
}

#[test]
fn drones_act_with_their_pilot_and_software() {
    let soft = |name: &str, rating, choice: &str| OwnedItem {
        choice: choice.to_string(),
        ..item("gear/gears", name, rating, json!({"category": "Autosofts"}))
    };
    let gun = item(
        "weapons/weapons",
        "Ares Alpha",
        0,
        json!({"category": "Assault Rifles", "type": "Ranged", "damage": "11P", "ap": "-2", "accuracy": "5"}),
    );
    let v = with(
        drone(),
        vec![
            with(
                item(MOUNT, "Standard (Drone)", 0, json!({"category": "Size"})),
                vec![gun],
            ),
            soft("[Model] Evasion Autosoft", 3, "Drone"),
            soft("[Weapon] Targeting Autosoft", 4, "Ares Alpha"),
        ],
    );
    let all = sheets(&owner(Edition::SR5, vec![v]));
    let v = &all[0];
    let defense = pool(&v.pools, "Defense, by itself");
    assert_eq!((defense.dice, &*defense.limit), (Some(6), "Handling 4"));
    assert_eq!(
        pool(&v.pools, "Sneak, by itself").dice,
        Some(2),
        "Pilot less 1"
    );
    assert_eq!(pool(&v.pools, "Resist damage").dice, Some(8));
    assert_eq!((v.condition_monitor, v.matrix_monitor), (8, Some(10)));
    let gun = &v.weapons[0];
    assert_eq!(
        (gun.damage.as_str(), gun.mount.as_str()),
        ("11P", "Standard (Drone)")
    );
    let shot = pool(&gun.pools, "By itself");
    assert_eq!((shot.dice, &*shot.limit), (Some(7), "Accuracy 5"));
}

#[test]
fn weapons_count_what_is_on_them_and_the_vehicle() {
    let part = |name: &str, more: Value| item("weapons/accessories", name, 0, more);
    let gun = json!({"category": "Assault Rifles", "type": "Ranged", "damage": "11P", "ap": "-2",
        "accuracy": "5", "ammo": "30(c)", "mode": "SA/BF", "rc": "1"});
    let mut gun = with(
        item("weapons/weapons", "Rifle", 0, gun),
        vec![
            part("Smartgun System", json!({"accuracy": "2"})),
            part("Grip", json!({"rc": "1"})),
        ],
    );
    let mut rounds = item(
        "gear/gears",
        "Ammo: APDS",
        0,
        json!({
        "category": "Ammunition", "ammoforweapontype": "gun", "weaponbonus": {"ap": "-4"}}),
    );
    rounds.id = "apds".to_string();
    rounds.choice = "Assault Rifles".to_string();
    gun.loaded = "apds".to_string();
    let blade = json!({"category": "Blades", "type": "Melee", "damage": "({STR}+3)P", "ap": "-3",
        "accuracy": "Physical", "reach": "1"});
    let blade = item("weapons/weapons", "Blade", 0, blade);
    let mut c = owner(Edition::SR5, vec![with(drone(), vec![rounds, gun, blade])]);
    // The character's own strength and tricks have nothing to do with it.
    c.computed_attributes.strength = 9;
    c.effects = vec![Effect::new(EffectKind::Reach, "", 3.0)];
    let types = HashMap::from([("Assault Rifles".to_string(), "gun".to_string())]);
    let facts = Facts {
        weapon_types: types,
        ..Default::default()
    };
    let v = of(&c, &facts).remove(0);
    let gun = &v.weapons[0];
    assert_eq!((gun.damage.as_str(), gun.ap.as_str()), ("11P", "-6"));
    assert_eq!(gun.numbers.parts, ["Smartgun System", "Grip"]);
    assert_eq!(pool(&gun.pools, "By itself").limit, "Accuracy 7");
    let blade = &v.weapons[1];
    assert_eq!(blade.damage, format!("{}P", v.stats.body + 3));
    assert_eq!(blade.numbers.accuracy, v.stats.handling.to_string());
    assert_eq!(blade.numbers.reach, Some(1));
}

#[test]
fn a_console_shares_its_software() {
    let soft = item(
        "gear/gears",
        "Clearsight Autosoft",
        5,
        json!({"category": "Autosofts"}),
    );
    let console = item(
        "gear/gears",
        "Console",
        0,
        json!({"category": "Rigger Command Consoles"}),
    );
    let all = sheets(&owner(
        Edition::SR5,
        vec![drone(), with(console, vec![soft])],
    ));
    assert_eq!(pool(&all[0].pools, "Notice, by itself").dice, Some(8));
}

#[test]
fn sr5_p267_a_drone_with_its_own_software_has_none_from_the_console() {
    let soft =
        |name: &str, rating| item("gear/gears", name, rating, json!({"category": "Autosofts"}));
    let desk = json!({"category": "Rigger Command Consoles", "devicerating": "4"});
    let console = with(
        item("gear/gears", "Console", 0, desk),
        vec![soft("Clearsight Autosoft", 5)],
    );
    let own = with(drone(), vec![soft("[Model] Evasion Autosoft", 2)]);
    let mut c = owner(Edition::SR5, vec![own, console]);
    let notice = |c: &ComputedCharacter| pool(&sheets(c)[0].pools, "Notice, by itself").dice;
    assert_eq!(notice(&c), Some(2));
    // What it doesn't run doesn't count.
    c.base.items[0].children[0].equipped = false;
    assert_eq!(notice(&c), Some(8));
    assert_eq!(sheets(&c)[0].console, "Console-0");
    let sharing = &mut c.condition.sr5_matrix.sharing;
    sharing.insert("Console-0".to_string(), 1);
    assert_eq!(sheets(&c)[0].noise_reduction, Some(3));
    let slaved = &mut c.condition.sr5_matrix.slaved;
    slaved.insert("Drone-0".to_string(), String::new());
    assert_eq!((notice(&c), sheets(&c)[0].console.as_str()), (Some(2), ""));
}

#[test]
fn sr5_p270_and_sr4a_p245_drones_have_an_initiative() {
    let initiative = |edition, vehicle| {
        let found = sheets(&owner(edition, vec![vehicle]));
        found[0].initiative.as_ref().map(|i| (i.score, i.dice))
    };
    assert_eq!(initiative(Edition::SR5, drone()), Some((6, 4)));
    // Pilot 2 and Response 3, with two more passes.
    assert_eq!(initiative(Edition::SR4, sr4_car()), Some((5, 3)));
    let mut plain = car();
    plain.data["pilot"] = json!("0");
    assert_eq!(initiative(Edition::SR5, plain), None);
}

#[test]
fn sr5_p231_noise_is_for_what_is_done_from_afar() {
    let skill = |name: &str| SkillPool {
        name: name.to_string(),
        attribute: "REA".to_string(),
        rating: 4,
        pool: Some(9),
        ..Default::default()
    };
    let by = |vehicle: OwnedItem, name: &str| {
        let mut c = owner(Edition::SR5, vec![vehicle]);
        c.pools.skills = vec![skill("Pilot Ground Craft")];
        let found = pool(&sheets(&c)[0].pools, name).clone();
        (found.by, found.defense)
    };
    assert_eq!(by(car(), "Pilot Ground Craft"), (By::Driver, false));
    assert_eq!(by(drone(), "Pilot Ground Craft"), (By::Remote, false));
    assert_eq!(by(drone(), "Defense, steered"), (By::Driver, true));
    assert_eq!(by(drone(), "Notice, by itself"), (By::Itself, false));
}

#[test]
fn r5_p127_smartsoft_uses_a_smartgun() {
    let gun = |smart| {
        let gun = item(
            "weapons/weapons",
            "Gun",
            0,
            json!({"type": "Ranged", "accuracy": "5"}),
        );
        let gun = OwnedItem {
            wireless: true,
            ..gun
        };
        let system = item(
            "weapons/accessories",
            "Smartgun System, Internal",
            0,
            json!({}),
        );
        let system = OwnedItem {
            wireless: smart,
            ..system
        };
        with(gun, vec![system])
    };
    let armed = |smart, soft: &str| {
        let soft = item("gear/gears", soft, 3, json!({"category": "Autosofts"}));
        let c = owner(Edition::SR5, vec![with(drone(), vec![gun(smart), soft])]);
        pool(&sheets(&c)[0].weapons[0].pools, "By itself")
            .dice
            .unwrap()
    };
    let without = armed(true, "Other");
    assert_eq!(armed(true, "Smartsoft"), without + 1);
    assert_eq!(armed(false, "Smartsoft"), without);
}

#[test]
fn driving_uses_the_skill_and_handling() {
    let skill = SkillPool {
        name: "Pilot Ground Craft".to_string(),
        attribute: "REA".to_string(),
        rating: 4,
        pool: Some(9),
        ..Default::default()
    };
    let mut c = owner(Edition::SR5, vec![car()]);
    c.pools.skills = vec![skill.clone()];
    let drive = sheets(&c)[0].pools[0].clone();
    assert_eq!((drive.dice, &*drive.limit), (Some(9), "Handling 4/3"));
    let mut c = owner(Edition::SR4, vec![sr4_car()]);
    c.pools.skills = vec![skill];
    let drive = sheets(&c)[0].pools[0].clone();
    assert_eq!(
        (drive.dice, &*drive.limit),
        (Some(10), ""),
        "handling adds dice"
    );
}

#[test]
fn what_isnt_fitted_isnt_there() {
    let gun = || item("weapons/weapons", "Gun", 0, json!({"damage": "5P"}));
    let arm = json!({"category": "All", "slots": "1", "conditionmonitor": "1",
        "bonus": {"devicerating": "1"}});
    let v = with(
        drone(),
        vec![
            with(
                item(MOUNT, "Standard", 0, json!({"slots": "3"})),
                vec![gun()],
            ),
            with(item("vehicles/mods", "Drone Arm", 0, arm), vec![gun()]),
        ],
    );
    let look = |v: OwnedItem| {
        let v = sheets(&owner(Edition::SR5, vec![v])).remove(0);
        let used = v.slots[0].used;
        (
            v.weapons.len(),
            v.condition_monitor,
            v.stats.device_rating,
            used,
        )
    };
    assert_eq!(look(v.clone()), (2, 9, 4, 4));
    let mut off = v;
    off.children.iter_mut().for_each(|c| c.equipped = false);
    assert_eq!(look(off), (0, 8, 3, 0));
}

#[test]
fn a_control_rig_helps_when_jumped_in() {
    use crate::engine::pools::{SkillFacts, of as pools_of};
    let facts = SkillFacts {
        name: "Pilot Ground Craft".to_string(),
        attribute: "REA".to_string(),
        category: "Vehicle Active".to_string(),
        group: String::new(),
        defaults: true,
        exotic: false,
        ..Default::default()
    };
    let bonus = json!({"skillcategory": {"name": "Vehicle Active", "bonus": "Rating",
        "condition": "LimitCondition_JumpedIn"}});
    for (edition, vehicle, bonus, dice, limit) in [
        // Untrained: Reaction less 1. SR4 adds the Handling of 1 and always 2 for the rig.
        (Edition::SR5, car(), bonus, 5 - 1 + 3, "Handling 7/6"),
        (Edition::SR4, sr4_car(), json!({}), 5 - 1 + 1 + 2, ""),
    ] {
        let rig = item(
            "cyberware/cyberwares",
            "Control Rig",
            3,
            json!({"bonus": bonus}),
        );
        let mut c = owner(edition, vec![vehicle, rig]);
        c.pools = pools_of(&c, std::slice::from_ref(&facts));
        let pools = sheets(&c).remove(0).pools;
        let jumped = pool(&pools, "Pilot Ground Craft, jumped in");
        assert_eq!(
            (jumped.dice, &*jumped.limit),
            (Some(dice), limit),
            "{edition}"
        );
    }
}

#[test]
fn sr4_drones_look_with_sensors_and_steer_by_handling() {
    let soft = |name: &str, rating, choice: &str| OwnedItem {
        choice: choice.to_string(),
        ..item("gear/gears", name, rating, json!({"category": "Autosofts"}))
    };
    let mut v = sr4_car();
    v.data["category"] = json!("Drones: Large");
    v.data["sensor"] = json!("4");
    let gun = json!({"category": "Assault Rifles"});
    let v = with(
        v,
        vec![
            soft("Clearsight", 3, ""),
            soft("Maneuver", 3, "Self"),
            soft("Targeting", 3, "Machine Guns"),
            item("weapons/weapons", "Ares Alpha", 0, gun),
        ],
    );
    let v = sheets(&owner(Edition::SR4, vec![v])).remove(0);
    assert_eq!(pool(&v.pools, "Notice, by itself").dice, Some(4 + 3));
    assert_eq!(pool(&v.pools, "Maneuver, by itself").dice, Some(2 + 3 + 1));
    let shot = pool(&v.weapons[0].pools, "By itself");
    assert_eq!(shot.dice, None);
    assert_eq!(
        shot.made_of,
        "needs a Targeting autosoft (it has one for Machine Guns)"
    );
}

fn sheets(c: &ComputedCharacter) -> Vec<VehicleSheet> {
    of(c, &Facts::default())
}
