//! SR5: rigger command consoles with their drones (core p. 267), and what reduces noise (p. 230).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::resonance::ECHO;
use super::vehicles::{VEHICLE, is_drone};
use crate::model::said::{Said, name};
use crate::model::{character::ComputedCharacter, edition::Edition, items::OwnedItem};
use crate::say;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Console {
    pub item_id: String,
    pub name: String,
    /// Device Rating: what Sharing and Noise Reduction can come to together.
    pub rating: i32,
    /// How many autosofts it can run for its drones. What is left of the rating reduces noise.
    pub sharing: i32,
    pub noise_reduction: i32,
    /// Autosofts that run on it.
    pub running: i32,
    pub drones: i32,
    pub most_drones: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NoiseReduction {
    pub source: String,
    pub value: i32,
}

fn is_console(item: &OwnedItem) -> bool {
    item.field("category") == "Rigger Command Consoles" && item.in_use()
}

/// The console that a drone is slaved to. Unless the player says otherwise, it is the first one.
pub fn of_drone<'a>(c: &'a ComputedCharacter, drone: &str) -> Option<&'a OwnedItem> {
    let mut all = c.base.items.iter().filter(|i| is_console(i));
    match c.condition.sr5_matrix.slaved.get(drone) {
        Some(id) => all.find(|i| i.id == *id),
        None => all.next(),
    }
}

/// Autosofts that run in something, in whatever they are.
pub fn autosofts(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut out = vec![];
    for item in items {
        if item.kind != "gear/gears" || !item.in_use() {
            continue;
        }
        if item.field("category").starts_with("Autosofts") {
            out.push(item);
        }
        out.extend(autosofts(&item.children));
    }
    out
}

fn drones<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
    for item in items {
        if item.kind == VEHICLE && is_drone(item) {
            out.push(item);
        }
        drones(&item.children, out);
    }
}

fn console(c: &ComputedCharacter, item: &OwnedItem, drones: &[&OwnedItem]) -> Console {
    // Those that come in ratings have none of their own.
    let own = item.field("devicerating").parse().unwrap_or(0);
    let rating = if own == 0 { item.rating } else { own };
    let chosen = c.condition.sr5_matrix.sharing.get(&item.id);
    let sharing = chosen.map_or(rating, |s| (*s as i32).min(rating));
    let mine = |d: &&&OwnedItem| of_drone(c, &d.id).is_some_and(|i| i.id == item.id);
    Console {
        item_id: item.id.clone(),
        name: item.label(),
        rating,
        sharing,
        noise_reduction: rating - sharing,
        running: autosofts(&item.children).len() as i32,
        drones: drones.iter().filter(mine).count() as i32,
        most_drones: 3 * rating,
    }
}

pub fn of(c: &ComputedCharacter, problems: &mut Vec<Said>) -> Vec<Console> {
    if c.base.edition != Edition::SR5 {
        return vec![];
    }
    let mut flying = vec![];
    drones(&c.base.items, &mut flying);
    let mut out = vec![];
    for item in c.base.items.iter().filter(|i| is_console(i)) {
        let found = console(c, item, &flying);
        let shown = || name(&item.kind, &item.name);
        // Which of them don't run is for the player to say, so all count.
        if found.running > found.sharing && found.drones > 0 {
            problems.push(say!(
                "{name}: {running} autosofts run for its drones, but its Sharing is {sharing}",
                name = shown(),
                running = found.running,
                sharing = found.sharing
            ));
        }
        if found.drones > found.most_drones {
            problems.push(say!(
                "{name}: {slaves} drones slaved, of {most}",
                name = shown(),
                slaves = found.drones,
                most = found.most_drones
            ));
        }
        out.push(found);
    }
    out
}

