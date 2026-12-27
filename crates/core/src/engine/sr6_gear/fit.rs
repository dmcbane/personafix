//! Whether what is fitted in an SR6 item belongs there and has room.

use super::data::{ItemRules, number, quantity, rules, text};
use crate::engine::sr6_fighting::is_art;
use crate::engine::{expr::CapacityUse, fit::capacity::Room};
use crate::model::items::OwnedItem;
use crate::model::said::{self, Said};
use crate::say;

/// Changes to a weapon itself, which take slots and not places (Firing Squad p. 57).
pub(super) const MODS: &str = "weapons/mods";
const AUTOSOFTS: &str = "programs/autosofts";

/// Kinds that need no word from the data on what they hold.
fn usual(kind: &str) -> &'static [&'static str] {
    match kind {
        "weapons/weapons" => &["weapons/accessories", MODS],
        "armor/armors" => &["armor/mods"],
        "vehicles/vehicles" => &["vehicles/mods"],
        _ => &[],
    }
}

/// Whether a list names it, by its kind, category or id.
pub(super) fn listed(list: &[String], item: &OwnedItem) -> bool {
    let is = |name: &String| {
        [&item.kind, &item.catalog_id].contains(&name) || text(item, "category") == name
    };
    list.iter().any(is)
}

/// Whether it is meant to go in this holder, room or not.
pub fn goes_in(part: &OwnedItem, holder: &OwnedItem) -> Result<bool, Said> {
    let (own, of_holder) = (rules(part)?, rules(holder)?);
    let takes = all_mounts(holder)?.is_none_or(|all| match places(part).is_empty() {
        // Without any place for accessories, a weapon only takes those that are made for it.
        true => {
            let taken = holder
                .children
                .iter()
                .any(|c| c.included && !places(c).is_empty());
            part.kind == MODS || taken || !all.is_empty() || !own.fits.is_empty()
        }
        false => all.iter().any(|m| suits(part, m)),
    }) && of_holder
        .mod_slots
        .is_none_or(|all| slots(part, &own, holder) <= all);
    let usual = usual(&holder.kind).contains(&part.kind.as_str());
    // The core rules have autosofts only in drones, the Companion in all that has a Pilot (p. 66).
    let piloted = holder.data["pilotRating"].is_number()
        && own.pick.as_ref().is_some_and(|p| p.kind == AUTOSOFTS);
    let held = (takes && usual) || piloted || listed(&of_holder.holds, part);
    // Implants in implants take room; those that can't, go in the body.
    let roomy = !(part.is_ware() && holder.is_ware()) || text(part, "capacity").starts_with('[');
    Ok(held
        && roomy
        && (own.fits.is_empty() || listed(&own.fits, holder))
        && (own.needs_load.is_empty()
            || loads(holder).any(|l| own.needs_load.iter().any(|n| n == l)))
        && !of_holder.refuses.contains(&part.catalog_id))
}

/// Whether it holds anything at all.
pub fn holds(item: &OwnedItem) -> bool {
    !usual(&item.kind).is_empty() || rules(item).is_ok_and(|r| !r.holds.is_empty())
}

fn capacity(item: &OwnedItem) -> Result<crate::engine::expr::Capacity, Said> {
    let vars = [("Rating", f64::from(item.rating))];
    match text(item, "capacity") {
        "" => Ok(Default::default()),
        text => crate::engine::expr::capacity(text, &vars).map_err(|e| {
            say!(
                "{name}: {problem}",
                name = said::name(&item.kind, &item.name),
                problem = e.to_string()
            )
        }),
    }
}

/// None: there is no limit.
pub fn room(item: &OwnedItem) -> Result<Option<Room>, Said> {
    let text = text(item, "capacity");
    if text.is_empty() || text.starts_with('[') {
        return Ok(None);
    }
    let total = capacity(item)?.provides;
    let mut used = 0.0;
    for part in item.children.iter().filter(|p| !p.included) {
        if let CapacityUse::Fixed(each) = capacity(part)?.uses {
            used += each * quantity(part)?;
        }
    }
    Ok(Some(Room { total, used }))
}

