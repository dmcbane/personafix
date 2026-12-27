//! SR5 prices: `docs/parity/costs-sr5.md`. Nothing is rounded.

use super::{GEAR, LifestyleChange, Modifiers, Price, WARE, WEAPONS, children, formula, number};
use crate::model::items::OwnedItem;

const MOUNTS: [&str; 1] = ["vehicles/weaponmounts"];
const VEHICLE_MODS: [&str; 2] = ["vehicles/mods", "vehicles/weaponmountmods"];
const WEEKS_PER_MONTH: f64 = 4.348_12;

pub fn total(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    match item.kind.as_str() {
        "cyberware/cyberwares" | "bioware/biowares" => {
            let (agility, strength) = modifiers.limb_max.unwrap_or((f64::MAX, f64::MAX));
            let limb = Limb {
                min: (3.0, 3.0),
                max: (agility, strength),
            };
            ware(item, limb, modifiers)
        }
        "gear/gears" | "drugs/drugs" => gear(item, None, 0.0),
        "weapons/weapons" => weapon(item),
        // Taken off a weapon.
        "weapons/accessories" => {
            let rated = [("Rating", f64::from(item.rating))];
            let own = formula(item, &item.cost(), &rated)? * discount(item);
            let carried = sum(children(item, &GEAR).map(|g| gear(g, None, 0.0)))?;
            Ok(own + carried)
        }
        "armor/armors" => armor(item),
        "vehicles/vehicles" => vehicle(item, modifiers),
        "lifestyles/lifestyles" => lifestyle(item, modifiers),
        // Things learned, not bought.
        kind if [
            "martialarts/",
            "metamagic/",
            "traditions/",
            "powers/",
            "critterpowers/",
            "mentors/",
            "streams/",
            "echoes/",
            "paragons/",
            "custom/",
            "programs/",
        ]
        .iter()
        .any(|k| kind.starts_with(k)) =>
        {
            Ok(0.0)
        }
        kind => Err(format!("{}: {kind} has no price of its own", item.name)),
    }
}

fn sum(prices: impl Iterator<Item = Price>) -> Price {
    prices.sum()
}

fn discount(item: &OwnedItem) -> f64 {
    if item.discounted { 0.9 } else { 1.0 }
}

fn has(item: &OwnedItem, flag: &str) -> bool {
    item.field(flag) == "True"
}

/// The rating, held to the limits saved with the item. `blank` is the maximum if none was saved.
/// Items bought here have no saved limits, because buying checked the rating.
fn rating(item: &OwnedItem, blank: f64, vars: &[(&str, f64)]) -> Result<f64, String> {
    let rated = f64::from(item.rating);
    if item.data.get("maxrating").is_none() {
        return Ok(rated);
    }
    let max = match item.field("maxrating") {
        "" => blank,
        text => formula(item, text, vars)?,
    };
    Ok(rated.min(max))
}

// -- Augmentations --

/// Agility and Strength limits of the limb something is built into.
#[derive(Clone, Copy)]
struct Limb {
    min: (f64, f64),
    max: (f64, f64),
}

/// What a part's price can refer to.
#[derive(Clone, Copy, Default)]
struct Holder {
    cost: f64,
    gear: f64,
}

fn ware(root: &OwnedItem, limb: Limb, modifiers: &Modifiers) -> Price {
    // The outermost item's grade prices everything in it.
    let grade = root.grade.as_ref().map_or(1.0, |g| g.cost);
    let suite = if has(root, "suite") { 0.9 } else { 1.0 };
    Ok(ware_part(root, grade, Holder::default(), limb, modifiers)? * suite)
}

