//! What can go in a vehicle, and weapon mounts, which are put together from parts.

use personafix_core::engine::{
    expr::{self, ExprError, Legality},
    fit::vehicles as fit,
    requirements::details_match,
    vehicles as rules,
};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{OwnedItem, find_mut},
};
use serde::Serialize;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    shop::{self, Listing, text},
};

/// What a mount is made of besides its size.
const OPTIONS: [&str; 3] = ["Visibility", "Flexibility", "Control"];

/// What can be chosen for one part of a mount.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MountOption {
    pub part: String,
    pub names: Vec<String>,
}

/// The vehicle something is in, or the item itself if it is one.
pub(crate) fn vehicle_of<'a>(items: &'a [OwnedItem], id: &str) -> Option<&'a OwnedItem> {
    fn holds(item: &OwnedItem, id: &str) -> bool {
        item.id == id || item.children.iter().any(|c| holds(c, id))
    }
    let item = items.iter().find(|i| holds(i, id))?;
    match item.kind == rules::VEHICLE {
        true => Some(item),
        false => vehicle_of(&item.children, id),
    }
}

/// What an entry says about the vehicle it is for.
fn suits(part: &Value, vehicle: &OwnedItem, edition: Edition) -> bool {
    let limit = |field: &str| {
        part.pointer(&format!("/required/{field}"))
            .map(|v| v.as_str())
    };
    let number = |field: &str| limit(field).and_then(|v| v?.trim().parse::<f64>().ok());
    let details = |list: &str| part.pointer(&format!("/{list}/vehicledetails"));
    let known = rules::variables(vehicle, edition, None);
    let is = |name: &str| {
        known
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(0.0, |(_, v)| *v)
    };
    details("required").is_none_or(|d| details_match(d, Some(&vehicle.data)))
        && !details("forbidden").is_some_and(|d| details_match(d, Some(&vehicle.data)))
        && number("bodymin").is_none_or(|n| is("Body") >= n)
        && number("bodymax").is_none_or(|n| is("Body") <= n)
        && number("pilotmin").is_none_or(|n| is("Pilot") >= n)
}

/// Texts of an element that may be repeated.
fn texts(node: Option<&Value>) -> Vec<&str> {
    match node {
        Some(Value::Array(all)) => all.iter().filter_map(Value::as_str).collect(),
        other => other.and_then(Value::as_str).into_iter().collect(),
    }
}

fn goes_in(
    kind: &str,
    part: &Value,
    holder: &OwnedItem,
    vehicle: Option<&OwnedItem>,
    edition: Edition,
) -> bool {
    let category = text(part, "category");
    let for_vehicle = || vehicle.is_none_or(|v| suits(part, v, edition));
    match (kind, holder.kind.as_str()) {
        ("vehicles/weaponmounts", _) => category == "Size" && for_vehicle(),
        // SR4's special ones are for the game master.
        ("vehicles/mods" | "vehicles/weaponmountmods", _) => category != "Special" && for_vehicle(),
        ("weapons/weapons", "vehicles/mods" | "vehicles/weaponmounts") => {
            fit::takes(holder).is_some_and(|t| t.allows(part))
        }
        ("cyberware/cyberwares", "vehicles/mods") => {
            let taken = holder.data.pointer("/subsystems/subsystem");
            texts(taken).contains(&category)
        }
        ("gear/gears", "gear/gears") => {
            let taken = texts(holder.data.get("addoncategory"));
            let needs = part.pointer("/required/geardetails");
            (taken.is_empty() || taken.contains(&category))
                && needs.is_none_or(|d| details_match(d, Some(&holder.data)))
        }
        ("gear/gears", rules::VEHICLE) => {
            // Sensor functions go in the vehicle's sensor.
            let needs = part.pointer("/required/geardetails");
            category != "Sensor Functions"
                && needs.is_none_or(|d| details_match(d, Some(&holder.data)))
        }
        _ => true,
    }
}

