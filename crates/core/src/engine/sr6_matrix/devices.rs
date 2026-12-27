//! Commlinks, cyberdecks and the like, the persona they make up, and their programs. p. 174-185.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::data::{ATTACK, ATTRIBUTES, DATA_PROCESSING, FIREWALL, MatrixEffect, SLEAZE, effect};
use crate::engine::sr6_gear::{
    arms::by_rating,
    data::{number, text},
};
use crate::model::said::{self, Said, k};
use crate::model::{condition::Sr6MatrixState, items::OwnedItem, qualities::Quality};
use crate::say;

/// Attributes are counted on dice, so no more than this makes sense.
const MOST: f64 = 100.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Device {
    pub id: String,
    pub name: String,
    pub device_rating: i32,
    /// Attack, Sleaze, Data Processing and Firewall. 0: it has none.
    pub attributes: Vec<i32>,
    pub condition_monitor: i32,
    /// None: it runs no programs.
    pub slots: Option<i32>,
    pub programs: Vec<Sr6Program>,
    /// It is part of the persona now.
    pub used: bool,
    /// It links a team, and whether the character is linked to it.
    pub network: bool,
    pub linked: bool,
    /// A rigger command console, and how many vehicles can be slaved to it.
    pub console: bool,
    pub most_slaves: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Program {
    pub id: String,
    pub name: String,
    pub running: bool,
    /// Every action it helps with raises the Overwatch Score (p. 176).
    pub hacking: bool,
    pub summary: String,
    /// Dice that using it takes, because it is linked to the lower of Attack and Sleaze.
    pub less: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Persona {
    pub name: String,
    /// Attack, Sleaze, Data Processing and Firewall.
    pub attributes: Vec<Sr6MatrixAttribute>,
    pub attack_rating: i32,
    pub defense_rating: i32,
    /// Points of noise that don't count.
    pub noise_reduction: i32,
    /// Ids of the devices that take its damage.
    pub devices: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6MatrixAttribute {
    pub name: String,
    /// What can be swapped.
    pub base: i32,
    pub value: i32,
}

/// Those that aren't in a vehicle or left behind, with what is in them.
fn carried(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut out = vec![];
    for item in items {
        if item.in_use() && !["vehicles", "weapons"].contains(&item.file()) {
            out.push(item);
            out.extend(carried(&item.children));
        }
    }
    out
}

fn says(item: &OwnedItem, what: &str) -> bool {
    item.data["matrix"][what] == Value::Bool(true)
}

/// It links a team.
pub fn is_network(item: &OwnedItem) -> bool {
    says(item, "network")
}

/// The network that the character is linked to: the best of those that are on. No one is in two.
pub fn network(items: &[OwnedItem]) -> Option<&OwnedItem> {
    let all = carried(items).into_iter();
    let linked = all.filter(|i| is_network(i) && i.wireless);
    let rating = |i: &&OwnedItem| whole(i, "deviceRating").ok().flatten();
    // The first of several equal ones.
    linked.rev().max_by_key(rating)
}

/// Bought as a program, which the player picked, or as an app for a network.
pub fn is_program(item: &OwnedItem) -> bool {
    if says(item, "app") {
        return true;
    }
    let kind = item.data.pointer("/rules/pick/kind");
    kind.is_some_and(|k| k == "programs/programs") || is_autosoft(item)
}

/// The same for an autosoft.
pub fn is_autosoft(item: &OwnedItem) -> bool {
    let kind = item.data.pointer("/rules/pick/kind");
    kind.is_some_and(|k| k == "programs/autosofts")
}

/// A program as a line in the list of a device or drone.
pub fn program_line(item: &OwnedItem, does: Option<&MatrixEffect>) -> Sr6Program {
    let name = match item.choice.as_str() {
        "" => &item.name,
        choice => choice,
    };
    Sr6Program {
        id: item.id.clone(),
        name: name.to_string(),
        running: item.in_use() && item.active,
        hacking: does.is_some_and(|e| e.hacking),
        summary: does.map(|e| e.summary.clone()).unwrap_or_default(),
        less: 0,
    }
}

/// The same for an autosoft.
pub fn autosoft_line(item: &OwnedItem) -> Sr6Program {
    Sr6Program {
        id: item.id.clone(),
        name: item.label(),
        running: item.in_use() && item.active,
        summary: k("autosoft").to_string(),
        ..Default::default()
    }
}

fn whole(item: &OwnedItem, field: &str) -> Result<Option<i32>, Said> {
    let usual = number(item, field)?;
    let rated = by_rating(item, &format!("{field}ByRating")).and_then(Value::as_f64);
    Ok(rated.or(usual).map(|v| v.clamp(0.0, MOST) as i32))
}

fn device(item: &OwnedItem, cyberjack: i32) -> Result<Option<Sr6Device>, Said> {
    let mut attributes = vec![];
    for (field, _) in ATTRIBUTES {
        attributes.push(whole(item, field)?);
    }
    if attributes.iter().all(Option::is_none) {
        return Ok(None);
    }
    let mut attributes: Vec<i32> = attributes.into_iter().map(|a| a.unwrap_or(0)).collect();
    if item.data.get("firewallByRating").is_some() {
        let lower = match attributes[DATA_PROCESSING] < attributes[FIREWALL] {
            true => DATA_PROCESSING,
            false => FIREWALL,
        };
        attributes[lower] += cyberjack;
    }
    // The book gives implants no other rating than their own.
    let own = item.rating.clamp(0, MOST as i32);
    let device_rating = whole(item, "deviceRating")?.unwrap_or(own);
    let console = effect(&item.data, &item.name)?.is_some_and(|e| e.console);
    let slots = match console {
        // It has no printed number, so the rule of p. 184 counts.
        true => Some(attributes[DATA_PROCESSING]),
        false => whole(item, "programSlots")?,
    };
    Ok(Some(Sr6Device {
        id: item.id.clone(),
        name: item.name.clone(),
        device_rating,
        attributes,
        condition_monitor: 8 + (device_rating + 1) / 2,
        slots,
        console,
        network: is_network(item),
        // p. 197
        most_slaves: if console { device_rating * 3 } else { 0 },
        ..Default::default()
    }))
}

/// The programs in a device, and what those that run do.
fn programs(
    item: &OwnedItem,
    device: &mut Sr6Device,
    notes: &mut Vec<Said>,
) -> Vec<(String, MatrixEffect)> {
    let mut effects: Vec<(String, MatrixEffect)> = vec![];
    let mut running = 0;
    for part in item.children.iter().filter(|p| is_program(p)) {
        if is_autosoft(part) {
            let line = autosoft_line(part);
            running += usize::from(line.running) as i32;
            if line.running && !device.console {
                notes.push(say!(
                    "{name}: only drones use autosofts",
                    name = said::name("gear/gears", &device.name)
                ));
            }
            device.programs.push(line);
            continue;
        }
        let found = effect(&part.data, &part.name).unwrap_or_else(|e| {
            notes.push(e);
            None
        });
        let line = program_line(part, found.as_ref());
        let (name, on) = (line.name.clone(), line.running);
        device.programs.push(line);
        if !on {
            continue;
        }
        running += 1;
        if effects.iter().any(|(n, _)| *n == name) {
            notes.push(say!(
                "{name}: {program} runs twice, which does nothing more",
                name = said::name("gear/gears", &device.name),
                program = said::name("programs/programs", name)
            ));
            continue;
        }
        match found {
            None => notes.push(say!("{name}: the game data doesn't say what it does. Build the data again and buy it anew", name = said::name("programs/programs", name))),
            Some(mut e) => {
                if device.console {
                    *e.attributes.entry("firewall".to_string()).or_default() += e.console_firewall;
                }
                if e.partly {
                    let page = text(part, "page");
                    notes.push(say!("{name}: only partly applied, see SR6 p. {page}", name = said::name("programs/programs", &name), page));
                }
                effects.push((name, e));
            }
        }
    }
    let more: i32 = effects.iter().map(|(_, e)| e.slots).sum();
    device.slots = device.slots.map(|s| s + more);
    let slots = device.slots.unwrap_or(0);
    if running > slots {
        notes.push(say!(
            "{name}: {running} programs run, and it has room for {slots}",
            name = said::name("gear/gears", &device.name),
            running,
            slots
        ));
    }
    effects
}

/// The attributes in the order the player chose. An error says why that can't be.
fn swapped(own: &[i32], order: &[u8]) -> Result<Vec<i32>, Said> {
    if order.is_empty() {
        return Ok(own.to_vec());
    }
    let mut sorted = order.to_vec();
    sorted.sort_unstable();
    let from = |(to, from): (usize, &u8)| {
        let value = own[usize::from(*from)];
        // Only attributes that are there can be swapped (p. 174).
        (to == usize::from(*from) || (value > 0 && own[to] > 0)).then_some(value)
    };
    let all: Option<Vec<i32>> = match sorted == [0, 1, 2, 3] {
        true => order.iter().enumerate().map(from).collect(),
        false => None,
    };
    all.ok_or_else(|| {
        say!("The Matrix attributes were swapped with other devices: swap them again")
    })
}

/// What the persona can use one of: the one the player chose, or the best. A network is only used
/// if there is nothing else.
fn chosen(all: &[(&OwnedItem, Sr6Device)], attributes: [usize; 2]) -> Option<usize> {
    let sum = |d: &Sr6Device| attributes.iter().map(|a| d.attributes[*a]).sum::<i32>();
    let able = all.iter().enumerate().filter(|(_, (_, d))| sum(d) > 0);
    // The first of several equal ones.
    let best = able
        .rev()
        .max_by_key(|(_, (i, d))| (i.active, !is_network(i), sum(d), d.device_rating));
    best.map(|(at, _)| at)
}

/// What a character goes into the Matrix with.
#[derive(Debug, Default, PartialEq)]
pub struct Setup {
    /// None: no device.
    pub persona: Option<Sr6Persona>,
    pub devices: Vec<Sr6Device>,
    /// What its programs do, by name.
    pub effects: Vec<(String, MatrixEffect)>,
    /// Those of them that come from the network, which any persona has.
    pub network: Vec<(String, MatrixEffect)>,
    /// What its things make possible, such as "hot sim".
    pub gives: BTreeSet<String>,
    /// Initiative dice that implants add in VR.
    pub vr_dice: i32,
    /// Of the best device in the persona, or the Resonance of a living one (p. 189).
    pub device_rating: i32,
}

pub fn of(
    items: &[OwnedItem],
    qualities: &[Quality],
    state: &Sr6MatrixState,
    notes: &mut Vec<Said>,
) -> Setup {
    let (mut cyberjack, mut slots) = (0, 0);
    for quality in qualities {
        match effect(quality.data.as_ref().unwrap_or(&Value::Null), &quality.name) {
            Ok(found) => {
                let found = found.unwrap_or_default();
                cyberjack += found.cyberjack;
                slots += found.slots;
            }
            Err(e) => notes.push(e),
        }
    }
    let mut all = vec![];
    let mut out = Setup::default();
    for item in carried(items) {
        match device(item, cyberjack) {
            Ok(Some(mut device)) => {
                device.slots = device.slots.map(|s| s + slots);
                all.push((item, device));
            }
            Ok(None) => {}
            Err(e) => notes.push(e),
        }
        // Programs are read with the device they run on.
        if is_program(item) {
            continue;
        }
        match effect(&item.data, &item.name) {
            Ok(found) => out.gives.extend(found.into_iter().flat_map(|e| e.gives)),
            Err(e) => notes.push(e),
        }
        let dice = by_rating(item, "vrInitiativeDiceByRating").and_then(Value::as_i64);
        out.vr_dice = out.vr_dice.max(dice.unwrap_or(0).clamp(0, 5) as i32);
    }
    let linked = network(items).map(|i| i.id.clone());
    let hacking = chosen(&all, [ATTACK, SLEAZE]);
    let usual = chosen(&all, [DATA_PROCESSING, FIREWALL]);
    let mut own = vec![0; 4];
    let mut effects = vec![];
    let mut name = vec![];
    let mut used = vec![];
    // Whether the persona uses what a network can protect.
    let mut protected = false;
    for (at, (item, device)) in all.iter_mut().enumerate() {
        let mut unread = vec![];
        let does = programs(item, device, &mut unread);
        for (which, fields) in [
            (hacking, [ATTACK, SLEAZE]),
            (usual, [DATA_PROCESSING, FIREWALL]),
        ] {
            if which == Some(at) {
                for field in fields {
                    own[field] = device.attributes[field];
                }
                device.used = true;
            }
        }
        let is_linked = linked.as_ref() == Some(&item.id);
        if device.used || is_linked {
            notes.extend(unread);
        }
        device.linked = is_linked;
        if is_linked {
            out.network = does;
            for (_, e) in out.network.iter_mut().filter(|(_, e)| e.shares_rating) {
                *e.attributes.entry("firewall".to_string()).or_default() +=
                    (device.device_rating + 1) / 2;
            }
        } else if device.used {
            effects.extend(does);
        }
        if device.used {
            let jack = item.data.get("firewallByRating").is_some();
            protected |= (jack || device.console) && usual == Some(at);
            if device.console {
                // p. 197
                let less_noise = MatrixEffect {
                    noise: device.device_rating,
                    ..Default::default()
                };
                effects.push((device.name.clone(), less_noise));
            }
            out.device_rating = out.device_rating.max(device.device_rating);
            name.push(device.name.clone());
            used.push(device.id.clone());
        }
    }
    if !protected {
        for (_, e) in out.network.iter_mut().filter(|(_, e)| e.shares_rating) {
            e.attributes.clear();
        }
    }
    effects.extend(out.network.iter().cloned());
    out.devices = all.into_iter().map(|(_, d)| d).collect();
    if used.is_empty() {
        return out;
    }
    let base = swapped(&own, &state.order).unwrap_or_else(|e| {
        notes.push(e);
        own
    });
    let persona = persona(name.join(" + "), used, &base, &effects);
    for program in out.devices.iter_mut().flat_map(|d| &mut d.programs) {
        let link = effects.iter().find(|(n, _)| *n == program.name);
        program.less = link.map_or(0, |(_, e)| less(&persona, &e.link));
    }
    (out.persona, out.effects) = (Some(persona), effects);
    out
}

/// Dice that using the lower of Attack and Sleaze takes (p. 178).
pub fn less(persona: &Sr6Persona, link: &str) -> i32 {
    let value = |at: usize| persona.attributes[at].value;
    match link {
        "attack" => (value(SLEAZE) - value(ATTACK)).max(0),
        "sleaze" => (value(ATTACK) - value(SLEAZE)).max(0),
        _ => 0,
    }
}

pub fn persona(
    name: String,
    devices: Vec<String>,
    base: &[i32],
    effects: &[(String, MatrixEffect)],
) -> Sr6Persona {
    let sum = |of: &dyn Fn(&MatrixEffect) -> i32| effects.iter().map(|(_, e)| of(e)).sum::<i32>();
    let attributes = ATTRIBUTES.iter().zip(base);
    let attributes = attributes.map(|((field, name), base)| Sr6MatrixAttribute {
        name: name.to_string(),
        base: *base,
        value: base + sum(&|e| e.attributes.get(*field).copied().unwrap_or(0)),
    });
    let attributes: Vec<_> = attributes.collect();
    let value = |at: usize| attributes[at].value;
    Sr6Persona {
        attack_rating: value(ATTACK) + value(SLEAZE),
        defense_rating: value(DATA_PROCESSING) + value(FIREWALL) + sum(&|e| e.defense_rating),
        noise_reduction: sum(&|e| e.noise),
        name,
        devices,
        attributes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(id: &str, data: Value) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: "gear/gears".to_string(),
            name: id.to_string(),
            data,
            ..Default::default()
        }
    }

    fn program(name: &str, matrix: Value) -> OwnedItem {
        OwnedItem {
            choice: name.to_string(),
            active: true,
            ..item(
                name,
                json!({"rules": {"pick": {"kind": "programs/programs"}}, "matrix": matrix, "page": "7"}),
            )
        }
    }

    fn deck() -> OwnedItem {
        item(
            "deck",
            json!({"deviceRating": 3, "attack": "4", "sleaze": "2", "programSlots": 1}),
        )
    }

    fn phone(id: &str, processing: i32) -> OwnedItem {
        item(
            id,
            json!({"deviceRating": 2, "dataProcessing": processing, "firewall": 3, "programSlots": 0}),
        )
    }

    fn values(p: &Sr6Persona) -> Vec<i32> {
        p.attributes.iter().map(|a| a.value).collect()
    }

    fn with(items: &[OwnedItem], order: &[u8]) -> (Sr6Persona, Vec<Sr6Device>, Vec<Said>) {
        let mut notes = vec![];
        let state = Sr6MatrixState {
            order: order.to_vec(),
            ..Default::default()
        };
        let found = of(items, &[], &state, &mut notes);
        (found.persona.unwrap(), found.devices, notes)
    }

    #[test]
    fn a_deck_and_a_phone_make_one_persona() {
        let (p, devices, notes) = with(&[deck(), phone("old", 1), phone("new", 6)], &[]);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(values(&p), [4, 2, 6, 3]);
        assert_eq!((p.attack_rating, p.defense_rating), (6, 9));
        assert_eq!(p.devices, ["deck", "new"]);
        assert_eq!(devices[0].condition_monitor, 10);
        assert_eq!(
            devices.iter().map(|d| d.used).collect::<Vec<_>>(),
            [true, false, true]
        );

        let chosen = OwnedItem {
            active: true,
            ..phone("old", 1)
        };
        let (p, ..) = with(&[chosen, phone("new", 6)], &[]);
        assert_eq!(values(&p), [0, 0, 1, 3]);
    }

    #[test]
    fn attributes_that_are_there_can_be_swapped() {
        let all = [deck(), phone("new", 6)];
        assert_eq!(values(&with(&all, &[2, 1, 0, 3]).0), [6, 2, 4, 3]);
        // Without a deck there is nothing to swap with.
        for (items, order) in [
            (&all[1..], [2, 1, 0, 3]),
            (&all[..], [0, 0, 1, 2]),
            (&all, [0, 1, 2, 9]),
        ] {
            let (p, _, notes) = with(items, &order);
            assert_eq!(p.attributes[2].value, 6);
            assert_eq!(notes.len(), 1);
        }
        assert_eq!(values(&with(&all[1..], &[0, 1, 3, 2]).0), [0, 0, 3, 6]);
    }

    #[test]
    fn running_programs_count_once() {
        let mut deck = deck();
        let tune = program(
            "Tune",
            json!({"attributes": {"dataProcessing": 1}, "noise": 2, "defenseRating": 5}),
        );
        let room = program("Room", json!({"slots": 3}));
        let off = OwnedItem {
            active: false,
            ..program("Off", json!({"noise": 50}))
        };
        let quiet = program("Quiet", json!({"link": "sleaze", "partly": true}));
        deck.children = vec![tune.clone(), room, off, quiet];
        let (p, devices, notes) = with(&[deck.clone(), phone("new", 6)], &[]);
        assert_eq!(values(&p), [4, 2, 7, 3]);
        assert_eq!((p.defense_rating, p.noise_reduction), (15, 2));
        assert_eq!(devices[0].slots, Some(4));
        assert_eq!(devices[0].programs.iter().filter(|p| p.running).count(), 3);
        assert_eq!(devices[0].programs[3].less, 2);
        assert_eq!(notes, ["Quiet: only partly applied, see SR6 p. 7"]);

        deck.children = vec![tune.clone(), tune];
        let (p, _, notes) = with(&[deck], &[]);
        assert_eq!(p.noise_reduction, 2);
        assert_eq!(notes.len(), 2, "{notes:?}");
    }

    fn linked(rating: i32, apps: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            wireless: true,
            children: apps,
            ..item(
                "Choir",
                json!({"deviceRating": rating, "dataProcessing": 9, "firewall": 9, "programSlots": 2,
                    "matrix": {"network": true}}),
            )
        }
    }

    fn app(name: &str, matrix: Value) -> OwnedItem {
        let mut data = json!({"matrix": matrix, "page": "7"});
        data["matrix"]["app"] = json!(true);
        OwnedItem {
            active: true,
            ..item(name, data)
        }
    }

    #[test]
    fn a_network_helps_without_being_the_persona() {
        let hum = app("Hum", json!({"noise": 2, "summary": "quiet"}));
        let off = OwnedItem {
            active: false,
            ..app("Off", json!({"noise": 50}))
        };
        let mut choir = linked(5, vec![hum, off]);
        let (p, devices, notes) = with(&[phone("new", 1), choir.clone()], &[]);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!((values(&p), p.noise_reduction), (vec![0, 0, 1, 3], 2));
        assert_eq!(p.devices, ["new"]);
        assert!(devices[1].network && devices[1].linked);
        assert!(!devices[1].used && devices[1].programs.len() == 2);
        // Alone or picked it is one, and its programs count once.
        let picked = OwnedItem {
            active: true,
            ..choir.clone()
        };
        for items in [vec![choir.clone()], vec![phone("new", 1), picked]] {
            let (p, ..) = with(&items, &[]);
            assert_eq!((values(&p), p.noise_reduction), (vec![0, 0, 9, 9], 2));
        }
        // The best one counts, and only those that are on.
        let louder = linked(6, vec![app("Hum", json!({"noise": 3}))]);
        let (p, ..) = with(&[phone("new", 1), choir.clone(), louder], &[]);
        assert_eq!(p.noise_reduction, 3);
        choir.wireless = false;
        let (p, ..) = with(&[phone("new", 1), choir], &[]);
        assert_eq!(p.noise_reduction, 0);
    }

    #[test]
    fn a_network_has_room_for_so_many_apps() {
        let apps = ["A", "B", "C"].map(|n| app(n, json!({})));
        let (_, _, notes) = with(&[phone("new", 1), linked(5, apps.to_vec())], &[]);
        assert_eq!(notes.len(), 1, "{notes:?}");
    }

    #[test]
    fn a_network_protects_jacks_and_consoles_only() {
        let choir = linked(5, vec![app("Wall", json!({"sharesRating": true}))]);
        let jack = OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            rating: 1,
            ..item(
                "jack",
                json!({"dataProcessingByRating": [2], "firewallByRating": [1]}),
            )
        };
        let mut console = phone("console", 4);
        console.data["matrix"] = json!({"console": true});
        for (device, firewall) in [(jack, 4), (console, 6), (phone("new", 6), 3)] {
            let (p, ..) = with(&[device, choir.clone()], &[]);
            assert_eq!(values(&p)[3], firewall, "{}", p.name);
        }
        let (p, ..) = with(&[choir], &[]);
        assert_eq!(values(&p)[3], 9);
    }

    #[test]
    fn a_console_has_room_by_its_data_processing() {
        let mut console = phone("console", 4);
        console.data["matrix"] = json!({"console": true});
        console.children = vec![program("Lock", json!({"consoleFirewall": 1}))];
        let (p, devices, notes) = with(&[console], &[]);
        assert_eq!((devices[0].slots, values(&p)), (Some(4), vec![0, 0, 4, 4]));
        assert!(notes.is_empty());
    }

    #[test]
    fn implants_have_their_numbers_by_rating() {
        let jack = OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            rating: 2,
            ..item(
                "jack",
                json!({"dataProcessingByRating": [1, 8], "firewallByRating": [1, 7],
 "vrInitiativeDiceByRating": [1, 2], "matrix": {"gives": ["speed"]}}),
            )
        };
        let holder = OwnedItem {
            children: vec![deck()],
            ..item("skull", json!({}))
        };
        let all = [jack, holder];
        let (p, devices, _) = with(&all, &[]);
        assert_eq!(values(&p), [4, 2, 8, 7]);
        assert_eq!((devices[0].device_rating, devices[0].slots), (2, None));
        let better = Quality {
            data: Some(json!({"matrix": {"cyberjack": 1}})),
            ..Default::default()
        };
        let found = of(&all, &[better], &Default::default(), &mut vec![]);
        assert_eq!(values(&found.persona.unwrap()), [4, 2, 8, 8]);
        assert_eq!(found.vr_dice, 2);
        assert!(found.gives.contains("speed"));
        let roomy = Quality {
            data: Some(json!({"matrix": {"slots": 1}})),
            ..Default::default()
        };
        let found = of(&[deck()], &[roomy], &Default::default(), &mut vec![]);
        let usual = of(&[deck()], &[], &Default::default(), &mut vec![]);
        let slots = |s: &Setup| s.devices[0].slots.unwrap();
        assert_eq!(slots(&found), slots(&usual) + 1);
    }

    #[test]
    fn what_cannot_be_read_is_noted() {
        let mut broken = deck();
        broken.data["attack"] = json!("lots");
        let mut deck = deck();
        deck.children = vec![
            program("Odd", json!({"colour": 1})),
            program("Wrong", json!({"attributes": {"charm": 1}})),
            program("Huge", json!({"slots": 2_000_000_000})),
        ];
        let mut notes = vec![];
        let Setup { devices, .. } = of(&[broken, deck], &[], &Default::default(), &mut notes);
        assert_eq!(devices.len(), 1);
        // Each unread program is said to do nothing as well, and there are too many.
        assert_eq!(notes.len(), 8, "{notes:?}");
        let left = OwnedItem {
            stored: "home".to_string(),
            ..phone("new", 6)
        };
        assert_eq!(
            of(&[left], &[], &Default::default(), &mut notes),
            Setup::default()
        );
    }
}
