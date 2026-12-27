//! Vehicles and drones that are driven, flown or left to themselves. p. 197-202, 295-303.
//! What the Matrix does with them is in `sr6_matrix::rigging`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    arms::{self, Sr6Weapon, User},
    bonuses::Bonuses,
    data::{number, rules, text},
};
use crate::model::said::{Said, k};
use crate::{engine::sr6_matrix::devices::Sr6Program, model::items::OwnedItem};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Vehicle {
    pub id: String,
    pub name: String,
    pub category: String,
    /// For display, in the order of the book.
    pub stats: Vec<Sr6Stat>,
    pub condition_monitor: i32,
    /// Damage of a crash, before what speed adds.
    pub ram: String,
    pub drivers: Vec<Sr6Driver>,
    pub weapons: Vec<Sr6Weapon>,
    pub parts: Vec<String>,
    // -- Filled in with the Matrix --
    /// Id of the console it is slaved to. "": none.
    pub console: String,
    /// Autosofts and programs in the drone itself, and room for them. None: it runs none.
    pub programs: Vec<Sr6Program>,
    pub slots: Option<i32>,
    /// None: it isn't a drone, or it is slaved to something.
    pub matrix: Option<Sr6DroneMatrix>,
}

/// A drone that hackers can get at directly.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6DroneMatrix {
    pub device_rating: i32,
    pub condition_monitor: i32,
    /// Dice against Matrix actions.
    pub defense: i32,
    pub defense_rating: i32,
    pub noise_reduction: i32,
    /// Boxes more from each attack that hits.
    pub more_damage: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Stat {
    pub name: String,
    pub value: String,
}

/// The character, or the drone itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Driver {
    /// Whether the drone does it alone. `tests` count its autosofts; the numbers here don't.
    pub itself: bool,
    pub attack_rating: i32,
    pub defense_rating: i32,
    /// To handle it and to avoid attacks. None: the character can't.
    pub handling: Option<i32>,
    /// To shoot. None: the character can't.
    pub shooting: Option<i32>,
    /// None: the character's own.
    pub initiative: Option<i32>,
    pub initiative_dice: i32,
    /// How the character drives it in VR: "remote" or "jumped in". "": in person or with AR.
    pub vr: String,
    /// By how much a control rig lowers the thresholds of its tests.
    pub easier: i32,
    /// What the character lacks for it.
    pub needs: Vec<String>,
    /// Of a drone: what it can do by itself.
    pub tests: Vec<Sr6DroneTest>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6DroneTest {
    pub name: Said,
    pub dice: i32,
}

const MOST_BODY: i32 = 200;

/// Dice of a drone that acts alone.
const DRONE_DICE: i32 = 4;