/// What reduces noise for the device in use, or for a living persona. It all adds up.
pub fn noise_reduction(c: &ComputedCharacter, device: Option<&OwnedItem>) -> Vec<NoiseReduction> {
    fn collect<'a>(items: &'a [OwnedItem], out: &mut Vec<&'a OwnedItem>) {
        for item in items.iter().filter(|i| i.in_use()) {
            if item.file() != "vehicles" {
                out.push(item);
                collect(&item.children, out);
            }
        }
    }
    let mut out = vec![];
    let mut add = |item: &OwnedItem, value: i32| {
        out.push(NoiseReduction {
            source: item.name.clone(),
            value,
        });
    };
    if let Some(device) = device {
        let mut parts = vec![];
        collect(&device.children, &mut parts);
        for part in parts {
            // Core p. 245; Data Trails p. 62 and 65.
            if ["Signal Scrub", "Receiver", "Vectored Signal Filter"].contains(&&*part.name) {
                add(part, 2);
            }
        }
        if is_console(device) {
            let own = console(c, device, &[]).noise_reduction;
            if own > 0 {
                add(device, own);
            }
        }
    }
    let mut worn = vec![];
    collect(&c.base.items, &mut worn);
    // One is what the wireless bonus of a datajack gives, however many there are (core p. 452).
    let jack = worn.iter().find(|i| i.name == "Datajack" && i.wireless);
    if let Some(jack) = jack {
        add(jack, 1);
    }
    // Chrome Flesh p. 74.
    let antennae: Vec<_> = worn.iter().filter(|i| i.name == "Antennae").collect();
    if let Some(first) = antennae.first() {
        add(first, antennae.len().min(3) as i32);
    }
    // Run & Gun p. 85.
    if let Some(fabric) = worn.iter().find(|i| i.name == "Fresnel Fabric") {
        add(fabric, fabric.rating + i32::from(fabric.wireless));
    }
    // Data Trails p. 59.
    let quiet = c
        .base
        .items
        .iter()
        .find(|i| i.kind == ECHO && i.name == "Quiet");
    if let Some(quiet) = quiet {
        add(quiet, 2);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn gear(name: &str, category: &str, children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            id: name.to_string(),
            kind: "gear/gears".to_string(),
            name: name.to_string(),
            wireless: true,
            data: json!({"category": category, "devicerating": "4"}),
            children,
            ..Default::default()
        }
    }

    fn drone(id: &str) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: VEHICLE.to_string(),
            name: "Drone".to_string(),
            data: json!({"category": "Drones: Small"}),
            ..Default::default()
        }
    }

    fn owner(items: Vec<OwnedItem>) -> ComputedCharacter {
        let mut base = base(Edition::SR5);
        base.items = items;
        SR5Rules.apply_improvements(&base, &[])
    }

    fn reduced(c: &ComputedCharacter, device: Option<&OwnedItem>) -> i32 {
        noise_reduction(c, device).iter().map(|n| n.value).sum()
    }

    #[test]
    fn sr5_p267_a_console_divides_its_rating() {
        let soft = |name: &str| gear(name, "Autosofts", vec![]);
        let desk = gear(
            "Desk",
            "Rigger Command Consoles",
            vec![soft("A"), soft("B")],
        );
        let mut c = owner(vec![desk.clone(), drone("one"), drone("two")]);
        let mut problems = vec![];
        let found = of(&c, &mut problems);
        assert_eq!((found[0].sharing, found[0].noise_reduction), (4, 0));
        assert_eq!(
            (found[0].running, found[0].drones, found[0].most_drones),
            (2, 2, 12)
        );
        assert!(problems.is_empty());
        c.condition.sr5_matrix.sharing.insert("Desk".to_string(), 1);
        c.condition
            .sr5_matrix
            .slaved
            .insert("two".to_string(), String::new());
        let found = of(&c, &mut problems);
        assert_eq!(
            (found[0].sharing, found[0].noise_reduction, found[0].drones),
            (1, 3, 1)
        );
        assert_eq!(problems.len(), 1);
        assert_eq!(reduced(&c, Some(&desk)), 3);
        // It reduces the noise of the console only.
        assert_eq!(reduced(&c, None), 0);
    }

    #[test]
    fn sr5_p267_a_drone_has_one_console() {
        let desk = |name: &str| gear(name, "Rigger Command Consoles", vec![]);
        let mut c = owner(vec![desk("Old"), desk("New")]);
        assert_eq!(of_drone(&c, "one").unwrap().id, "Old");
        let slaved = &mut c.condition.sr5_matrix.slaved;
        slaved.insert("one".to_string(), "New".to_string());
        slaved.insert("two".to_string(), String::new());
        assert_eq!(of_drone(&c, "one").unwrap().id, "New");
        assert!(of_drone(&c, "two").is_none());
    }

    #[test]
    fn sr5_p230_noise_reduction_adds_up() {
        let link = gear(
            "Link",
            "Commlinks",
            vec![
                gear("Signal Scrub", "Common Programs", vec![]),
                gear("Receiver", "Commlink Accessories", vec![]),
            ],
        );
        let ware = |name: &str| OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            ..gear(name, "Headware", vec![])
        };
        let mut items = vec![link.clone(), ware("Datajack"), ware("Datajack")];
        items.extend((0..4).map(|_| ware("Antennae")));
        // Core p. 245 and 452, Data Trails p. 62, Chrome Flesh p. 74.
        assert_eq!(reduced(&owner(items.clone()), Some(&link)), 2 + 2 + 1 + 3);
        items[1].wireless = false;
        items[2].wireless = false;
        assert_eq!(reduced(&owner(items), None), 3);
    }

    #[test]
    fn rg_p85_and_dt_p59_fabric_and_echo() {
        let mut fabric = gear("Fresnel Fabric", "General", vec![]);
        fabric.kind = "armor/mods".to_string();
        fabric.rating = 3;
        let mut quiet = gear("Quiet", "", vec![]);
        quiet.kind = ECHO.to_string();
        assert_eq!(reduced(&owner(vec![fabric, quiet]), None), 3 + 1 + 2);
    }
}
