//! Limbs with an Agility and a Strength of their own. p. 288.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{bonuses::Bonuses, data::rules};
use crate::model::items::OwnedItem;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Limb {
    pub name: String,
    pub agility: i32,
    pub strength: i32,
}

const WITHOUT_INCREASES: i32 = 2;

pub fn of(bonuses: &Bonuses) -> Vec<Sr6Limb> {
    // Rules that can't be read are noted with the bonuses.
    let limbs = bonuses.used.iter();
    let limbs = limbs.filter(|i| rules(i).is_ok_and(|r| r.limb));
    let own = |limb: &OwnedItem, attribute: &str| {
        let parts = limb.children.iter().filter(|p| p.in_use());
        let better = parts.filter(|p| p.choice == attribute).map(|p| p.rating);
        WITHOUT_INCREASES + better.max().unwrap_or(0).clamp(0, 100)
    };
    limbs
        .map(|limb| Sr6Limb {
            name: limb.name.clone(),
            agility: own(limb, "Agility"),
            strength: own(limb, "Strength"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_limb_has_its_own_attributes() {
        let motor = |choice: &str, rating| OwnedItem {
            choice: choice.to_string(),
            rating,
            ..Default::default()
        };
        let mut tail = OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            name: "Tail".to_string(),
            children: vec![motor("Agility", 3), motor("Agility", 1)],
            data: json!({"rules": {"limb": true}}),
            ..Default::default()
        };
        let limbs = |tail: &OwnedItem| of(&Bonuses::of(std::slice::from_ref(tail)));
        let expected = |agility| Sr6Limb {
            name: "Tail".to_string(),
            agility,
            strength: 2,
        };
        assert_eq!(limbs(&tail), [expected(5)]);
        tail.children[0].equipped = false;
        assert_eq!(limbs(&tail), [expected(3)]);
        tail.data = json!({});
        assert!(limbs(&tail).is_empty());
    }
}
