//! What something owned is worth to a buyer.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Modifiers, total};
use crate::engine::expr::Legality;
use crate::engine::{availability, sr6_gear};
use crate::model::{edition::Edition, items::OwnedItem};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Worth {
    /// The list price, with everything in it.
    #[ts(type = "number")]
    pub nuyen: i64,
    #[ts(type = "number")]
    pub availability: i64,
    /// Neither restricted nor forbidden.
    pub legal: bool,
}

/// By the lists alone: what the owner paid more or less for it is nothing to a buyer. The error
/// says what couldn't be worked out.
pub fn of(item: &OwnedItem, edition: Edition) -> Result<Worth, String> {
    let nuyen = total(item, &Modifiers::default(), edition)?;
    let availability = match edition {
        Edition::SR6 => sr6_gear::availability::total(item, None).map_err(|e| e.to_string())?,
        _ => availability::total(item, None, None, edition)
            .map_err(|e| format!("{}: {e}", item.name))?,
    };
    Ok(Worth {
        nuyen: nuyen.round() as i64,
        availability: availability.value,
        legal: availability.legality == Legality::Legal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_thing_is_worth_its_list_price_with_its_parts() {
        let part = OwnedItem {
            name: "Part".to_string(),
            kind: "gear/gears".to_string(),
            quantity: 1.0,
            data: json!({"cost": "30", "avail": "+2F"}),
            ..Default::default()
        };
        let mut thing = OwnedItem {
            name: "Thing".to_string(),
            kind: "gear/gears".to_string(),
            quantity: 2.0,
            data: json!({"cost": "100", "avail": "4R"}),
            children: vec![part],
            ..Default::default()
        };
        let worth = of(&thing, Edition::SR5).unwrap();
        assert_eq!((worth.nuyen, worth.availability), (260, 6));
        assert!(!worth.legal);
        thing.children.clear();
        thing.data = json!({"cost": "100", "avail": "0"});
        assert!(of(&thing, Edition::SR5).unwrap().legal);
        thing.data = json!({"cost": "What it takes", "avail": "0"});
        assert!(of(&thing, Edition::SR5).is_err());
    }
}