/// The ways to load a weapon.
fn loads(weapon: &OwnedItem) -> impl Iterator<Item = &str> {
    let all = weapon.data["magazines"].as_array().into_iter().flatten();
    all.filter_map(|m| m["load"].as_str())
}

/// How many slots for modifications it takes. Some accessories do too.
fn slots(part: &OwnedItem, rules: &ItemRules, weapon: &OwnedItem) -> i32 {
    match part.included || listed(&rules.free_on, weapon) {
        true => 0,
        false => rules.slots.unwrap_or(i32::from(part.kind == MODS)).max(0),
    }
}

/// Places for accessories, with those that its parts add. None: the data doesn't say.
fn all_mounts(weapon: &OwnedItem) -> Result<Option<Vec<String>>, Said> {
    let Some(mut all) = rules(weapon)?.mounts else {
        return Ok(None);
    };
    for part in &weapon.children {
        all.extend(rules(part)?.adds_mounts);
    }
    Ok(Some(all))
}

/// Whether a part can go in this place. At the side there is room for what would go on top.
fn suits(part: &OwnedItem, mount: &str) -> bool {
    let places = places(part);
    places.contains(&mount) || (mount == "Side" && places.contains(&"Top"))
}

/// Places of a weapon that an accessory could take now. Empty: it needs none, or none is free.
pub fn open_mounts(weapon: &OwnedItem, part: &OwnedItem) -> Result<Vec<String>, Said> {
    let Some(mut free) = all_mounts(weapon)? else {
        return Ok(vec![]);
    };
    for other in weapon.children.iter().filter(|c| c.id != part.id) {
        let mount = text(other, "mount");
        if let Some(at) = free.iter().position(|m| m == mount) {
            free.remove(at);
        }
    }
    free.retain(|m| suits(part, m));
    free.dedup();
    Ok(free)
}

/// Where an accessory can go. Empty: it takes no place.
pub fn places(part: &OwnedItem) -> Vec<&str> {
    let places = part.data.get("mounts").and_then(|m| m.as_array());
    let places = places.into_iter().flatten();
    places.filter_map(|m| m.as_str()).collect()
}

fn mod_problems(weapon: &OwnedItem, room: Option<i32>) -> Result<Vec<Said>, Said> {
    let of_weapon = || said::name(&weapon.kind, &weapon.name);
    let named = |part: &OwnedItem| said::name(&part.kind, &part.name);
    let mut out = vec![];
    let mut used: i32 = 0;
    for (at, part) in weapon.children.iter().enumerate() {
        let own = rules(part)?;
        used =
            used.saturating_add(slots(part, &own, weapon).saturating_mul(quantity(part)? as i32));
        if part.included {
            continue;
        }
        let others = || weapon.children.iter().filter(|o| o.id != part.id);
        if !own.needs_part.is_empty() && !others().any(|o| listed(&own.needs_part, o)) {
            out.push(say!(
                "{name} doesn't work without another part on {weapon}",
                name = named(part),
                weapon = of_weapon()
            ));
        }
        let mut wrong = others().find(|o| listed(&own.not_with, o));
        if wrong.is_none() && !own.one_of.is_empty() {
            let used = |o: &&OwnedItem| !o.included && o.in_use() && part.in_use();
            for other in weapon.children[..at].iter().filter(used) {
                if rules(other)?.one_of == own.one_of {
                    wrong = Some(other);
                }
            }
        }
        if let Some(other) = wrong {
            out.push(say!(
                "{name} can't be on a weapon with {other}",
                name = named(part),
                other = named(other)
            ));
        }
    }
    match room {
        Some(room) if used > room => out.push(say!(
            "{name} has room for {room} modifications, not {used}",
            name = of_weapon(),
            room,
            used
        )),
        None if used > 0 => out.push(say!(
            "{name}: the data doesn't say how many modifications it takes",
            name = of_weapon()
        )),
        _ => {}
    }
    Ok(out)
}