/// Everything of one kind that can go in this item.
pub async fn list_parts(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    kind: &str,
    holder: &str,
) -> DataResult<Vec<Listing>> {
    let mut items = draft.items.clone();
    let held = find_mut(&mut items, holder)
        .ok_or_else(|| DataError::Invalid("the item it would go in isn't there any more".into()))?;
    let vehicle = vehicle_of(&draft.items, holder);
    let all = shop::catalogue(pool, draft.edition, kind).await?;
    let fits = all
        .into_iter()
        .filter(|(_, data)| goes_in(kind, data, held, vehicle, draft.edition));
    Ok(fits.map(|(listing, _)| listing).collect())
}

/// The parts of every mount, by category.
async fn mount_parts(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<(String, Value)>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, data_json FROM catalog
         WHERE edition = ? AND kind = 'vehicles/weaponmounts' ORDER BY rowid",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let read = |(id, json): (String, String)| {
        let data = serde_json::from_str(&json);
        data.map(|data| (id, data))
            .map_err(|e| DataError::Invalid(format!("weapon mounts: {e}")))
    };
    rows.into_iter().map(read).collect()
}

fn named<'a>(
    parts: &'a [(String, Value)],
    category: &str,
    name: &str,
) -> DataResult<&'a (String, Value)> {
    let found = parts
        .iter()
        .find(|(_, p)| text(p, "category") == category && text(p, "name") == name);
    found.ok_or_else(|| DataError::Invalid(format!("no {category} '{name}' for weapon mounts")))
}

fn allowed(size: &Value, part: &str, option: &Value, vehicle: Option<&OwnedItem>) -> bool {
    let listed = |list: &str| {
        let path = format!("/{list}/weaponmountdetails/{}", part.to_lowercase());
        size.pointer(&path).map(|names| texts(Some(names)))
    };
    let name = text(option, "name");
    text(option, "category") == part
        && listed("required").is_none_or(|names| names.contains(&name))
        && !listed("forbidden").is_some_and(|names| names.contains(&name))
        && vehicle.is_none_or(|v| suits(option, v, Edition::SR5))
}

/// What a mount of this size can be made of, in this vehicle.
pub async fn mount_options(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    size: &str,
    holder: Option<&str>,
) -> DataResult<Vec<MountOption>> {
    let parts = mount_parts(pool, draft.edition).await?;
    let (_, size) = named(&parts, "Size", size)?;
    let vehicle = holder.and_then(|id| vehicle_of(&draft.items, id));
    let option = |part: &&str| MountOption {
        part: part.to_string(),
        names: parts
            .iter()
            .filter(|(_, o)| allowed(size, part, o, vehicle))
            .map(|(_, o)| text(o, "name").to_string())
            .collect(),
    };
    Ok(OPTIONS.iter().map(option).collect())
}

fn part(id: String, entry: &(String, Value), included: bool) -> OwnedItem {
    OwnedItem {
        id,
        kind: rules::MOUNT.to_string(),
        catalog_id: entry.0.clone(),
        name: text(&entry.1, "name").to_string(),
        included,
        data: entry.1.clone(),
        ..Default::default()
    }
}

