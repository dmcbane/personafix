//! The numbers of the Companion's ways to make a character.

use personafix_core::model::sr6_methods::{Sr6PointBuy, Sr6Pool};
use serde_json::Value;

use crate::{
    DataResult,
    sr6::{number, talents, wrong},
};

pub fn point_buy(item: &Value) -> DataResult<Sr6PointBuy> {
    let pool = |free: &str, more: &str, cost: &str| -> DataResult<Sr6Pool> {
        Ok(Sr6Pool {
            free: number(item, free)?,
            more: number(item, more)?,
            cost: number(item, cost)?,
        })
    };
    let (nuyen, step): (i32, i32) = (
        number(item, "maxNuyenBought")?,
        number(item, "nuyenPerPoint")?,
    );
    if step <= 0 || nuyen % step != 0 {
        return Err(wrong(item, "nuyenPerPoint"));
    }
    Ok(Sr6PointBuy {
        points: number(item, "characterPoints")?,
        talent_cost: number(item, "awakenedOrEmergedCost")?,
        talents: talents(item)?,
        attributes: pool(
            "freeAttributePoints",
            "maxAttributePointsBought",
            "attributePointCost",
        )?,
        adjustment: pool(
            "freeAdjustmentPoints",
            "maxAdjustmentPointsBought",
            "adjustmentPointCost",
        )?,
        skills: pool("freeSkillPoints", "maxSkillPointsBought", "skillPointCost")?,
        nuyen: Sr6Pool {
            free: 0,
            more: nuyen / step,
            cost: 1,
        },
        free_nuyen: number(item, "freeNuyen")?,
        nuyen_step: step.into(),
        power_cost: number(item, "adeptPowerPointCost")?,
        mystic_power_cost: number(item, "mysticAdeptPowerPointCost")?,
        learned_cost: number(item, "learnedCost")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_core::model::magic::MagicTradition;
    use serde_json::json;

    /// Invented numbers.
    fn item() -> Value {
        json!({
            "name": "Barter", "characterPoints": 70, "awakenedOrEmergedCost": 9,
            "adeptPowerPointCost": 3, "mysticAdeptPowerPointCost": 7, "learnedCost": 1,
            "freeAdjustmentPoints": 2, "maxAdjustmentPointsBought": 5, "adjustmentPointCost": 6,
            "freeAttributePoints": 3, "maxAttributePointsBought": 11, "attributePointCost": 4,
            "freeSkillPoints": 8, "maxSkillPointsBought": 13, "skillPointCost": 5,
            "freeNuyen": 900, "maxNuyenBought": 1_200, "nuyenPerPoint": 300,
            "talentOptions": [{"name": "Full", "rating": 2}, {"name": "Technomancer", "rating": 3}],
        })
    }

    #[test]
    fn reads_what_points_buy() {
        let rules = point_buy(&item()).unwrap();
        let pool = |free, more, cost| Sr6Pool { free, more, cost };
        assert_eq!(rules.attributes, pool(3, 11, 4));
        assert_eq!(rules.adjustment, pool(2, 5, 6));
        assert_eq!(rules.skills, pool(8, 13, 5));
        assert_eq!(rules.nuyen, pool(0, 4, 1));
        assert_eq!((rules.free_nuyen, rules.nuyen_step), (900, 300));
        assert_eq!(rules.talents[1].tradition, MagicTradition::Technomancer);
        assert_eq!((rules.power_cost, rules.mystic_power_cost), (3, 7));
    }

    #[test]
    fn a_missing_number_is_an_error() {
        for field in ["characterPoints", "learnedCost", "nuyenPerPoint"] {
            let mut item = item();
            item[field] = Value::Null;
            assert!(point_buy(&item).is_err(), "{field}");
        }
        let mut item = item();
        item["nuyenPerPoint"] = json!(700);
        assert!(point_buy(&item).is_err());
    }
}
