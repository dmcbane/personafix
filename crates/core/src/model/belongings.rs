//! Belongings as lists, for the rules and for display: the lists older characters have, and
//! the items newer ones have, together.

use crate::engine::fit::vehicles::is_mount_option;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    augmentations::{Augmentation, AugmentationGrade, AugmentationType},
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    gear::{Armor, GearItem, Vehicle, Weapon},
    items::{Grade, OwnedItem},
};
use crate::engine::{expr, prices};

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Belongings {
    pub augmentations: Vec<Augmentation>,
    pub weapons: Vec<Weapon>,
    pub armor: Vec<Armor>,
    pub gear: Vec<GearItem>,
    pub vehicles: Vec<Vehicle>,
    /// What is fitted or carried in an item, by the item's id.
    pub parts: Vec<Parts>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Parts {
    pub item_id: String,
    pub names: Vec<String>,
}

fn formula(item: &OwnedItem, field: &str) -> f64 {
    let text = item.field(field);
    if text.is_empty() {
        return 0.0;
    }
    let vars = [("Rating", f64::from(item.rating)), ("MinRating", 1.0)];
    // Anything that isn't a formula is shown by its text elsewhere, or reported by `problems`.
    expr::evaluate(text, &vars).unwrap_or(0.0)
}

fn whole(item: &OwnedItem, field: &str) -> i32 {
    // SR6 data has numbers.
    if let Some(n) = item.data.get(field).and_then(serde_json::Value::as_i64) {
        return n.clamp(0, 10_000) as i32;
    }
    // "15/30" is on and off road, or walking and running: the first one counts.
    let first = item.field(field).split('/').next().unwrap_or("");
    let digits = first.trim_start_matches('+');
    digits.parse().unwrap_or(0)
}

fn grade(grade: &Grade) -> AugmentationGrade {
    match grade.name.as_str() {
        "Alphaware" | "Alpha" => AugmentationGrade::Alpha,
        "Betaware" | "Beta" => AugmentationGrade::Beta,
        "Deltaware" | "Delta" => AugmentationGrade::Delta,
        name if name.contains("Used") || name.contains("Second-Hand") => AugmentationGrade::Used,
        _ => AugmentationGrade::Standard,
    }
}

/// An installed augmentation. Parts of it are covered by its own Essence cost.
fn augmentation(item: &OwnedItem, edition: Edition) -> Augmentation {
    let grade_name = item.grade.as_ref().map_or("", |g| g.name.as_str());
    let known = item.grade.as_ref().map(grade);
    let plain = known == Some(AugmentationGrade::Standard) && grade_name != "Standard";
    let label = item.label();
    Augmentation {
        id: item.id.clone(),
        name: match plain {
            true => format!("{label} [{grade_name}]"),
            false => label,
        },
        augmentation_type: match item.file() {
            "bioware" => AugmentationType::Bioware,
            _ => AugmentationType::Cyberware,
        },
        grade: known.unwrap_or(AugmentationGrade::Standard),
        essence_cost: (formula(item, "ess") * 100.0).round() as i32,
        grade_percent: item
            .grade
            .as_ref()
            .map(|g| (g.essence * 100.0).round() as i32),
        availability: item.field("avail").to_string(),
        cost: prices::shown(item, edition),
        source: item.field("source").to_string(),
        page: item.field("page").to_string(),
        improvements: vec![],
        ungraded: item.grade.is_none(),
        prototype: item.prototype,
    }
}

fn augmentations(items: &[OwnedItem], edition: Edition) -> impl Iterator<Item = Augmentation> {
    let ware = items.iter().filter(|i| i.is_ware());
    ware.map(move |i| augmentation(i, edition))
}

impl CharacterBase {
    /// Everything that costs Essence.
    pub fn all_augmentations(&self) -> Vec<Augmentation> {
        let old = self.augmentations.iter().cloned();
        old.chain(augmentations(&self.items, self.edition))
            .collect()
    }
}

impl CharacterDraft {
    /// Everything that costs Essence.
    pub fn all_augmentations(&self) -> Vec<Augmentation> {
        let old = self.augmentations.iter().cloned();
        old.chain(augmentations(&self.items, self.edition))
            .collect()
    }
}

impl Belongings {
    pub fn of(base: &CharacterBase) -> Self {
        let mut out = Belongings {
            augmentations: base.augmentations.clone(),
            weapons: base.weapons.clone(),
            armor: base.armor.clone(),
            gear: base.gear.clone(),
            vehicles: base.vehicles.clone(),
            parts: vec![],
        };
        for item in &base.items {
            out.add(item, base.edition);
        }
        out
    }

    fn add(&mut self, item: &OwnedItem, edition: Edition) {
        let text = |field: &str| item.field(field).to_string();
        let (id, name) = (item.id.clone(), item.label());
        let (availability, cost) = (text("avail"), prices::shown(item, edition));
        let (source, page) = (text("source"), text("page"));
        match item.kind.as_str() {
            "cyberware/cyberwares" | "bioware/biowares" => {
                self.augmentations.push(augmentation(item, edition));
            }
            "weapons/weapons" => self.weapons.push(Weapon {
                id,
                name,
                category: text("category"),
                damage: text("damage"),
                ap: text("ap"),
                mode: text("mode"),
                recoil_comp: whole(item, "rc"),
                ammo: text("ammo"),
                availability,
                cost,
                source,
                page,
            }),
            "armor/armors" => self.armor.push(Armor {
                id,
                name,
                armor_value: match edition {
                    Edition::SR4 => whole(item, "b"),
                    Edition::SR6 => whole(item, "defenseRating"),
                    _ => whole(item, "armor"),
                },
                availability,
                cost,
                source,
                page,
            }),
            "gear/gears" => self.gear.push(GearItem {
                id,
                name,
                category: text("category"),
                rating: u8::try_from(item.rating).ok().filter(|r| *r > 0),
                availability,
                cost,
                source,
                page,
            }),
            "vehicles/vehicles" => self.vehicles.push(Vehicle {
                id,
                name,
                handling: text("handling"),
                speed: whole(item, "speed"),
                acceleration: whole(item, "accel"),
                body: whole(item, "body"),
                armor: whole(item, "armor"),
                pilot: whole(item, "pilot"),
                sensor: whole(item, "sensor"),
                availability,
                cost,
                source,
                page,
            }),
            // Traits such as metamagics aren't belongings, and lifestyles have their own place.
            _ => return,
        }
        // Weapons built into something, such as cyberspurs, are listed with the rest. A vehicle's
        // stay with it.
        if item.file() != "vehicles" {
            for weapon in item.children.iter().filter(|c| c.file() == "weapons") {
                if weapon.kind == "weapons/weapons" {
                    self.add(weapon, edition);
                }
            }
        }
        let mut names = vec![];
        collect_names(item, &mut names);
        if !names.is_empty() {
            self.parts.push(Parts {
                item_id: item.id.clone(),
                names,
            });
        }
    }
}

fn collect_names(item: &OwnedItem, out: &mut Vec<String>) {
    // What a weapon mount is made of is in its own label.
    for child in item.children.iter().filter(|c| !is_mount_option(c)) {
        out.push(child.label());
        collect_names(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn wired(as_item: bool) -> CharacterBase {
        let mut out = base(Edition::SR5);
        let item = OwnedItem {
            id: "w".to_string(),
            kind: "cyberware/cyberwares".to_string(),
            name: "Wired Reflexes".to_string(),
            rating: 1,
            grade: Some(Grade {
                name: "Alphaware".to_string(),
                cost: 1.2,
                essence: 0.8,
                ..Default::default()
            }),
            data: json!({"ess": "2", "cost": "39000", "bonus": {
                "specificattribute": {"name": "REA", "val": "Rating"},
            }}),
            children: vec![OwnedItem {
                name: "Port".to_string(),
                kind: "cyberware/cyberwares".to_string(),
                data: json!({"ess": "1", "cost": "0"}),
                ..Default::default()
            }],
            ..Default::default()
        };
        if as_item {
            out.items = vec![item];
        } else {
            out.augmentations = vec![augmentation(&item, Edition::SR5)];
        }
        out
    }

    #[test]
    fn an_item_is_listed_and_counted_once() {
        let character = wired(true);
        let lists = Belongings::of(&character);
        assert_eq!(lists.augmentations.len(), 1);
        assert_eq!(lists.augmentations[0].cost, 46_800);
        assert_eq!(lists.parts[0].names, ["Port"]);
        let computed = SR5Rules.apply_improvements(&character, &[]);
        // The port takes no Essence of its own, and the bonus applies once.
        assert_eq!(computed.computed_attributes.essence, 440);
        assert_eq!(computed.computed_attributes.reaction, 4);
    }

    #[test]
    fn characters_from_before_items_keep_cost_and_essence() {
        let character = wired(false);
        let mut json = serde_json::to_value(&character).unwrap();
        json.as_object_mut().unwrap().remove("items");
        let old: CharacterBase = serde_json::from_value(json).unwrap();
        assert!(old.items.is_empty());
        assert_eq!(Belongings::of(&old).augmentations[0].cost, 46_800);
        assert_eq!(old.all_augmentations()[0].essence_cost, 200);
    }
}