fn weapon_problems(weapon: &OwnedItem, out: &mut Vec<Said>) {
    let mounts = match all_mounts(weapon) {
        Ok(mounts) => mounts,
        Err(e) => return out.push(e),
    };
    let mut taken: Vec<&str> = vec![];
    for part in weapon.children.iter().filter(|c| !c.included) {
        if places(part).is_empty() {
            continue;
        }
        let Some(mounts) = &mounts else {
            out.push(say!(
                "{name}: the data doesn't say where accessories go",
                name = said::name(&weapon.kind, &weapon.name)
            ));
            return;
        };
        let mount = text(part, "mount");
        let own = mounts.iter().filter(|m| *m == mount).count();
        if taken.iter().filter(|t| **t == mount).count() >= own {
            out.push(say!(
                "{name} has no place for {part}",
                name = said::name(&weapon.kind, &weapon.name),
                part = said::name(&part.kind, &part.name)
            ));
        }
        taken.push(mount);
    }
}

/// How many weapon mounts a vehicle has room for, and how many it has (p. 200).
pub fn mounts(vehicle: &OwnedItem) -> Result<(i32, i32), Said> {
    let body = number(vehicle, "bodyRating")?;
    // The smallest drones have none.
    let body = body.unwrap_or_default();
    let more = rules(vehicle)?.mount_body;
    let mut used: i32 = 0;
    for part in &vehicle.children {
        let count = quantity(part)? as i32;
        used = used.saturating_add(rules(part)?.mount_slots.saturating_mul(count));
    }
    Ok(((body as i32).saturating_add(more) / 3, used))
}

fn vehicle_problem(vehicle: &OwnedItem) -> Result<Option<Said>, Said> {
    let bought = |p: &OwnedItem| !p.included && rules(p).is_ok_and(|r| r.mount_slots > 0);
    let (room, used) = mounts(vehicle)?;
    // Some come with more than the rule allows.
    Ok(
        (used > room && vehicle.children.iter().any(bought)).then(|| {
            say!(
                "{name} has room for {room} weapon mounts, not {used}",
                name = said::name(&vehicle.kind, &vehicle.name),
                room,
                used
            )
        }),
    )
}

fn within(part: &OwnedItem) -> bool {
    rules(part).is_ok_and(|r| r.within_rating)
}

/// Accessories that an implanted weapon can't have (p. 291).
fn not_taken(weapon: &OwnedItem, holder: &OwnedItem) -> Vec<Said> {
    let taken = rules(holder).map(|r| r.held_take).unwrap_or_default();
    let mut out = vec![];
    for part in weapon.children.iter().filter(|p| !p.included) {
        if !taken.is_empty() && !taken.contains(&part.catalog_id) {
            out.push(say!(
                "{name} can't be on an implanted weapon",
                name = said::name(&part.kind, &part.name)
            ));
        }
    }
    out
}

