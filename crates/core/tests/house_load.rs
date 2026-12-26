//! What a table decides about loads, drones and commlinks.

mod house;

use house::{item, items, rules};
use personafix_core::engine::{load::Load, matrix, movement, movement::Rates, pools, vehicles};
use personafix_core::model::{
    build::BuildMethod, character::ComputedCharacter, edition::Edition, rule_table::Rule,
};
use serde_json::{Value, json};

fn someone(edition: Edition, own: Vec<Value>, house: &[(Rule, i32)]) -> ComputedCharacter {
    let mut draft = house::runner(edition, BuildMethod::Karma);
    draft.items = items(own);
    *house::build(&mut draft) = house.iter().copied().collect();
    let mut now = rules(edition).apply_improvements(&draft.as_base(), &[]);
    now.pools = pools::of(&now, &[]);
    let rates = Rates {
        walk: [2.0; 3],
        run: [4.0; 3],
        ..Default::default()
    };
    now.movement = movement::of(&now, &[rates]);
    now
}

fn sack(kilograms: &str, within: Vec<Value>) -> Value {
    item(
        "gear/gears",
        "Sack",
        2,
        json!({"weight": kilograms}),
        within,
    )
}

fn load(c: &ComputedCharacter) -> Load {
    c.pools.load.clone().unwrap()
}

#[test]
fn too_much_weight_lowers_the_physical_limit() {
    let limit = |own: Vec<Value>, house: &[_]| {
        let c = someone(Edition::SR5, own, house);
        c.pools.limits[0].value
    };
    let usual = limit(vec![], &[]);
    // Strength 3 carries 30 kg; each 15 begun beyond that costs one.
    assert_eq!(limit(vec![sack("30", vec![])], &[]), usual);
    assert_eq!(limit(vec![sack("30.5", vec![])], &[]), usual - 1);
    assert_eq!(limit(vec![sack("Rating * 30", vec![])], &[]), usual - 2);
    let house = [(Rule::LoadLimit, 0)];
    assert_eq!(limit(vec![sack("60", vec![])], &house), usual);
    let house = [(Rule::CarryPerStrength, 20)];
    assert_eq!(limit(vec![sack("60", vec![])], &house), usual);
}

#[test]
fn a_load_can_cost_other_things() {
    let own = || vec![sack("60", vec![])];
    let free = someone(Edition::SR5, vec![], &[]);
    assert_eq!(free.pools.load, None);
    let house = [
        (Rule::LoadAgility, 1),
        (Rule::LoadReaction, 2),
        (Rule::LoadDice, 3),
    ];
    let c = someone(Edition::SR5, own(), &house);
    assert_eq!(c.computed_attributes.agility, 1);
    // Augmented attributes don't fall below 1.
    assert_eq!(c.computed_attributes.reaction, 1);
    assert_eq!(load(&c).dice, 6);
    let slow = someone(Edition::SR5, own(), &[(Rule::LoadSpeed, 25)]);
    assert_eq!(slow.movement[0].run, free.movement[0].run / 2.0);
}

#[test]
fn only_what_is_carried_has_weight() {
    let mut left = sack("50", vec![]);
    left["stored"] = json!("Home");
    let mut off = sack("50", vec![]);
    off["equipped"] = json!(false);
    let mut three = sack("1", vec![sack("0.5", vec![])]);
    three["quantity"] = json!(3);
    let c = someone(
        Edition::SR5,
        vec![left, off, three, sack("heavy", vec![])],
        &[],
    );
    let expected = Load {
        carried: 4.5,
        carry: 30.0,
        lift: 45.0,
        dice: 0,
    };
    assert_eq!(load(&c), expected);
    assert_eq!(c.unapplied.len(), 1, "{:?}", c.unapplied);
    let old = someone(Edition::SR4, vec![sack("90", vec![])], &[]);
    assert_eq!(old.pools.load, None);
}

