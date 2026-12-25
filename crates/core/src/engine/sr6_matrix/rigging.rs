//! Vehicles and drones in the Matrix: consoles, autosofts, and driving in VR. p. 196-201.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{
    Sr6Matrix,
    data::{autosoft, effect},
    devices::{autosoft_line, is_autosoft, is_program, program_line},
};
use crate::engine::sr6_gear::{
    data::number,
    rides::{Sr6Driver, Sr6DroneTest, Sr6Vehicle},
};
use crate::model::{
    character::{CharacterDraft, ComputedCharacter},
    items::{OwnedItem, find},
};

/// What the data says of a part with which the vehicle can be jumped into.
const INTERFACE: &str = "jump in";
pub const RIG: &str = "control rig";
const JUMPED: &str = "jumped in";
/// No rating in the books is near this.
const MOST: i32 = 100;

/// Who drives, and how.
struct Rigger<'a> {
    c: &'a ComputedCharacter,
    matrix: &'a Sr6Matrix,
    gives: &'a BTreeSet<String>,
}

impl Rigger<'_> {
    /// Dice that the control rig adds, which is also how much easier its tests are (p. 283).
    fn rig(&self) -> i32 {
        let skill = self.c.pools.skills.iter().find(|s| s.name == "Piloting");
        let all = skill.into_iter().flat_map(|s| &s.situational);
        let rigs = all.filter(|s| s.when == JUMPED).map(|s| s.value);
        rigs.max().unwrap_or(0)
    }

    /// In VR the mind stands in for the body: Reaction becomes Intuition (p. 180, 197).
    fn driver(&self, own: &Sr6Driver, jumped: bool, interface: bool) -> Sr6Driver {
        let a = &self.c.computed_attributes;
        let swap = i32::from(a.intuition) - i32::from(a.reaction);
        let rig = if jumped { self.rig() } else { 0 };
        let vr = self.matrix.modes.iter().filter(|m| m.name != "AR");
        // The best way in, or what is missing for the first.
        let mode = vr
            .clone()
            .rfind(|m| m.needs.is_empty())
            .or(vr.clone().next());
        let mut needs = match mode {
            Some(mode) => mode.needs.clone(),
            None => vec!["a persona".to_string()],
        };
        if jumped && !self.gives.contains(RIG) {
            needs.push(RIG.to_string());
        }
        if jumped && !interface {
            needs.push("a vehicle that can be jumped into".to_string());
        }
        Sr6Driver {
            handling: own.handling.map(|h| h + swap + rig),
            initiative: mode.map(|m| m.initiative),
            initiative_dice: mode.map_or(0, |m| m.dice),
            vr: if jumped { JUMPED } else { "remote" }.to_string(),
            easier: rig,
            needs,
            ..own.clone()
        }
    }
}

/// Whether an autosoft for one drone or weapon is for this one.
fn is_for(choice: &str, name: &str) -> bool {
    let one = choice.split_once(':').map_or("", |(_, one)| one.trim());
    let (one, name) = (one.to_lowercase(), name.to_lowercase());
    !one.is_empty() && (name.contains(&one) || one.contains(&name))
}

/// What can be picked for an entry. An autosoft for one drone or weapon is offered for each that
/// the character has; anything else has only its name.
pub fn names(draft: &CharacterDraft, name: &str, data: &Value) -> Result<Vec<String>, String> {
    let specific = autosoft(data, name)?
        .map(|a| a.specific)
        .unwrap_or_default();
    let mut all = vec![];
    for vehicle in &draft.items {
        if vehicle.data["isDrone"] != true {
            continue;
        }
        match specific.as_str() {
            "drone" => all.push(&vehicle.name),
            "weapon" => {
                let mounts = vehicle.children.iter().flat_map(|m| &m.children);
                let weapons = mounts.filter(|w| w.kind == "weapons/weapons");
                all.extend(weapons.map(|w| &w.name));
            }
            _ => {}
        }
    }
    let mut out: Vec<String> = all.iter().map(|one| format!("{name}: {one}")).collect();
    out.sort();
    out.dedup();
    if out.is_empty() {
        out.push(name.to_string());
    }
    Ok(out)
}

