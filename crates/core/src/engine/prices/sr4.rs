//! SR4 prices: `docs/parity/costs-sr4.md`.

use super::{GEAR, Modifiers, Price, WARE, WEAPONS, children, formula, number};
use crate::engine::{fit, vehicles};
use crate::model::items::OwnedItem;

/// Nearest whole number, halves to the even one.
fn even(x: f64) -> f64 {
    x.round_ties_even()
}

/// Rounds up, ignoring what floating point adds.
fn up(x: f64) -> f64 {
    ((x * 1e6).round() / 1e6).ceil()
}

fn discount(item: &OwnedItem, price: f64) -> f64 {
    match item.discounted {
        true => even(price * 0.9),
        false => price,
    }
}

fn rating(item: &OwnedItem) -> f64 {
    f64::from(item.rating)
}

pub fn total(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    match item.kind.as_str() {
        "cyberware/cyberwares" | "bioware/biowares" => ware(item, modifiers),
        "gear/gears" => gear(item, None),
        "weapons/weapons" => weapon(item, modifiers),
        // Taken off a weapon.
        "weapons/accessories" => {
            let own = formula(item, &item.cost(), &[("Rating", rating(item))])?;
            Ok(discount(item, own) + carried(item)?)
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

fn carried(item: &OwnedItem) -> Price {
    sum(children(item, &GEAR).map(|g| gear(g, None)))
}

/// Price after the grade.
fn graded(item: &OwnedItem) -> Price {
    let raw = formula(item, &item.cost(), &[("Rating", rating(item))])?;
    Ok(even(raw * item.grade.as_ref().map_or(1.0, |g| g.cost)))
}

fn ware(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let own = graded(item)?;
    let mut subtotal = discount(item, own) + carried(item)?;
    // Only what is directly in it is charged for; that includes nothing further inside.
    for part in children(item, &WARE) {
        if part.field("capacity") != "[*]" {
            let price = match part.cost().strip_prefix('*') {
                Some(factor) => {
                    let factor = formula(part, factor, &[("Rating", rating(part))])?;
                    even(own * (factor - 1.0))
                }
                None => graded(part)?,
            };
            subtotal += discount(part, price);
        }
        subtotal += carried(part)?;
    }
    let category = item.field("category");
    let mut factor = 1.0;
    if item.file() == "bioware" {
        if category.starts_with("Genetech") {
            factor -= modifiers
                .genetech
                .iter()
                .map(|m| 1.0 - m / 100.0)
                .sum::<f64>();
        }
        if category == "Genetech: Transgenics" {
            factor -= modifiers
                .transgenics
                .iter()
                .map(|m| 1.0 - m / 100.0)
                .sum::<f64>();
        }
    }
    if item.field("suite") == "True" {
        factor *= 0.9;
    }
    Ok(even((subtotal * factor * 100.0).round() / 100.0))
}

/// The gear something is fitted in: what it costs, and what it does to the price of its parts.
#[derive(Clone, Copy)]
struct Holder {
    cost: f64,
    multiplier: f64,
}

fn gear(item: &OwnedItem, holder: Option<Holder>) -> Price {
    let price = item.cost();
    let text = match &*price {
        "" if item.rating <= 3 => item.field("cost3"),
        "" if item.rating <= 6 => item.field("cost6"),
        "" => item.field("cost10"),
        text => text,
    };
    let vars = [
        ("Rating", rating(item)),
        ("Gear Cost", holder.map_or(0.0, |h| h.cost)),
    ];
    let unit = up(formula(item, text, &vars)?);
    let per = number(item, "costfor", 1.0)?.max(1.0);
    let multiplier = holder.map_or(1.0, |h| h.multiplier);
    let inside = Holder {
        cost: (unit * item.quantity / per).trunc(),
        multiplier: number(item, "childcostmultiplier", 1.0)?,
    };
    let parts = sum(children(item, &GEAR).map(|g| gear(g, Some(inside))))?;
    let own = (discount(item, unit) * item.quantity * multiplier / per).trunc();
    Ok(own + parts * item.quantity)
}

/// What a mod costs more for coming after the slots were full (Arsenal p. 129).
const OVERMODIFIED: f64 = 2.0;

fn late(m: &OwnedItem, beyond: &[&OwnedItem]) -> f64 {
    let is = beyond.iter().any(|late| std::ptr::eq(*late, m));
    if is { OVERMODIFIED } else { 1.0 }
}

fn weapon(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let beyond = match modifiers.overmodified {
        true => fit::weapons::beyond(item).map_err(|e| e.to_string())?,
        false => vec![],
    };
    let cost = formula(item, &item.cost(), &[])?;
    let vintage = children(item, &["weapons/mods"]).try_fold(1.0, |found, m| {
        let accessories = number(m, "accessorycostmultiplier", 1.0)?;
        let mods = number(m, "modcostmultiplier", 1.0)?;
        Ok::<_, String>(if accessories > 1.0 || mods > 1.0 {
            accessories
        } else {
            found
        })
    })?;
    let mut mods = 0.0;
    let mut of_total = vec![];
    for m in children(item, &["weapons/mods"]).filter(|m| !m.included) {
        match &*m.cost() {
            text if text.starts_with("Total Cost") => of_total.push(m),
            text => {
                let vars = [("Rating", rating(m)), ("Weapon Cost", cost)];
                mods += discount(m, formula(m, text, &vars)? * vintage) * late(m, &beyond);
            }
        }
    }
    let with_mods = cost + mods;
    let mut total = discount(item, cost) + mods;
    for m in of_total {
        total +=
            discount(m, formula(m, &m.cost(), &[("Total Cost", with_mods)])?) * late(m, &beyond);
    }
    for a in children(item, &["weapons/accessories"]).filter(|a| !a.included) {
        let vars = [("Rating", rating(a)), ("Weapon Cost", cost)];
        total += discount(a, formula(a, &a.cost(), &vars)? * vintage) + carried(a)?;
    }
    // The gear or augmentation it is part of was already charged for.
    let category = item.field("category");
    if category.starts_with("Cyberware") || category == "Gear" {
        total -= cost;
    }
    Ok(total + sum(children(item, &WEAPONS).map(|w| weapon(w, modifiers)))?)
}

fn armor(item: &OwnedItem) -> Price {
    let cost = formula(item, &item.cost(), &[])?;
    let mods = children(item, &["armor/mods"]).map(|m| {
        let vars = [("Rating", rating(m)), ("Armor Cost", cost)];
        Ok(discount(m, up(formula(m, &m.cost(), &vars)?)))
    });
    Ok(discount(item, cost) + sum(mods)? + carried(item)?)
}

fn vehicle(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let beyond = match modifiers.overmodified {
        true => vehicles::beyond(item).map_err(|e| e.to_string())?,
        false => vec![],
    };
    let cost = formula(item, &item.cost(), &[])?;
    let body = match number(item, "body", 0.0)? {
        0.0 => 2.0,
        body => body,
    };
    // "10/25": walking and running.
    let mut accel = item
        .field("accel")
        .split('/')
        .map(|a| a.trim().parse().unwrap_or(0.0));
    let walking = accel.next().unwrap_or(0.0);
    let running = accel.next().unwrap_or(walking);
    let mut total = discount(item, cost) + carried(item)?;
    for m in children(item, &["vehicles/mods"]) {
        if !m.included {
            let vars = [
                ("Rating", rating(m)),
                ("Vehicle Cost", cost),
                ("Body", body),
                ("Speed", number(item, "speed", 0.0)?),
                ("Accel", walking),
                ("Accel Running", running),
            ];
            let text = &m.cost().replace("Accel(Running)", "Accel Running");
            total += discount(m, even(formula(m, text, &vars)?)) * late(m, &beyond);
        }
        total += sum(children(m, &WEAPONS).map(|w| weapon(w, modifiers)))?;
        total += sum(children(m, &WARE).map(|w| ware(w, modifiers)))?;
    }
    Ok(total)
}

fn lifestyle(item: &OwnedItem, modifiers: &Modifiers) -> Price {
    let funded = modifiers.trust_fund.as_ref();
    // Parts that were bought for good are paid once (Runner's Companion p. 159).
    let once = number(item, "boughtcost", 0.0)?;
    if funded.is_some_and(|(_, id)| !id.is_empty() && *id == item.id) {
        return Ok(once);
    }
    let standard = matches!(item.field("type"), "" | "Standard");
    let changes = modifiers.lifestyles.iter();
    let percent: f64 = changes
        .filter(|c| standard || !c.basic)
        .map(|c| c.percent)
        .sum();
    let monthly = formula(item, &item.cost(), &[])?
        * (1.0 + percent / 100.0)
        * (1.0 + 0.1 * number(item, "roommates", 0.0)?)
        * (number(item, "percentage", 100.0)? / 100.0);
    Ok(even(monthly) * number(item, "months", 1.0)? + once)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::prices::LifestyleChange;
    use crate::model::items::Grade;
    use serde_json::{Value, json};

    fn item(kind: &str, data: Value, children: Vec<OwnedItem>) -> OwnedItem {
        OwnedItem {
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
    fn ammunition_is_sold_in_packs() {
        let mut ammo = item("gear/gears", json!({"cost": "50", "costfor": "10"}), vec![]);
        ammo.quantity = 100.0;
        assert_eq!(price(&ammo), 500.0);
        ammo.discounted = true;
        assert_eq!(price(&ammo), 450.0);
    }

    #[test]
    fn parts_in_gear_are_bought_for_each() {
        let plugin = item("gear/gears", json!({"cost": "Gear Cost * 0.2"}), vec![]);
        let agent = item(
            "gear/gears",
            json!({"cost": "", "cost3": "500"}),
            vec![plugin],
        );
        assert_eq!(price(&agent), 600.0);
    }

    #[test]
    fn augmentations_have_grades_suites_and_built_in_parts() {
        let grade = Some(Grade {
            name: "Alphaware".to_string(),
            cost: 2.0,
            essence: 0.8,
            ..Default::default()
        });
        let kind = "cyberware/cyberwares";
        let mut strong = item(
            kind,
            json!({"cost": "Rating * 100", "capacity": "[1]"}),
            vec![],
        );
        strong.rating = 3;
        let built_in = item(kind, json!({"cost": "900", "capacity": "[*]"}), vec![]);
        let extra = item(kind, json!({"cost": "*1.1", "capacity": "[0]"}), vec![]);
        let mut arm = item(kind, json!({"cost": "1000"}), vec![strong, built_in, extra]);
        arm.grade = grade;
        assert_eq!(price(&arm), 2000.0 + 300.0 + 200.0);
        arm.data["suite"] = json!("True");
        assert_eq!(price(&arm), 2250.0);
    }

    #[test]
    fn genetic_work_gets_cheaper() {
        let data = json!({"cost": "1000", "category": "Genetech: Transgenics"});
        let gene = item("bioware/biowares", data, vec![]);
        let mut modifiers = Modifiers {
            genetech: vec![80.0],
            ..Default::default()
        };
        assert_eq!(total(&gene, &modifiers), Ok(800.0));
        modifiers.transgenics = vec![80.0];
        assert_eq!(total(&gene, &modifiers), Ok(600.0));
    }

    #[test]
    fn weapons_charge_for_what_did_not_come_with_them() {
        let mut sight = item("weapons/accessories", json!({"cost": "150"}), vec![]);
        let double = item(
            "weapons/accessories",
            json!({"cost": "Weapon Cost"}),
            vec![],
        );
        let custom = item("weapons/mods", json!({"cost": "Total Cost * 1"}), vec![]);
        let stock = item("weapons/mods", json!({"cost": "100"}), vec![]);
        let parts = vec![sight.clone(), double, custom, stock];
        let mut gun = item("weapons/weapons", json!({"cost": "400"}), parts);
        // 400 + 150 + 400 + (400 + 100) + 100
        assert_eq!(price(&gun), 1550.0);
        sight.included = true;
        gun.children[0] = sight;
        assert_eq!(price(&gun), 1400.0);
        gun.data["category"] = json!("Cyberware Clubs");
        assert_eq!(price(&gun), 1000.0);
    }

    #[test]
    fn arsenal_p129_mods_beyond_the_slots_cost_twice_as_much() {
        let own = |kind: &str| item(kind, json!({"cost": "100", "slots": "4"}), vec![]);
        let gun = json!({"cost": "1000"});
        let car = json!({"cost": "1000", "body": "6"});
        let lax = Modifiers {
            overmodified: true,
            ..Default::default()
        };
        for (kind, mods, data) in [
            ("weapons/weapons", "weapons/mods", gun),
            ("vehicles/vehicles", "vehicles/mods", car),
        ] {
            let one = item(kind, data.clone(), vec![own(mods)]);
            let two = item(kind, data, vec![own(mods), own(mods)]);
            assert_eq!(total(&one, &lax), Ok(1100.0), "{kind}");
            assert_eq!(total(&two, &lax), Ok(1300.0), "{kind}");
            assert_eq!(total(&two, &Modifiers::default()), Ok(1200.0), "{kind}");
        }
    }

    #[test]
    fn vehicle_mods_scale_with_the_vehicle() {
        let mut mods = item(
            "vehicles/mods",
            json!({"cost": "Body * Rating * 100"}),
            vec![],
        );
        mods.rating = 2;
        let car = json!({"cost": "10000", "body": "0"});
        // A vehicle without Body counts as 2.
        assert_eq!(price(&item("vehicles/vehicles", car, vec![mods])), 10_400.0);
    }

    #[test]
    fn lifestyles_are_paid_by_the_month() {
        let data = json!({"cost": "2000", "months": "2", "roommates": "1", "percentage": "50"});
        let home = item("lifestyles/lifestyles", data, vec![]);
        let modifiers = Modifiers {
            lifestyles: vec![LifestyleChange {
                percent: 10.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(total(&home, &modifiers), Ok(2420.0));
        let mut partly = home.clone();
        partly.data["boughtcost"] = json!("7000");
        assert_eq!(total(&partly, &modifiers), Ok(9420.0));
    }

    #[test]
    fn a_price_that_cannot_be_read_is_an_error() {
        let odd = item("gear/gears", json!({"cost": "Moon * 2"}), vec![]);
        assert!(total(&odd, &Modifiers::default()).is_err());
    }
}