/// What doesn't fit in these items, or in anything in them.
pub fn problems(items: &[OwnedItem]) -> Vec<Said> {
    let mut out = vec![];
    for item in items.iter().filter(|i| !is_art(i)) {
        match rules(item) {
            Ok(rules) if item.kind == "weapons/weapons" => {
                weapon_problems(item, &mut out);
                match mod_problems(item, rules.mod_slots) {
                    Ok(more) => out.extend(more),
                    Err(e) => out.push(e),
                }
            }
            Ok(_) => {}
            Err(e) => out.push(e),
        }
        if item.kind == "vehicles/vehicles" {
            out.extend(vehicle_problem(item).unwrap_or_else(Some));
        }
        for part in item.children.iter().filter(|p| !p.included) {
            match goes_in(part, item) {
                Ok(true) if part.rating > item.rating && within(part) => {
                    out.push(say!(
                        "{name} is rated above {holder} {rating}",
                        name = said::name(&part.kind, &part.name),
                        holder = said::name(&item.kind, &item.name),
                        rating = item.rating
                    ));
                }
                Ok(true) => out.extend(not_taken(part, item)),
                Ok(false) => out.push(say!(
                    "{name} doesn't go in {holder}",
                    name = said::name(&part.kind, &part.name),
                    holder = said::name(&item.kind, &item.name)
                )),
                Err(e) => out.push(e),
            }
        }
        match room(item) {
            Ok(Some(room)) if room.used > room.total + 1e-6 => out.push(say!(
                "{name} has capacity {total}, but its parts take {used}",
                name = said::name(&item.kind, &item.name),
                total = room.total,
                used = room.used
            )),
            Ok(_) => {}
            Err(e) => out.push(e),
        }
        out.extend(problems(&item.children));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn item(kind: &str, name: &str, data: Value) -> OwnedItem {
        OwnedItem {
            id: name.to_string(),
            catalog_id: format!("x-{name}"),
            kind: kind.to_string(),
            name: name.to_string(),
            data,
            ..Default::default()
        }
    }

    #[test]
    fn a_holder_says_what_it_holds() {
        let hat = item(
            "gear/gears",
            "Hat",
            json!({"rules": {"holds": ["Feathers", "x-Pin"]}}),
        );
        let feather = item("gear/gears", "Quill", json!({"category": "Feathers"}));
        let pin = item("gear/gears", "Pin", json!({}));
        let brick = item("gear/gears", "Brick", json!({}));
        let not_hats = item(
            "gear/gears",
            "Plume",
            json!({"category": "Feathers", "rules": {"fits": ["x-Bird"]}}),
        );
        assert_eq!(goes_in(&feather, &hat), Ok(true));
        assert_eq!(goes_in(&pin, &hat), Ok(true));
        assert_eq!(goes_in(&brick, &hat), Ok(false));
        assert_eq!(goes_in(&not_hats, &hat), Ok(false));
        assert!(holds(&hat) && !holds(&brick));
    }

    #[test]
    fn capacity_is_counted() {
        let part = OwnedItem {
            rating: 2,
            ..item("armor/mods", "Patch", json!({"capacity": "[Rating]"}))
        };
        let mut coat = item("armor/armors", "Coat", json!({"capacity": "5"}));
        coat.children = vec![part.clone(), part.clone()];
        assert_eq!(
            room(&coat),
            Ok(Some(Room {
                total: 5.0,
                used: 4.0
            }))
        );
        assert!(problems(&[coat.clone()]).is_empty());
        coat.children.push(part);
        assert_eq!(problems(&[coat]).len(), 1);
    }

    #[test]
    fn each_place_of_a_weapon_takes_one_accessory() {
        let rules = json!({"rules": {"mounts": ["Left", "Right"], "refuses": ["x-Bell"]}});
        let mut pipe = item("weapons/weapons", "Pipe", rules);
        let accessory = |name: &str, mount: &str| {
            let data = json!({"mounts": ["Left", "Right"], "mount": mount});
            item("weapons/accessories", name, data)
        };
        let lamp = accessory("Lamp", "Left");
        assert_eq!(open_mounts(&pipe, &lamp).unwrap(), ["Left", "Right"]);
        pipe.children = vec![lamp];
        let mirror = accessory("Mirror", "Left");
        assert_eq!(open_mounts(&pipe, &mirror).unwrap(), ["Right"]);
        pipe.children.push(mirror);
        assert_eq!(problems(&[pipe.clone()]), ["Pipe has no place for Mirror"]);
        assert_eq!(goes_in(&accessory("Bell", "Left"), &pipe), Ok(false));
    }

    fn change(name: &str, rules: Value) -> OwnedItem {
        item("weapons/mods", name, json!({"rules": rules}))
    }

    /// Firing Squad p. 57
    #[test]
    fn a_weapon_has_room_for_some_modifications() {
        let hose = |slots: Value, parts: Vec<OwnedItem>| OwnedItem {
            children: parts,
            ..item(
                "weapons/weapons",
                "Hose",
                json!({"rules": {"mounts": [], "modSlots": slots}}),
            )
        };
        let one = change("Paint", json!({}));
        let big = change("Nozzle", json!({"slots": 2}));
        let none = change("Ribbon", json!({"slots": 0}));
        let mut own = change("Hinge", json!({"slots": 3}));
        own.included = true;
        // It needs no place for accessories.
        for part in [&one, &big, &none] {
            assert_eq!(goes_in(part, &hose(json!(3), vec![])), Ok(true));
        }
        assert_eq!(goes_in(&one, &hose(json!(0), vec![])), Ok(false));
        assert_eq!(goes_in(&none, &hose(json!(0), vec![])), Ok(true));
        let full = vec![one.clone(), big.clone(), none.clone(), own];
        assert!(problems(&[hose(json!(3), full.clone())]).is_empty());
        assert_eq!(
            problems(&[hose(json!(2), full)]),
            ["Hose has room for 2 modifications, not 3"]
        );
        let free = change("Bow", json!({"freeOn": ["weapons/weapons"]}));
        assert_eq!(goes_in(&free, &hose(json!(0), vec![])), Ok(true));
        // Bought before the data said so, or the book doesn't.
        assert_eq!(goes_in(&one, &hose(Value::Null, vec![])), Ok(true));
        assert_eq!(
            problems(&[hose(Value::Null, vec![one])]),
            ["Hose: the data doesn't say how many modifications it takes"]
        );
        assert!(problems(&[hose(Value::Null, vec![none])]).is_empty());
        // Some accessories count as one.
        let mut lens = item(
            "weapons/accessories",
            "Lens",
            json!({"rules": {"slots": 1}}),
        );
        lens.data["mounts"] = json!([]);
        assert_eq!(problems(&[hose(json!(0), vec![lens])]).len(), 2);
    }

    #[test]
    fn a_part_can_need_or_rule_out_another() {
        let hose = |parts: Vec<OwnedItem>| OwnedItem {
            children: parts,
            ..item(
                "weapons/weapons",
                "Hose",
                json!({"rules": {"mounts": [], "modSlots": 9}}),
            )
        };
        let eye = change("Eye", json!({}));
        let brain = change("Brain", json!({"needsPart": ["x-Eye", "x-Ear"]}));
        assert!(problems(&[hose(vec![eye.clone(), brain.clone()])]).is_empty());
        let mut off = eye.clone();
        off.included = true;
        assert!(problems(&[hose(vec![off, brain.clone()])]).is_empty());
        assert_eq!(
            problems(&[hose(vec![brain])]),
            ["Brain doesn't work without another part on Hose"]
        );
        let lid = change("Lid", json!({"notWith": ["x-Eye"]}));
        assert_eq!(
            problems(&[hose(vec![eye, lid])]),
            ["Lid can't be on a weapon with Eye"]
        );
        let handle = |name: &str| change(name, json!({"oneOf": "handle"}));
        let mut first = handle("Knob");
        assert_eq!(
            problems(&[hose(vec![first.clone(), handle("Lever")])]),
            ["Lever can't be on a weapon with Knob"]
        );
        // What it is sold with is replaced.
        first.included = true;
        assert!(problems(&[hose(vec![first, handle("Lever")])]).is_empty());
    }

    #[test]
    fn an_accessory_can_be_made_for_weapons_without_places() {
        let mop = item("weapons/weapons", "Mop", json!({"rules": {"mounts": []}}));
        let made = |rules| item("weapons/accessories", "Bucket", json!({"rules": rules}));
        assert_eq!(goes_in(&made(json!({})), &mop), Ok(false));
        assert_eq!(goes_in(&made(json!({"fits": ["x-Mop"]})), &mop), Ok(true));
        // This one has places, but what it is sold with takes them all.
        let mut full = mop.clone();
        let knob = json!({"mounts": ["Top"], "mount": "Top"});
        full.children = vec![item("weapons/accessories", "Knob", knob)];
        full.children[0].included = true;
        assert_eq!(goes_in(&made(json!({})), &full), Ok(true));
    }

    #[test]
    fn autosofts_go_in_whatever_has_a_pilot() {
        let rules = json!({"rules": {"pick": {"kind": "programs/autosofts"}}});
        let soft = item("gear/gears", "Honk", rules);
        let cart = |data| item("vehicles/vehicles", "Cart", data);
        assert_eq!(goes_in(&soft, &cart(json!({"pilotRating": 2}))), Ok(true));
        assert_eq!(goes_in(&soft, &cart(json!({}))), Ok(false));
        let radio = item("gear/gears", "Radio", json!({}));
        assert_eq!(goes_in(&radio, &cart(json!({"pilotRating": 2}))), Ok(false));
    }

    #[test]
    fn a_magazine_only_goes_where_there_was_one() {
        let hose = |load: &str| {
            let data = json!({"magazines": [{"rounds": 7, "load": load}],
                "rules": {"mounts": ["Top"], "modSlots": 1}});
            item("weapons/weapons", "Hose", data)
        };
        let rules = json!({"rules": {"needsLoad": ["t"], "oneOf": "tank"}});
        let tank = item("weapons/accessories", "Tank", rules.clone());
        assert_eq!(goes_in(&tank, &hose("t")), Ok(true));
        assert_eq!(goes_in(&tank, &hose("x")), Ok(false));
        let mut two = hose("t");
        two.children = vec![tank, item("weapons/accessories", "Barrel", rules)];
        assert_eq!(problems(&[two.clone()]).len(), 1);
        // The other one is in the bag.
        two.children[0].equipped = false;
        assert!(problems(&[two]).is_empty());
    }

    #[test]
    fn a_part_can_make_places_for_accessories() {
        let mut pipe = item(
            "weapons/weapons",
            "Pipe",
            json!({"rules": {"mounts": ["Barrel"], "modSlots": 2}}),
        );
        let rails = change("Rails", json!({"addsMounts": ["Side", "Side"]}));
        let accessory = |name: &str, places: Value, mount: &str| {
            let data = json!({"mounts": places, "mount": mount});
            item("weapons/accessories", name, data)
        };
        let lamp = accessory("Lamp", json!(["Top", "Under"]), "Side");
        let foot = accessory("Foot", json!(["Under"]), "Side");
        assert_eq!(goes_in(&lamp, &pipe), Ok(false));
        pipe.children = vec![rails];
        assert_eq!(goes_in(&lamp, &pipe), Ok(true));
        assert_eq!(open_mounts(&pipe, &lamp).unwrap(), ["Side"]);
        // Only what would go on top has room at the side.
        assert_eq!(goes_in(&foot, &pipe), Ok(false));
        let mut second = lamp.clone();
        second.id = "Second".to_string();
        pipe.children.extend([lamp, second]);
        assert!(problems(&[pipe.clone()]).is_empty());
        pipe.children.remove(0);
        assert_eq!(problems(&[pipe]).len(), 4);
    }

    #[test]
    fn a_modification_can_take_a_place_too() {
        let mut pipe = item(
            "weapons/weapons",
            "Pipe",
            json!({"rules": {"mounts": ["Under"], "modSlots": 2}}),
        );
        let mut hook = change("Hook", json!({"slots": 2, "holds": ["x-Net"]}));
        hook.data["mounts"] = json!(["Under"]);
        assert_eq!(open_mounts(&pipe, &hook).unwrap(), ["Under"]);
        hook.data["mount"] = json!("Under");
        let net = item(
            "weapons/weapons",
            "Net",
            json!({"rules": {"fits": ["x-Hook"], "mounts": []}}),
        );
        assert_eq!(goes_in(&net, &hook), Ok(true));
        assert_eq!(goes_in(&net, &pipe), Ok(false));
        hook.children = vec![net];
        pipe.children = vec![hook.clone()];
        assert!(problems(&[pipe.clone()]).is_empty());
        assert!(
            open_mounts(&pipe, &change("Other", json!({})))
                .unwrap()
                .is_empty()
        );
        pipe.data["rules"]["mounts"] = json!([]);
        assert_eq!(goes_in(&hook, &pipe), Ok(false));
    }

    #[test]
    fn a_vehicle_has_room_for_some_mounts() {
        let mount = |slots| {
            item(
                "vehicles/mods",
                "Hook",
                json!({"rules": {"mountSlots": slots}}),
            )
        };
        let mut cart = item(
            "vehicles/vehicles",
            "Cart",
            json!({"bodyRating": 8, "rules": {"mountBody": 2}}),
        );
        cart.children = vec![mount(2), mount(1)];
        assert_eq!(mounts(&cart), Ok((3, 3)));
        assert!(problems(&[cart.clone()]).is_empty());
        cart.children.push(mount(1));
        assert_eq!(problems(&[cart.clone()]).len(), 1);
        cart.children.iter_mut().for_each(|c| c.included = true);
        assert!(problems(&[cart]).is_empty());
    }
}