/// What a drone can do by itself with these autosofts, none of them better than `most`.
fn tests(
    vehicle: &Sr6Vehicle,
    (pilot, sensor): (i32, i32),
    softs: &[&OwnedItem],
    most: i32,
    notes: &mut Vec<String>,
) -> Vec<Sr6DroneTest> {
    let test = |name: String, dice: i32| Sr6DroneTest {
        name,
        dice: dice.max(0),
    };
    // Without an autosoft it only has its Pilot, or its Sensor - 1 to shoot (p. 201).
    let mut out = vec![
        test("Handling".to_string(), pilot),
        test("Avoid attacks".to_string(), pilot),
    ];
    let shoot = |weapon: &str| format!("Shoot {weapon}");
    for weapon in &vehicle.weapons {
        out.push(test(shoot(&weapon.name), sensor - 1));
    }
    for soft in softs {
        let facts = match autosoft(&soft.data, &soft.name) {
            Ok(Some(facts)) => facts,
            Ok(None) => {
                notes.push(format!(
                    "{}: the game data has no such autosoft",
                    soft.label()
                ));
                continue;
            }
            Err(e) => {
                notes.push(e);
                continue;
            }
        };
        if !facts.specific.is_empty() && !soft.choice.contains(':') {
            let label = soft.label();
            notes.push(format!("{label}: say which {} it is for", facts.specific));
            continue;
        }
        let rating = soft.rating.clamp(0, MOST).min(most);
        let dice = rating
            + if facts.attribute == "pilot" {
                pilot
            } else {
                sensor
            };
        let names: Vec<String> = match facts.specific.as_str() {
            "weapon" => {
                let fits = vehicle.weapons.iter().map(|w| &w.name);
                fits.filter(|w| is_for(&soft.choice, w))
                    .map(|w| shoot(w))
                    .collect()
            }
            "drone" if !is_for(&soft.choice, &vehicle.name) => vec![],
            _ => vec![facts.test],
        };
        for name in names {
            match out.iter_mut().find(|t| t.name == name) {
                Some(known) => known.dice = known.dice.max(dice),
                None => out.push(test(name, dice)),
            }
        }
    }
    out
}

fn autosofts(item: &OwnedItem) -> Vec<&OwnedItem> {
    let own = item.children.iter().filter(|p| is_autosoft(p));
    own.filter(|p| p.in_use() && p.active).collect()
}