fn ware_part(
    item: &OwnedItem,
    grade: f64,
    holder: Holder,
    limb: Limb,
    modifiers: &Modifiers,
) -> Price {
    let limits = [
        ("AGIMinimum", limb.min.0),
        ("STRMinimum", limb.min.1),
        ("AGIMaximum", limb.max.0),
        ("STRMaximum", limb.max.1),
        // How older files spell them.
        ("MinimumAGI", limb.min.0),
        ("MinimumSTR", limb.min.1),
        ("MaximumAGI", limb.max.0),
        ("MaximumSTR", limb.max.1),
    ];
    let rated = rating(item, 0.0, &limits)?;
    let lowest = match item.field("minrating") {
        "" if rated > 0.0 => 1.0,
        "" => 0.0,
        text => formula(item, text, &limits)?,
    };
    let rated = rated.max(lowest);

    let mut inside = Holder::default();
    for g in children(item, &GEAR) {
        inside.gear += pack(g, None, 0.0)?;
    }
    let text = item.cost();
    let text = &*text;
    let multiple = text.strip_prefix('*');
    let vars = [
        ("Rating", rated),
        ("MinRating", lowest),
        ("Parent Cost", holder.cost),
        ("Gear Cost", inside.gear),
        ("Parent Gear Cost", holder.gear),
    ];
    if let Some(factor) = multiple {
        return Ok(holder.cost * (formula(item, factor, &vars)? - 1.0) * discount(item));
    }
    inside.cost = formula(item, text, &vars)?;

    let mut own = inside.cost * grade * discount(item);
    if item.data.get("isgeneware").is_some_and(|v| v != "False") {
        let off = modifiers.genetech.iter().map(|m| 1.0 - m / 100.0);
        own *= 1.0 - off.sum::<f64>();
    }
    let mut limb = limb;
    if item.field("category") == "Cyberlimb" || !item.field("limbslot").is_empty() {
        limb.min = (
            number(item, "minagility", 3.0)?,
            number(item, "minstrength", 3.0)?,
        );
    }
    let parts = children(item, &WARE).filter(|p| p.field("capacity") != "[*]");
    let parts = sum(parts.map(|p| ware_part(p, grade, inside, limb, modifiers)))?;
    let carried = sum(children(item, &GEAR).map(|g| gear(g, None, rated)))?;
    Ok(own + parts + carried)
}

// -- Gear --

#[derive(Clone, Copy)]
struct GearHolder {
    /// Price of one, and of all of it.
    unit: f64,
    pack: f64,
    rating: f64,
    multiplier: f64,
}

fn gear_rating(item: &OwnedItem, holder_rating: f64) -> Result<f64, String> {
    let vars = [("Parent Rating", holder_rating), ("Rating", holder_rating)];
    let rated = rating(item, 0.0, &vars)?;
    if item.data.get("maxrating").is_none() {
        return Ok(rated);
    }
    let lowest = match item.field("minrating") {
        "" => 0.0,
        text => formula(item, text, &vars)?,
    };
    let rateable = !matches!(item.field("maxrating"), "" | "0");
    Ok(rated.max(if rateable { lowest.max(1.0) } else { lowest }))
}

/// Price of one.
fn unit(item: &OwnedItem, holder: Option<GearHolder>, holder_rating: f64) -> Price {
    let text = item.cost();
    let text = &*text;
    let rated = gear_rating(item, holder_rating)?;
    // Parts are only looked at when the formula asks, as their prices may ask about this one.
    let parts = match text.contains("Children Cost") {
        true => sum(children(item, &GEAR).map(|g| pack(g, None, rated)))?,
        false => 0.0,
    };
    let vars = [
        ("Rating", rated),
        ("Parent Rating", holder_rating),
        ("Parent Cost", holder.map_or(0.0, |h| h.unit)),
        ("Gear Cost", holder.map_or(0.0, |h| h.pack)),
        ("Children Cost", parts),
    ];
    Ok(formula(item, text, &vars)? * discount(item))
}

fn packs(item: &OwnedItem) -> Price {
    let per = number(item, "costfor", 1.0)?;
    Ok(item.quantity / if per > 0.0 { per } else { 1.0 })
}

/// Price of all of it, without what is in it.
fn pack(item: &OwnedItem, holder: Option<GearHolder>, holder_rating: f64) -> Price {
    Ok(unit(item, holder, holder_rating)? * packs(item)?)
}

fn gear(item: &OwnedItem, holder: Option<GearHolder>, holder_rating: f64) -> Price {
    let holder_rating = holder.map_or(holder_rating, |h| h.rating);
    let unit = unit(item, holder, holder_rating)?;
    let inside = GearHolder {
        unit,
        pack: unit * packs(item)?,
        rating: gear_rating(item, holder_rating)?,
        multiplier: number(item, "childcostmultiplier", 1.0)?,
    };
    let parts = sum(children(item, &GEAR).map(|g| gear(g, Some(inside), 0.0)))?;
    Ok(inside.pack * holder.map_or(1.0, |h| h.multiplier) + parts * item.quantity)
}

// -- Weapons and armor --