fn vehicle(item: &OwnedItem, user: &User) -> Result<Sr6Vehicle, Said> {
    let get = |field: &str| number(item, field).map(|v| v.map(|v| v.clamp(0.0, 1e6) as i32));
    let whole = |field: &str| get(field).map(|v| v.unwrap_or(0));
    let both = |one: &str, more: &str, between: &str| -> Result<String, Said> {
        let shown = |v: Option<i32>| v.map(|v| v.to_string());
        let all = [shown(get(one)?), shown(get(more)?)];
        Ok(all.into_iter().flatten().collect::<Vec<_>>().join(between))
    };
    // The page draws a box for each point.
    let body = whole("bodyRating")?.min(MOST_BODY);
    let armor = whole("armorRating")?;
    let (pilot, sensor) = (whole("pilotRating")?, whole("sensorRating")?);
    let drone = item.data["isDrone"] == true;
    // Some move in two ways, such as on legs or on wheels.
    let other = |value: String, field: &str| match item.data["otherMode"][field].as_str() {
        Some(other) => format!("{value} ({other})"),
        None => value,
    };
    let handling = both("handlingThreshold", "handlingThresholdOffRoad", "/")?;
    let one = |field: &str| both(field, "", "").map(|value| other(value, field));
    let mut stats = vec![
        (k("Handling"), other(handling, "handling")),
        (k("Acceleration"), one("acceleration")?),
        (k("Speed interval"), one("speedInterval")?),
        (k("Top speed"), one("topSpeed")?),
        (k("Body"), body.to_string()),
        (k("Armor"), armor.to_string()),
        (k("Pilot"), both("pilotRating", "", "")?),
        (k("Sensor"), both("sensorRating", "", "")?),
        (k("Seats"), both("seatCount", "seatCountSecond", "+")?),
    ];
    if drone {
        // p. 201
        stats.push((k("Device"), sensor.to_string()));
    }
    let category = text(item, "category");
    let skill = user.pools.skills.iter().find(|s| s.name == "Piloting");
    let rank = skill.map_or(0, |s| s.rating);
    let shooting = user.pool("Engineering", "Gunnery", "");
    let mut drivers = vec![Sr6Driver {
        attack_rating: rank + sensor,
        defense_rating: rank + armor,
        handling: user.pool("Piloting", &rules(item)?.specialization, ""),
        shooting,
        ..Default::default()
    }];
    if drone {
        drivers.push(Sr6Driver {
            itself: true,
            attack_rating: pilot + sensor,
            defense_rating: pilot + armor,
            handling: Some(pilot),
            shooting: Some((sensor - 1).max(0)),
            initiative: Some(pilot * 2),
            initiative_dice: DRONE_DICE,
            ..Default::default()
        });
    }
    // What the character wears doesn't help to aim from a mount.
    let nothing = Bonuses::default();
    let gunner = User {
        bonuses: &nothing,
        ..*user
    };
    let mut weapons = vec![];
    let mut parts = vec![];
    let mut fitted: Vec<(&OwnedItem, &str)> = vec![];
    fitted.extend(item.children.iter().map(|c| (c, item.name.as_str())));
    while let Some((part, holder)) = fitted.pop() {
        if part.kind == "weapons/weapons" {
            if part.in_use() {
                let how = Some(("Engineering", "Gunnery", shooting));
                weapons.extend(arms::weapon(part, holder, &gunner, how)?);
            }
            continue;
        }
        parts.push(part.label());
        fitted.extend(part.children.iter().map(|c| (c, part.name.as_str())));
    }
    weapons.reverse();
    parts.reverse();
    Ok(Sr6Vehicle {
        id: item.id.clone(),
        name: item.title(),
        category: category.to_string(),
        stats: stats
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| Sr6Stat {
                name: name.to_string(),
                value,
            })
            .collect(),
        // The book doesn't say how to round; characters round up.
        condition_monitor: 8 + (body + 1) / 2,
        ram: format!("{}P", (body + 1) / 2),
        drivers,
        weapons,
        parts,
        ..Default::default()
    })
}