/// Adds what the Matrix and autosofts do to the vehicles.
pub fn fill(
    c: &ComputedCharacter,
    matrix: &Sr6Matrix,
    gives: &BTreeSet<String>,
    vehicles: &mut [Sr6Vehicle],
    notes: &mut Vec<String>,
) {
    let rigger = Rigger { c, matrix, gives };
    let slaved = &c.condition.sr6_matrix.slaved;
    for vehicle in vehicles.iter_mut() {
        let Some(item) = find(&c.base.items, &vehicle.id) else {
            continue;
        };
        let whole = |field: &str| {
            let value = number(item, field).ok().flatten().unwrap_or(0.0);
            value.clamp(0.0, f64::from(MOST)) as i32
        };
        let (pilot, sensor) = (whole("pilotRating"), whole("sensorRating"));
        let console = slaved.get(&vehicle.id);
        let console = console.and_then(|id| {
            let used = matrix.devices.iter().find(|d| d.console && d.id == *id)?;
            find(&c.base.items, &used.id)
        });
        vehicle.console = console.map(|c| c.id.clone()).unwrap_or_default();
        if let Some(alone) = vehicle.drivers.iter().position(|d| d.itself) {
            for part in item.children.iter().filter(|p| is_program(p)) {
                if is_autosoft(part) {
                    vehicle.programs.push(autosoft_line(part));
                    continue;
                }
                let does = effect(&part.data, &part.name).unwrap_or_else(|e| {
                    notes.push(e);
                    None
                });
                let line = program_line(part, does.as_ref());
                if line.running && console.is_none() {
                    let (name, program) = (&vehicle.name, &line.name);
                    notes.push(format!("{name}: what {program} does for it isn't applied"));
                }
                vehicle.programs.push(line);
            }
            let slots = (pilot + 1) / 2;
            vehicle.slots = Some(slots);
            // A slaved drone uses what runs on the console, whatever its Pilot is.
            let (softs, most) = match console {
                Some(console) => (autosofts(console), MOST),
                None => (autosofts(item), pilot),
            };
            let running = vehicle.programs.iter().filter(|p| p.running).count();
            if console.is_none() && running > slots.max(0) as usize {
                let name = &vehicle.name;
                notes.push(format!(
                    "{name}: {running} programs run, and it has room for {slots}"
                ));
            }
            let tests = tests(vehicle, (pilot, sensor), &softs, most, notes);
            vehicle.drivers[alone].tests = tests;
        }
        let mut interface = false;
        for part in item.children.iter().filter(|p| p.in_use()) {
            match effect(&part.data, &part.name) {
                Ok(does) => interface |= does.is_some_and(|e| e.gives.contains(&INTERFACE.into())),
                Err(e) => notes.push(e),
            }
        }
        if let Some(own) = vehicle.drivers.iter().find(|d| !d.itself).cloned() {
            let more = [false, true].map(|jumped| rigger.driver(&own, jumped, interface));
            vehicle.drivers.extend(more);
        }
    }
    for device in matrix.devices.iter().filter(|d| d.console) {
        let slaves = vehicles.iter().filter(|v| v.console == device.id).count();
        if slaves > device.most_slaves.max(0) as usize {
            notes.push(format!(
                "{}: {slaves} vehicles slaved, of {}",
                device.name, device.most_slaves
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{pools::SkillFacts, sheet::tests::base, sr6, sr6_matrix};
    use crate::model::{edition::Edition, magic::MagicTradition};
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use serde_json::json;

    fn item(id: &str, kind: &str, data: Value, children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            name: id.to_string(),
            kind: kind.to_string(),
            data,
            children,
            ..Default::default()
        }
    }

    fn soft(rating: i32, choice: &str, attribute: &str, test: &str, specific: &str) -> OwnedItem {
        let facts = json!({"attribute": attribute, "test": test, "specific": specific});
        let data = json!({"autosoft": facts, "rules": {"pick": {"kind": "programs/autosofts"}}});
        OwnedItem {
            rating,
            choice: choice.to_string(),
            active: true,
            ..item(choice, "gear/gears", data, vec![])
        }
    }

    /// A drone with a gun, another vehicle, a console, a rig and what VR takes.
    fn things(own: Vec<OwnedItem>, on_console: Vec<OwnedItem>) -> Vec<OwnedItem> {
        let gives = |what: &str| json!({"matrix": {"gives": [what]}});
        let gun = json!({"category": "Pots", "damageValue": 2, "damageType": "P",
            "attackRatings": [3, 3, 3, 3, 3], "rules": {"skill": "Engineering"}});
        let gun = item("Teapot", "weapons/weapons", gun, vec![]);
        let mount = item("Hook", "vehicles/mods", json!({}), vec![gun]);
        let port = item("Port", "vehicles/mods", gives(INTERFACE), vec![]);
        let parts = [vec![mount, port], own].concat();
        let numbers = |drone| {
            json!({"isDrone": drone, "bodyRating": 4, "armorRating": 2, "pilotRating": 3,
                "sensorRating": 5, "rules": {}})
        };
        let mut rig = item(
            "Rig",
            "cyberware/cyberwares",
            json!({
                "matrix": {"gives": [RIG, "cold sim", "neural interface"]},
                "effects": {"skills": {"Piloting": 1}, "perRating": true, "situation": JUMPED},
            }),
            vec![],
        );
        rig.rating = 2;
        let console = json!({"matrix": {"console": true}, "deviceRating": 1, "dataProcessing": 4,
            "firewall": 3});
        vec![
            item("Bumblebee", "vehicles/vehicles", numbers(true), parts),
            item("Cart", "vehicles/vehicles", numbers(false), vec![]),
            item("Desk", "gear/gears", console, on_console),
            rig,
        ]
    }

    fn shown(items: Vec<OwnedItem>, slaved: &[&str]) -> ComputedCharacter {
        shown_as(items, slaved, None)
    }

    fn shown_as(
        items: Vec<OwnedItem>,
        slaved: &[&str],
        talent: Option<MagicTradition>,
    ) -> ComputedCharacter {
        let mut base = base(Edition::SR6);
        base.attributes.resonance = talent.is_some().then_some(4);
        base.magic_tradition = talent;
        base.items = items;
        (base.attributes.reaction, base.attributes.intuition) = (2, 5);
        base.skills = serde_json::from_value(json!([
            {"id": "a", "name": "Piloting", "linked_attribute": "REA", "rating": 3,
             "specializations": []},
        ]))
        .unwrap();
        let facts = SkillFacts {
            name: "Piloting".to_string(),
            attribute: "REA".to_string(),
            ..Default::default()
        };
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        let slaved = slaved.iter().map(|id| (id.to_string(), "Desk".to_string()));
        c.condition.sr6_matrix.slaved = slaved.collect();
        c.pools = sr6::pools(&c, std::slice::from_ref(&facts));
        sr6::arm(&mut c);
        sr6_matrix::connect(&mut c, &[facts], &Default::default());
        c
    }

    fn vehicles(c: &ComputedCharacter) -> &[Sr6Vehicle] {
        &c.sr6.as_ref().unwrap().vehicles
    }

    #[test]
    fn vr_uses_the_mind_and_the_rig() {
        let c = shown(things(vec![], vec![]), &[]);
        let ways = |v: &Sr6Vehicle| -> Vec<_> {
            let all = v.drivers.iter().filter(|d| !d.itself);
            all.map(|d| (d.vr.clone(), d.handling, d.easier, d.needs.len()))
                .collect()
        };
        let remote = ("remote".to_string(), Some(8), 0, 0);
        let own = (String::new(), Some(5), 0, 0);
        let jumped = |lacking| (JUMPED.to_string(), Some(10), 2, lacking);
        assert_eq!(
            ways(&vehicles(&c)[0]),
            [own.clone(), remote.clone(), jumped(0)]
        );
        // No interface to jump into.
        assert_eq!(ways(&vehicles(&c)[1]), [own, remote, jumped(1)]);
        let inside = vehicles(&c)[0].drivers.last().unwrap();
        // Data Processing of the console and Intuition, in cold sim.
        assert_eq!((inside.initiative, inside.initiative_dice), (Some(9), 2));
        let persona = c.sr6.as_ref().unwrap().matrix.persona.as_ref().unwrap();
        assert_eq!(persona.noise_reduction, 1);
    }

    fn dice(c: &ComputedCharacter) -> Vec<(&str, i32)> {
        let alone = vehicles(c)[0].drivers.iter().find(|d| d.itself).unwrap();
        alone
            .tests
            .iter()
            .map(|t| (t.name.as_str(), t.dice))
            .collect()
    }

    #[test]
    fn autosofts_are_a_drones_skills() {
        let plain = shown(things(vec![], vec![]), &[]);
        let usual = [("Handling", 3), ("Avoid attacks", 3), ("Shoot Teapot", 4)];
        assert_eq!(dice(&plain), usual);

        let all = vec![
            soft(6, "Aim: teapot", "sensor", "Shoot", "weapon"),
            soft(2, "Steer: Wasp", "pilot", "Handling", "drone"),
            soft(2, "Look", "sensor", "Perception", ""),
            soft(2, "Steer", "pilot", "Handling", "drone"),
        ];
        let own = shown(things(all.clone(), vec![]), &[]);
        // Pilot 3 limits them, and has room for 2.
        let better = [usual[0], usual[1], ("Shoot Teapot", 8), ("Perception", 7)];
        assert_eq!(dice(&own), better);
        let notes = own.unapplied.join("; ");
        assert!(notes.contains("4 programs run") && notes.contains("say which drone"));

        // From the console the rating counts in full.
        let shared = shown(things(vec![], all.clone()), &["Bumblebee"]);
        assert_eq!(dice(&shared)[2], ("Shoot Teapot", 11));
        let loose = shown(things(vec![], all), &[]);
        assert_eq!(dice(&loose), usual);
    }

    #[test]
    fn a_console_has_room_for_so_many() {
        let mut items = things(vec![], vec![]);
        for id in ["b", "c", "d"] {
            let mut more = items[1].clone();
            more.id = id.to_string();
            items.push(more);
        }
        let few = shown(items.clone(), &["Cart", "b", "c"]);
        assert!(few.unapplied.iter().all(|n| !n.contains("slaved")));
        let many = shown(items, &["Cart", "b", "c", "d"]);
        assert!(
            many.unapplied
                .iter()
                .any(|n| n.contains("4 vehicles slaved, of 3"))
        );
    }

    #[test]
    fn autosofts_are_offered_for_what_the_character_has() {
        let mut draft = base(Edition::SR6).as_draft();
        let of = |specific: &str| json!({"autosoft": {"attribute": "pilot", "test": "x", "specific": specific}});
        assert_eq!(names(&draft, "Aim", &of("weapon")).unwrap(), ["Aim"]);
        draft.items = things(vec![], vec![]);
        assert_eq!(
            names(&draft, "Aim", &of("weapon")).unwrap(),
            ["Aim: Teapot"]
        );
        assert_eq!(
            names(&draft, "Steer", &of("drone")).unwrap(),
            ["Steer: Bumblebee"]
        );
        assert_eq!(names(&draft, "Tea", &json!({})).unwrap(), ["Tea"]);
        assert!(names(&draft, "Odd", &json!({"autosoft": {"attribute": "body"}})).is_err());
    }

    #[test]
    fn a_rig_counts_with_a_living_persona_and_an_echo_with_a_device() {
        let lacks = |items: Vec<OwnedItem>| {
            let c = shown_as(items, &[], Some(MagicTradition::Technomancer));
            let living = c
                .sr6
                .as_ref()
                .unwrap()
                .matrix
                .resonance
                .as_ref()
                .unwrap()
                .in_use;
            let needs = &vehicles(&c)[0].drivers.last().unwrap().needs;
            (living, needs.contains(&RIG.to_string()))
        };
        let mut items = things(vec![], vec![]);
        assert_eq!(lacks(items.clone()), (true, false));

        let echo = json!({"most": 1, "matrix": {"gives": [RIG]}});
        items[3] = item("Ringing", super::super::emerged::ECHO, echo, vec![]);
        items[2].active = true;
        assert_eq!(lacks(items.clone()), (false, false));
        items.pop();
        assert_eq!(lacks(items), (false, true));
    }

    #[test]
    fn programs_take_room_in_a_drone() {
        let program = |id: &str| OwnedItem {
            choice: id.to_string(),
            active: true,
            ..item(
                id,
                "gear/gears",
                json!({"rules": {"pick": {"kind": "programs/programs"}}}),
                vec![],
            )
        };
        let c = shown(
            things(
                vec![program("Hum"), program("Hiss"), program("Tick")],
                vec![],
            ),
            &[],
        );
        let drone = &vehicles(&c)[0];
        assert_eq!((drone.programs.len(), drone.slots), (3, Some(2)));
        let notes = c.unapplied.join("; ");
        assert!(
            notes.contains("3 programs run, and it has room for 2"),
            "{notes}"
        );
        assert!(
            notes.contains("Bumblebee: what Hum does for it isn't applied"),
            "{notes}"
        );
    }
}
