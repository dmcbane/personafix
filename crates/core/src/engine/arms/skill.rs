//! Which skill a weapon is used with.

use crate::model::{edition::Edition, items::OwnedItem};

/// A skill, and for an exotic one what it has to cover.
#[derive(Clone)]
pub struct WeaponSkill {
    pub name: String,
    pub exotic: Option<String>,
}

impl WeaponSkill {
    /// As in the character's pools.
    pub fn full_name(&self) -> String {
        match &self.exotic {
            Some(what) => format!("{} ({what})", self.name),
            None => self.name.clone(),
        }
    }
}

const EXOTIC_MELEE: &str = "Exotic Melee Weapon";
const EXOTIC_RANGED: &str = "Exotic Ranged Weapon";

fn by_category(category: &str, edition: Edition) -> Option<&'static str> {
    Some(match category {
        "Bows" | "Crossbows" => "Archery",
        "Assault Rifles" | "Battle Rifles" | "Carbines" | "Machine Pistols" | "Submachine Guns" => {
            "Automatics"
        }
        "Blades" | "Cyberware Blades" => "Blades",
        "Clubs" | "Improvised Weapons" => "Clubs",
        "Exotic Melee Weapons" | "Cyberware Exotic Melee Weapons" => EXOTIC_MELEE,
        "Exotic Ranged Weapons" | "Flamethrowers" | "Laser Weapons" => EXOTIC_RANGED,
        "Assault Cannons"
        | "Grenade Launchers"
        | "Missile Launchers"
        | "Mortar Launchers"
        | "Light Machine Guns"
        | "Medium Machine Guns"
        | "Heavy Machine Guns" => "Heavy Weapons",
        "Shotguns" | "Sniper Rifles" | "Sports Rifles" | "Sporting Rifles" => "Longarms",
        "Throwing Weapons" | "Cyberware Throwing Weapons" => "Throwing Weapons",
        "Unarmed" | "Cyberware Clubs" | "Cyberware" | "Bio-Weapon" | "Cyberweapon" | "Natural" => {
            "Unarmed Combat"
        }
        "Holdouts" | "Light Pistols" | "Heavy Pistols" | "Tasers" => "Pistols",
        "Vehicle Weapons" | "Micro-Drone Weapons" => "Gunnery",
        _ if edition == Edition::SR4 && category.starts_with("Cyberware ") => EXOTIC_RANGED,
        _ => return None,
    })
}

/// None: there is nothing to tell by.
pub fn of(weapon: &OwnedItem, edition: Edition) -> Option<WeaponSkill> {
    let (category, range) = (weapon.field("category"), weapon.field("range"));
    let name = match weapon.field("useskill") {
        "" => by_category(category, edition).or_else(|| by_category(range, edition))?,
        name => name,
    };
    let covers = match weapon.field("useskillspec") {
        "" => weapon.name.as_str(),
        what => what,
    };
    Some(WeaponSkill {
        name: name.to_string(),
        exotic: matches!(name, EXOTIC_MELEE | EXOTIC_RANGED).then(|| covers.to_string()),
    })
}
