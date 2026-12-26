//! Whether what is fitted in an SR6 item belongs there and has room.

use super::data::{ItemRules, number, quantity, rules, text};
use crate::engine::{expr::CapacityUse, fit::capacity::Room};
use crate::model::items::OwnedItem;
use crate::model::said::{self, Said};
use crate::say;

/// Kinds that need no word from the data on what they hold.
fn usual(kind: &str) -> &'static str {
    match kind {
        "weapons/weapons" => "weapons/accessories",
        "armor/armors" => "armor/mods",
        "vehicles/vehicles" => "vehicles/mods",
        _ => "",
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
    let wanted = places(part);
    let takes = of_holder
        .mounts
        .as_ref()
        .is_none_or(|own| match &wanted[..] {
            // Without any place for accessories, a weapon takes none.
            [] => !own.is_empty(),
            wanted => own.iter().any(|m| wanted.contains(&m.as_str())),
        });
    let held = (takes && usual(&holder.kind) == part.kind) || listed(&of_holder.holds, part);
    // Implants in implants take room; those that can't, go in the body.
    let roomy = !(part.is_ware() && holder.is_ware()) || text(part, "capacity").starts_with('[');
    Ok(held
        && roomy
        && (own.fits.is_empty() || listed(&own.fits, holder))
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

/// Places of a weapon that an accessory could take now. Empty: it needs none, or none is free.
pub fn open_mounts(weapon: &OwnedItem, part: &OwnedItem) -> Result<Vec<String>, Said> {
    let Some(mut free) = rules(weapon)?.mounts else {
        return Ok(vec![]);
    };
    for other in weapon.children.iter().filter(|c| c.id != part.id) {
        let mount = text(other, "mount");
        if let Some(at) = free.iter().position(|m| m == mount) {
            free.remove(at);
        }
    }
    free.retain(|m| places(part).contains(&m.as_str()));
    free.dedup();
    Ok(free)
}

/// Where an accessory can go. Empty: it takes no place.
pub fn places(part: &OwnedItem) -> Vec<&str> {
    let places = part.data.get("mounts").and_then(|m| m.as_array());
    let places = places.into_iter().flatten();
    places.filter_map(|m| m.as_str()).collect()
}

fn weapon_problems(weapon: &OwnedItem, rules: &ItemRules, out: &mut Vec<Said>) {
    let mut taken: Vec<&str> = vec![];
    for part in weapon.children.iter().filter(|c| !c.included) {
        if places(part).is_empty() {
            continue;
        }
        let Some(mounts) = &rules.mounts else {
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
    for item in items {
        match rules(item) {
            Ok(rules) if item.kind == "weapons/weapons" => weapon_problems(item, &rules, &mut out),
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