fn weapon(item: &OwnedItem) -> Price {
    let rated = rating(item, f64::MAX, &[])?;
    let own = match item.field("category") {
        "Gear" => 0.0,
        _ => formula(item, &item.cost(), &[("Rating", rated)])? * discount(item),
    };
    let accessories = || children(item, &["weapons/accessories"]);
    let mut dearer = 0.0;
    for a in accessories().filter(|a| a.equipped) {
        match number(a, "accessorycostmultiplier", 1.0)? {
            1.0 => {}
            factor => dearer += factor,
        }
    }
    let factor = if dearer == 0.0 { 1.0 } else { dearer };
    let doubled: Vec<&str> = item.field("doubledcostweaponslots").split('/').collect();
    let doubling = |part: &OwnedItem| {
        let mounts = ["mount", "extramount"].map(|m| part.field(m));
        let twice = mounts
            .iter()
            .filter(|m| !m.is_empty() && doubled.contains(m));
        2f64.powi(twice.count() as i32)
    };
    let mut total = own;
    for a in accessories() {
        if !a.included {
            let vars = [("Rating", rating(a, f64::MAX, &[])?), ("Weapon Cost", own)];
            let price = formula(a, &a.cost(), &vars)?;
            total += price * discount(a) * factor * doubling(a);
        }
        total += sum(children(a, &GEAR).map(|g| gear(g, None, 0.0)))?;
    }
    for w in children(item, &WEAPONS) {
        total += weapon(w)? * doubling(w);
    }
    Ok(total)
}

fn armor(item: &OwnedItem) -> Price {
    let rated = rating(item, f64::MAX, &[])?;
    let own = formula(item, &item.cost(), &[("Rating", rated)])? * discount(item);
    let carried = |i: &OwnedItem, rated| sum(children(i, &GEAR).map(|g| gear(g, None, rated)));
    let mut total = own + carried(item, rated)?;
    for m in children(item, &["armor/mods"]) {
        let own_rating = rating(m, f64::MAX, &[])?;
        let vars = [
            ("Rating", own_rating),
            ("Armor Cost", own),
            ("Parent Cost", own),
            ("Armor Rating", rated),
        ];
        total += formula(m, &m.cost(), &vars)? * discount(m) + carried(m, own_rating)?;
    }
    Ok(total)
}

// -- Vehicles --

/// A vehicle's value; the first if it lists one for roads and one for rough ground.
fn stat(item: &OwnedItem, field: &str) -> Price {
    let text = item.field(field).split('/').next().unwrap_or("").trim();
    match text {
        "" => Ok(0.0),
        text => text
            .parse()
            .map_err(|_| format!("{}: {field} is '{text}'", item.name)),
    }
}

fn vehicle(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let dealer = if has(item, "dealerconnection") {
        0.9
    } else {
        1.0
    };
    let own = formula(item, &item.cost(), &[])? * discount(item) * dealer;
    let body = stat(item, "body")?;
    let seats = match item.field("seats") {
        "" => 0.0,
        text => formula(item, text, &[])?,
    };
    let acceleration = match item.field("accel") {
        "" => stat(item, "acceleration")?,
        _ => stat(item, "accel")?,
    };
    let stats = [
        ("Body", if body == 0.0 { 0.5 } else { body }),
        ("Handling", stat(item, "handling")?),
        ("Speed", stat(item, "speed")?),
        ("Acceleration", acceleration),
        ("Sensor", stat(item, "sensor")?),
        ("Armor", stat(item, "armor")?),
        ("Vehicle Cost", own),
        ("Cost", own),
    ];
    let limb = Limb {
        min: (stat(item, "pilot")?.max(1.0), body.max(1.0)),
        max: (f64::MAX, (2.0 * body).max(1.0)),
    };
    let modification = |m: &OwnedItem, holder: f64, slots: f64| -> Price {
        let mut price = 0.0;
        // Limits may be a number, or count wheels or seats.
        let rated = match item_limit(m) {
            Some("qty") | None => f64::from(m.rating),
            Some("Seats" | "seats") => f64::from(m.rating).min(seats),
            Some("Body" | "body") => f64::from(m.rating).min(body),
            Some(_) => rating(m, 0.0, &stats)?,
        };
        let mut vars = stats.to_vec();
        vars.extend([
            ("Rating", rated),
            ("Parent Cost", holder),
            ("Parent Slots", slots),
        ]);
        let full = formula(m, &m.cost(), &vars)?;
        if !m.included {
            price += full * discount(m);
        }
        price += sum(children(m, &WEAPONS).map(weapon))?;
        for w in children(m, &WARE) {
            let grade = w.grade.as_ref().map_or(1.0, |g| g.cost);
            let holder = Holder {
                cost: full,
                gear: 0.0,
            };
            price += ware_part(w, grade, holder, limb, modifiers)?;
        }
        Ok(price)
    };

    let mut total = own + sum(children(item, &GEAR).map(|g| gear(g, None, 0.0)))?;
    total += sum(children(item, &VEHICLE_MODS).map(|m| modification(m, own, 0.0)))?;
    for mount in children(item, &MOUNTS) {
        let mut price = 0.0;
        let parts = children(mount, &MOUNTS).chain([mount]);
        let slots = sum(parts.map(|p| stat(p, "slots")))?;
        if !(has(mount, "included") || mount.included || has(mount, "freecost")) {
            price = formula(mount, &mount.cost(), &stats)?;
            for option in children(mount, &MOUNTS).filter(|o| !o.included) {
                price += formula(option, &option.cost(), &stats)?;
            }
            price *= discount(mount);
        }
        total += price;
        total += sum(children(mount, &WEAPONS).map(weapon))?;
        total += sum(children(mount, &VEHICLE_MODS).map(|m| modification(m, price, slots)))?;
    }
    Ok(total)
}