pub fn of(user: &User, notes: &mut Vec<Said>) -> Vec<Sr6Vehicle> {
    let mut out = vec![];
    for item in user.items {
        if item.kind != "vehicles/vehicles" || !item.in_use() {
            continue;
        }
        match vehicle(item, user) {
            Ok(v) => out.push(v),
            Err(e) => notes.push(e),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        pools::{Pools, SkillPool},
        sheet::tests::base,
    };
    use crate::model::{edition::Edition, skills::Specialization};
    use serde_json::json;

    fn cart(drone: bool) -> OwnedItem {
        let gun = OwnedItem {
            id: "gun".to_string(),
            kind: "weapons/weapons".to_string(),
            name: "Peashooter".to_string(),
            data: json!({"attackRatings": [6, 6, 6, 6, 6], "damageValue": 1, "damageType": "P",
                "rules": {"skill": "Squirting", "leastStrength": "9"}}),
            ..Default::default()
        };
        let mount = OwnedItem {
            kind: "vehicles/mods".to_string(),
            name: "Hook".to_string(),
            children: vec![gun],
            ..Default::default()
        };
        OwnedItem {
            id: "cart".to_string(),
            kind: "vehicles/vehicles".to_string(),
            name: "Cart".to_string(),
            children: vec![mount],
            data: json!({"rules": {"specialization": "Carts"}, "isDrone": drone, "handlingThreshold": 1,
                "handlingThresholdOffRoad": 8, "bodyRating": 5, "armorRating": 6, "pilotRating": 2,
                "sensorRating": 3, "seatCount": 1}),
            ..Default::default()
        }
    }

    fn of_items(items: &[OwnedItem]) -> (Vec<Sr6Vehicle>, Vec<Said>) {
        let attributes = base(Edition::SR6).attributes;
        let skill = |name: &str, special: &str, rating| SkillPool {
            name: name.to_string(),
            rating,
            pool: Some(rating + 3),
            specializations: vec![Specialization {
                name: special.to_string(),
                bonus: 2,
                karma: false,
                free: false,
            }],
            ..Default::default()
        };
        let pools = Pools {
            skills: vec![
                skill("Piloting", "Carts", 4),
                skill("Engineering", "Gunnery", 1),
            ],
            ..Default::default()
        };
        let user = User {
            attributes: &attributes,
            pools: &pools,
            bonuses: &Bonuses::of(items),
            items,
        };
        let mut notes = vec![];
        (of(&user, &mut notes), notes)
    }

    #[test]
    fn what_a_vehicle_lacks_is_left_out_and_its_other_way_to_move_is_shown() {
        let mut walker = cart(false);
        walker.data["pilotRating"] = json!(null);
        walker.data["acceleration"] = json!(4);
        walker.data["otherMode"] = json!({"handling": "2/7", "acceleration": "12"});
        let (all, notes) = of_items(&[walker]);
        assert!(notes.is_empty(), "{notes:?}");
        let stat = |name: &str| all[0].stats.iter().find(|s| s.name == name);
        assert_eq!(stat("Pilot"), None);
        assert_eq!(stat("Handling").unwrap().value, "1/8 (2/7)");
        assert_eq!(stat("Acceleration").unwrap().value, "4 (12)");
        assert_eq!(stat("Sensor").unwrap().value, "3");
    }

    #[test]
    fn a_cart_is_driven() {
        let (all, notes) = of_items(&[cart(false)]);
        assert!(notes.is_empty(), "{notes:?}");
        let cart = &all[0];
        let handling = &cart.stats[0];
        assert_eq!(
            (handling.name.as_str(), handling.value.as_str()),
            (k("Handling"), "1/8")
        );
        assert_eq!((cart.condition_monitor, cart.ram.as_str()), (11, "3P"));
        assert_eq!(
            cart.drivers,
            [Sr6Driver {
                attack_rating: 7,
                defense_rating: 10,
                handling: Some(9),
                shooting: Some(6),
                ..Default::default()
            }]
        );
        let gun = &cart.weapons[0];
        assert_eq!(
            (gun.holder.as_str(), gun.skill.as_str()),
            ("Hook", "Engineering")
        );
        // Nobody has to carry it.
        assert_eq!((gun.pool, gun.notes.len()), (Some(6), 0));
        assert_eq!(cart.parts, ["Hook"]);
    }

    #[test]
    fn a_drone_acts_alone() {
        let (all, _) = of_items(&[cart(true)]);
        let alone = &all[0].drivers[1];
        assert_eq!((alone.attack_rating, alone.defense_rating), (5, 8));
        assert_eq!((alone.handling, alone.shooting), (Some(2), Some(2)));
        assert_eq!((alone.initiative, alone.initiative_dice), (Some(4), 4));
    }

    #[test]
    fn what_cannot_be_read_is_noted() {
        let mut odd = cart(false);
        odd.data["bodyRating"] = json!("wide");
        let (all, notes) = of_items(&[odd]);
        assert_eq!((all.len(), notes.len()), (0, 1));
        let mut huge = cart(false);
        huge.data["bodyRating"] = json!(900_000);
        assert_eq!(of_items(&[huge]).0[0].condition_monitor, 108);
        let mut away = cart(false);
        away.stored = "garage".to_string();
        assert_eq!(of_items(&[away]), (vec![], vec![]));
    }
}