fn drone(armor: &str, pilot: &str) -> Value {
    let data = json!({"category": "Drones: Medium", "handling": "4", "speed": "3", "accel": "1",
        "body": "2", "armor": "4", "pilot": "2", "sensor": "3", "seats": "0"});
    let better = json!({"bonus": {"armor": armor, "pilot": pilot}});
    let better = item("vehicles/mods", "Better", 0, better, vec![]);
    item("vehicles/vehicles", "Drone", 0, data, vec![better])
}

#[test]
fn drones_can_have_limits() {
    let of = |house: &[_]| {
        let c = someone(Edition::SR5, vec![drone("12", "6")], house);
        let stats = vehicles::of(&c, &Default::default()).remove(0).stats;
        (stats.armor, stats.pilot, stats.handling)
    };
    assert_eq!(of(&[]), (6, 6, 4));
    // 6 above three times its Body: two steps slower.
    assert_eq!(of(&[(Rule::DroneArmor, 0)]), (12, 6, 2));
    assert_eq!(of(&[(Rule::DroneArmor, 150)]), (9, 6, 3));
    assert_eq!(of(&[(Rule::DronePilot, 1)]), (6, 4, 4));
}

#[test]
fn a_vehicle_takes_as_much_armor_as_its_body_and_armor() {
    let of = |category: &str, body: &str, house: &[_]| {
        let mut vehicle = drone("12", "2");
        vehicle["data"]["category"] = json!(category);
        vehicle["data"]["body"] = json!(body);
        let c = someone(Edition::SR5, vec![vehicle], house);
        vehicles::of(&c, &Default::default()).remove(0).stats.armor
    };
    assert_eq!(of("Cars", "3", &[]), 7);
    // Half a point stands for a Body of 0, but only when it is multiplied.
    assert_eq!(of("Drones: Micro", "0", &[]), 4);
    assert_eq!(of("Drones: Micro", "0", &[(Rule::DroneArmor, 200)]), 9);
}

#[test]
fn sensors_of_sr4_vehicles_can_keep_their_rating() {
    let eye = |rating| {
        let data = json!({"category": "Sensor Functions"});
        item("gear/gears", &format!("Eye {rating}"), rating, data, vec![])
    };
    let sensor = json!({"category": "Sensors"});
    let sensor = item("gear/gears", "Sensor", 0, sensor, vec![eye(6), eye(2)]);
    let data = json!({"category": "Cars", "handling": "1", "speed": "100", "accel": "15/30",
        "body": "10", "armor": "6", "pilot": "2", "sensor": "1", "devicerating": "3"});
    let car = item("vehicles/vehicles", "Car", 0, data, vec![sensor]);
    let of = |house: &[_]| {
        let c = someone(Edition::SR4, vec![car.clone()], house);
        vehicles::of(&c, &Default::default()).remove(0).stats.sensor
    };
    assert_eq!(of(&[]), 1);
    assert_eq!(of(&[(Rule::AverageSensor, 1)]), 4);
}

#[test]
fn programs_can_leave_response_alone() {
    let program = |name: &str, light: bool| {
        let part = item("gear/gears", "Ergonomic", 0, json!({}), vec![]);
        let parts = if light { vec![part] } else { vec![] };
        item(
            "gear/gears",
            name,
            3,
            json!({"category": "Matrix Programs"}),
            parts,
        )
    };
    let data = json!({"category": "Commlink", "response": "4", "signal": "3", "system": "2",
        "firewall": "2"});
    let programs = vec![
        program("A", false),
        program("B", false),
        program("C", true),
        program("D", true),
    ];
    let link = item("gear/gears", "Link", 0, data, programs);
    let response = |house: &[_]| {
        let c = someone(Edition::SR4, vec![link.clone()], house);
        matrix::of(&c, &Default::default()).devices[0].attributes[0].value
    };
    assert_eq!(response(&[]), 3);
    assert_eq!(response(&[(Rule::ErgonomicPrograms, 0)]), 2);
    assert_eq!(response(&[(Rule::CrowdedCommlink, 0)]), 4);
}