fn item_limit(item: &OwnedItem) -> Option<&str> {
    item.data.get("maxrating")?;
    Some(item.field("maxrating"))
}

// -- Lifestyles --

fn base_name(item: &OwnedItem) -> &str {
    match item.field("baselifestyle") {
        "" => &item.name,
        name => name,
    }
}

/// Effects that count for one lifestyle go to the dearest it can be used for.
pub fn share_once(items: &[OwnedItem], modifiers: &Modifiers) -> Modifiers {
    let mut out = modifiers.clone();
    let (once, always): (Vec<_>, Vec<_>) = out.lifestyles.into_iter().partition(|c| c.once);
    out.lifestyles = always;
    let mut best: Option<(f64, &OwnedItem, &LifestyleChange)> = None;
    for item in items.iter().filter(|i| i.file() == "lifestyles") {
        let Some(change) = once.iter().find(|c| c.only == base_name(item)) else {
            continue;
        };
        // One that can't be priced is reported when it is added up.
        let price = lifestyle(item, &out).unwrap_or(0.0);
        if best.is_none_or(|(most, ..)| price > most) {
            best = Some((price, item, change));
        }
    }
    if let Some((level, paid_for)) = &mut out.trust_fund {
        let covered = match level {
            2 => &["Low"][..],
            3 => &["High"],
            // Called Middle in SR4.
            _ => &["Medium", "Middle"],
        };
        let homes = items.iter().filter(|i| i.file() == "lifestyles");
        // Files say which one it is. For one bought here, take the first it can pay for.
        let mut fits =
            homes.filter(|i| covered.contains(&base_name(i)) && i.field("trustfund") != "False");
        *paid_for = fits.next().map(|i| i.id.clone()).unwrap_or_default();
    }
    if let Some((_, item, change)) = best {
        out.lifestyles.push(LifestyleChange {
            only: item.id.clone(),
            once: true,
            ..change.clone()
        });
    }
    out
}

struct Extra {
    group: Group,
    cost: f64,
    multiplier: f64,
    base: f64,
}

#[derive(PartialEq)]
enum Group {
    Asset,
    Outing,
    Contract,
    Other,
}

fn extra(quality: &OwnedItem, lifestyle: &str) -> Result<Extra, String> {
    let kind = match quality.field("lifestylequalitytype") {
        "" => quality.field("category"),
        kind => kind,
    };
    let category = quality.field("category").to_string();
    let group = match kind {
        k if k.starts_with("Entertainment") && category.contains("Asset") => Group::Asset,
        k if k.starts_with("Entertainment") => Group::Outing,
        k if k.starts_with("Contract") => Group::Contract,
        _ => Group::Other,
    };
    // Bought with lifestyle points. Older files have another name for the flag.
    let points = match quality.data.get("uselpcost") {
        Some(_) => has(quality, "uselpcost"),
        None => has(quality, "contributetolimit"),
    };
    let mut allowed = quality.field("allowed").split(',').map(str::trim);
    let fits = allowed.any(|a| a == lifestyle || (a == "High" && lifestyle == "Hospitalized"));
    let free = has(quality, "free")
        || quality.field("lifestylequalitysource") == "BuiltIn"
        || (points && fits && group != Group::Other);
    if free {
        return Ok(Extra {
            group,
            cost: 0.0,
            multiplier: 1.0,
            base: 1.0,
        });
    }
    Ok(Extra {
        group,
        cost: formula(quality, &quality.cost(), &[])?,
        multiplier: 1.0 + number(quality, "multiplier", 0.0)? / 100.0,
        base: 1.0 + number(quality, "basemultiplier", 0.0)? / 100.0,
    })
}