/// The parts of a mount to buy. `choice` lists the options by name; one that is left out is the
/// first allowed. Returns what was chosen with them.
pub async fn build_mount(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    size: &str,
    holder: Option<&str>,
    choice: &str,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<(String, Vec<OwnedItem>)> {
    let parts = mount_parts(pool, draft.edition).await?;
    if named(&parts, "Size", size).is_err() {
        return Ok((String::new(), vec![]));
    }
    let wanted: Vec<_> = choice
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    let options = mount_options(pool, draft, size, holder).await?;
    if let Some(odd) = wanted
        .iter()
        .find(|w| !options.iter().any(|o| o.names.iter().any(|n| n == *w)))
    {
        return Err(DataError::Invalid(format!(
            "a {size} mount can't be {odd} here"
        )));
    }
    let mut out = vec![];
    for (at, option) in options.iter().enumerate() {
        // In order, since "None" can be meant for any of them.
        let by_place = wanted
            .get(at)
            .filter(|w| option.names.iter().any(|n| n == *w));
        let anywhere = || wanted.iter().find(|w| option.names.iter().any(|n| n == *w));
        let name = by_place.or_else(anywhere).map(|w| w.to_string());
        let name = name
            .or_else(|| option.names.first().cloned())
            .ok_or_else(|| {
                DataError::Invalid(format!(
                    "no {} suits a {size} mount here",
                    option.part.to_lowercase()
                ))
            })?;
        out.push(part(new_id(), named(&parts, &option.part, &name)?, false));
    }
    let names: Vec<_> = out
        .iter()
        .map(|o| o.name.as_str())
        .filter(|n| *n != "None")
        .collect();
    Ok((names.join(", "), out))
}

/// The weapon mounts a vehicle is sold with. Its data names the parts of each.
pub async fn included_mounts(
    pool: &SqlitePool,
    edition: Edition,
    data: &Value,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<Vec<OwnedItem>> {
    let mounts = match data.pointer("/weaponmounts/weaponmount") {
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
        None => return Ok(vec![]),
    };
    let parts = mount_parts(pool, edition).await?;
    let mut out = vec![];
    for m in mounts {
        let mut mount = part(new_id(), named(&parts, "Size", text(m, "size"))?, true);
        let mut chosen = vec![];
        for category in OPTIONS {
            let name = text(m, &category.to_lowercase());
            if name.is_empty() {
                continue;
            }
            if name != "None" {
                chosen.push(name);
            }
            mount
                .children
                .push(part(new_id(), named(&parts, category, name)?, true));
        }
        mount.choice = chosen.join(", ");
        if let Some(weapons) = m.get("allowedweapons") {
            mount.data["allowedweapons"] = weapons.clone();
        }
        for name in texts(m.pointer("/mods/mod")) {
            let kind = "vehicles/weaponmountmods";
            let (catalog_id, data) = shop::entry(pool, edition, kind, name).await?;
            mount.children.push(OwnedItem {
                id: new_id(),
                kind: kind.to_string(),
                catalog_id,
                name: name.to_string(),
                included: true,
                data,
                ..Default::default()
            });
        }
        out.push(mount);
    }
    Ok(out)
}

/// A mount's options add to the availability of its size.
pub(crate) fn availability(
    item: &OwnedItem,
    vehicle: Option<&OwnedItem>,
    edition: Edition,
) -> Result<String, ExprError> {
    let mut vars = match vehicle {
        Some(vehicle) => rules::variables(vehicle, edition, None).to_vec(),
        None => vec![],
    };
    vars.push(("Rating", item.rating.into()));
    let mut out = expr::availability(item.field("avail"), vars.as_slice())?;
    if item.kind == rules::MOUNT {
        for option in item.children.iter().filter(|c| c.kind == rules::MOUNT) {
            let more = expr::availability(option.field("avail"), vars.as_slice())?;
            out.value += more.value;
            out.legality = match (out.legality, more.legality) {
                (Legality::Forbidden, _) | (_, Legality::Forbidden) => Legality::Forbidden,
                (Legality::Restricted, _) | (_, Legality::Restricted) => Legality::Restricted,
                _ => Legality::Legal,
            };
        }
    }
    let letter = match out.legality {
        Legality::Legal => "",
        Legality::Restricted => "R",
        Legality::Forbidden => "F",
    };
    Ok(format!("{}{letter}", out.value))
}

/// Puts the weapons a vehicle is sold with in its mounts: the first free one that takes it, or
/// else any free one. What is left stays with the vehicle.
pub fn arm(parts: &mut Vec<OwnedItem>) {
    let (weapons, mut rest): (Vec<_>, Vec<_>) = parts
        .drain(..)
        .partition(|p| p.kind == "weapons/weapons" && p.included);
    for weapon in weapons {
        let free = |p: &OwnedItem| {
            let taken = p.children.iter().any(|c| c.kind == "weapons/weapons");
            fit::takes(p).filter(|_| !taken)
        };
        let right = |p: &OwnedItem| free(p).is_some_and(|t| t.allows(&weapon.data));
        let at = rest.iter().position(right);
        match at.or_else(|| rest.iter().position(|p| free(p).is_some())) {
            Some(at) => rest[at].children.push(weapon),
            None => rest.push(weapon),
        }
    }
    *parts = rest;
}

#[cfg(test)]
mod tests;