fn lifestyle(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let base = base_name(item);
    let mut extras = vec![];
    for q in children(item, &["lifestyles/qualities"]) {
        extras.push(extra(q, base)?);
    }
    let of = |group: Group| extras.iter().filter(move |e| e.group == group);
    let cost = formula(item, &item.cost(), &[])?;

    let mut total = cost * extras.iter().map(|e| e.base).product::<f64>();
    let (mut levels, mut level_cost) = (0.0, 0.0);
    for aspect in ["area", "comforts", "security"] {
        let level = number(item, aspect, 0.0)?;
        levels += level;
        level_cost += level * number(item, &format!("costfor{aspect}"), 0.0)?;
    }
    total = total * (1.0 + 0.1 * levels) + level_cost;
    for group in [Group::Asset, Group::Other] {
        let (mut factor, mut flat) = (1.0, 0.0);
        for e in of(group) {
            factor *= e.multiplier;
            flat += e.cost;
        }
        total = total * factor + flat;
    }

    let roommates = number(item, "roommates", 0.0)?;
    total = (total * (1.0 + 0.1 * roommates)).max(0.0);
    let split = match (
        item.field("splitcostwithroommates"),
        item.field("primarytenant"),
    ) {
        ("", "") => true,
        ("", tenant) => tenant != "True",
        (split, _) => split == "True",
    };
    let funded = modifiers.trust_fund.as_ref();
    if funded.is_some_and(|(_, id)| !id.is_empty() && *id == item.id) {
        total = 0.0;
    } else if split {
        total /= roommates + 1.0;
    }

    // Dependents add up, as do the metatype's own; the rest multiply.
    let standard = matches!(item.field("type"), "" | "Standard");
    let (mut dependents, mut factor) = (0.0, 1.0);
    for c in &modifiers.lifestyles {
        let applies = match c.once {
            true => c.only == item.id,
            false => c.only.is_empty() || c.only == base,
        };
        if !applies || (c.basic && !standard) {
            continue;
        }
        if c.source.contains("Dependent") {
            dependents += c.percent;
        } else {
            factor *= 1.0 + c.percent / 100.0;
        }
    }
    total *= factor * (1.0 + dependents / 100.0);

    let (mut outing, mut flat, mut raised) = (1.0, 0.0, 1.0);
    for e in of(Group::Outing) {
        outing *= e.multiplier;
        flat += e.cost;
        raised *= e.base;
    }
    total = total * outing + flat;
    if raised != 1.0 {
        total += cost * raised;
    }
    total *= number(item, "percentage", 100.0)? / 100.0;

    // Contracts are priced by the month, whatever the lifestyle is paid by.
    let per_month = match item.field("increment") {
        // The game data writes it small, characters don't.
        "Day" | "day" => WEEKS_PER_MONTH * 7.0,
        "Week" | "week" => WEEKS_PER_MONTH,
        _ => 1.0,
    };
    total += of(Group::Contract).map(|e| e.cost).sum::<f64>() / per_month;
    Ok(total * number(item, "months", 1.0)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::prices::all;
    use crate::model::{edition::Edition, items::Grade};
    use serde_json::{Value, json};

    fn item(kind: &str, data: Value, children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
            id: "home".to_string(),
            kind: kind.to_string(),
            data,
            children,
            ..Default::default()
        }
    }

    fn price(item: &OwnedItem) -> f64 {
        total(item, &Modifiers::default()).unwrap()
    }

    #[test]
    fn limb_customization_starts_at_the_limbs_own_rating() {
        let ware = "cyberware/cyberwares";
        let custom = json!({
            "cost": "(Rating - MinRating + 1) * 5000",
            "minrating": "{AGIMinimum}+1", "maxrating": "{AGIMaximum}",
        });
        let mut agility = item(ware, custom, vec![]);
        agility.rating = 9;
        let data = json!({"cost": "15000", "category": "Cyberlimb"});
        let mut arm = item(ware, data, vec![agility]);
        arm.grade = Some(Grade {
            name: "Used".to_string(),
            cost: 0.75,
            essence: 1.25,
            ..Default::default()
        });
        let modifiers = Modifiers {
            limb_max: Some((6.0, 6.0)),
            ..Default::default()
        };
        // 9 is held to the character's 6: three steps from 3.
        assert_eq!(total(&arm, &modifiers), Ok((15_000.0 + 15_000.0) * 0.75));
    }

    #[test]
    fn gear_is_priced_by_the_pack_and_its_parts_by_the_piece() {
        let gear = "gear/gears";
        let half = item(gear, json!({"cost": "Parent Cost * -0.5"}), vec![]);
        let mut ammo = item(gear, json!({"cost": "100", "costfor": "10"}), vec![half]);
        ammo.quantity = 20.0;
        assert_eq!(price(&ammo), 200.0 - 50.0 * 20.0);
        let tenth = item(
            gear,
            json!({"cost": "Children Cost * 0.1"}),
            vec![item(gear, json!({"cost": "300"}), vec![])],
        );
        assert_eq!(price(&tenth), 330.0);
    }

    #[test]
    fn a_vintage_weapon_doubles_its_accessories() {
        let part = |data| item("weapons/accessories", data, vec![]);
        let vintage = part(json!({"cost": "Weapon Cost", "accessorycostmultiplier": "2"}));
        let sight = part(json!({"cost": "100"}));
        let mut stock = part(json!({"cost": "500"}));
        stock.included = true;
        let parts = vec![vintage, sight, stock];
        let gun = item("weapons/weapons", json!({"cost": "400"}), parts);
        assert_eq!(price(&gun), 400.0 + 800.0 + 200.0);
    }

    #[test]
    fn vehicle_discounts_multiply() {
        let data = json!({"cost": "1000", "body": "0", "dealerconnection": "True"});
        let mods = item("vehicles/mods", json!({"cost": "Body * 1000"}), vec![]);
        let mut car = item("vehicles/vehicles", data, vec![mods]);
        car.discounted = true;
        assert_eq!(price(&car), 810.0 + 500.0);
    }

    #[test]
    fn lifestyle_changes_multiply_but_dependents_add_up() {
        let data = json!({"cost": "1000", "baselifestyle": "Low", "months": "2"});
        let home = item("lifestyles/lifestyles", data, vec![]);
        let change = |percent, source: &str| LifestyleChange {
            percent,
            source: source.to_string(),
            ..Default::default()
        };
        let mut modifiers = Modifiers {
            lifestyles: vec![
                change(100.0, "Troll"),
                change(-10.0, "Beak"),
                change(10.0, "Dependent (Nuisance)"),
                change(20.0, "Dependent (Inconvenience)"),
            ],
            ..Default::default()
        };
        let expected = 1000.0 * 2.0 * 0.9 * 1.3 * 2.0;
        assert!((total(&home, &modifiers).unwrap() - expected).abs() < 1e-6);

        // Half off one Low lifestyle: the dearest.
        modifiers.lifestyles = vec![LifestyleChange {
            percent: -50.0,
            only: "Low".to_string(),
            once: true,
            ..Default::default()
        }];
        let mut cheap = home.clone();
        cheap.id = "cheap".to_string();
        cheap.data["cost"] = json!("400");
        let (cost, problems) = all(&[cheap, home], &modifiers, Edition::SR5);
        assert_eq!((cost, problems.len()), (800.0 + 1000.0, 0));
    }

    #[test]
    fn stolen_things_use_the_stolen_allowance_first() {
        let mut gun = item("weapons/weapons", json!({"cost": "400"}), vec![]);
        gun.data["stolen"] = json!("True");
        let modifiers = Modifiers {
            stolen_nuyen: 300.0,
            ..Default::default()
        };
        assert_eq!(all(&[gun], &modifiers, Edition::SR5).0, 100.0);
    }

    #[test]
    fn a_trust_fund_pays_for_one_lifestyle() {
        let home = |id: &str, base: &str| {
            let data = json!({"cost": "2000", "baselifestyle": base});
            let mut home = item("lifestyles/lifestyles", data, vec![]);
            home.id = id.to_string();
            home
        };
        let modifiers = Modifiers {
            trust_fund: Some((2, String::new())),
            ..Default::default()
        };
        let homes = [home("a", "Medium"), home("b", "Low"), home("c", "Low")];
        assert_eq!(all(&homes, &modifiers, Edition::SR5).0, 4000.0);
    }

    #[test]
    fn unknown_kinds_are_not_free() {
        let odd = item("odds/ends", json!({"cost": "5"}), vec![]);
        assert!(total(&odd, &Modifiers::default()).is_err());
    }
}
