//! What an SR6 item costs, with everything in it.

use super::data::{number, quantity, rules};
use crate::engine::sr6_magic::tradition::is_magical;
use crate::model::said::{self, Said};
use crate::model::{
    attributes::Metatype,
    items::{Grade, MADE_UP, OwnedItem},
};
use crate::say;

/// Who pays more, because most things are made for human sizes (p. 246-247).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Size {
    #[default]
    Usual,
    /// Pays more for what has to fit.
    Small,
    /// Pays more for everything.
    Large,
}

const MARKUP: f64 = 1.1;

const LIFESTYLE: &str = "lifestyles/lifestyles";

/// What a character pays more for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buyer {
    pub size: Size,
    /// Percent added to armor, and to lifestyles.
    pub armor: i32,
    pub lifestyle: i32,
    /// Added to each month of a lifestyle.
    pub monthly: i32,
}

impl From<Size> for Buyer {
    fn from(size: Size) -> Self {
        Buyer {
            size,
            ..Default::default()
        }
    }
}

impl Buyer {
    fn markup(self, item: &OwnedItem) -> f64 {
        let percent = match item.file() {
            "armor" => self.armor,
            "lifestyles" => self.lifestyle,
            _ => 0,
        };
        self.size.markup(item) * f64::from(100 + percent) / 100.0
    }
}

impl Size {
    pub fn of(metatype: &Metatype) -> Self {
        match metatype {
            Metatype::Dwarf => Size::Small,
            Metatype::Troll => Size::Large,
            _ => Size::Usual,
        }
    }

    fn markup(self, item: &OwnedItem) -> f64 {
        match (self, item.file()) {
            // Rent isn't gear.
            (_, "lifestyles") => 1.0,
            (Size::Large, _) | (Size::Small, "armor") => MARKUP,
            _ => 1.0,
        }
    }
}

/// The error says what has no price.
pub fn total(item: &OwnedItem, buyer: impl Into<Buyer>) -> Result<f64, Said> {
    within(item, buyer.into(), None)
}

/// Implants in an implant are of its grade (p. 282).
fn within(item: &OwnedItem, buyer: Buyer, grade: Option<&Grade>) -> Result<f64, Said> {
    let grade = item.grade.as_ref().or(grade).filter(|_| item.is_ware());
    let quantity = quantity(item)?;
    let own = match item.included {
        true => 0.0,
        false if is_magical(&item.kind) || item.kind == MADE_UP => 0.0,
        false => {
            let cost = match item.by_hand.price {
                Some(price) => Some(price.into()),
                None => number(item, "cost")?,
            };
            let cost = cost.ok_or_else(|| {
                say!(
                    "{name}: the data has no price",
                    name = said::name(&item.kind, &item.name)
                )
            })?;
            let each = cost / number(item, "costPer")?.unwrap_or(1.0).max(1.0);
            let grade = grade.map_or(1.0, |g| g.cost);
            let mut made = 1.0;
            for part in &item.children {
                made *= rules(part)?.holder_price.unwrap_or(1.0).clamp(0.0, 100.0);
            }
            let monthly = match item.kind == LIFESTYLE {
                true => f64::from(buyer.monthly.max(0)),
                false => 0.0,
            };
            each * grade * made * buyer.markup(item) + monthly
        }
    };
    let parts = item.children.iter().map(|part| within(part, buyer, grade));
    let mut whole = 1.0;
    for part in &item.children {
        whole *= rules(part)?.whole_price.unwrap_or(1.0).clamp(0.0, 100.0);
    }
    let price = (own + parts.sum::<Result<f64, _>>()?) * whole * quantity;
    match price.is_finite() && price >= 0.0 {
        true => Ok(price),
        false => Err(say!(
            "{name}: {price} isn't a price",
            name = said::name(&item.kind, &item.name),
            price
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(kind: &str, cost: serde_json::Value) -> OwnedItem {
        OwnedItem {
            name: "Bucket".to_string(),
            kind: kind.to_string(),
            data: json!({"cost": cost}),
            ..Default::default()
        }
    }

    #[test]
    fn a_diet_costs_the_same_with_every_lifestyle() {
        let picky = Buyer {
            lifestyle: 10,
            monthly: 70,
            ..Default::default()
        };
        let home = OwnedItem {
            quantity: 3.0,
            children: vec![item("lifestyles/qualities", json!(5))],
            ..item("lifestyles/lifestyles", json!(200))
        };
        let part = total(&home.children[0], picky).unwrap();
        assert_eq!(total(&home, picky), Ok(3.0 * (220.0 + 70.0 + part)));
        assert_eq!(total(&item("armor/armor", json!(200)), picky), Ok(200.0));
    }

    #[test]
    fn a_part_can_say_how_the_whole_was_made() {
        let mut rusty = item("weapons/mods", json!(0));
        rusty.data["rules"] = json!({"holderPrice": 0.25});
        let whole = OwnedItem {
            children: vec![rusty, item("weapons/mods", json!(7))],
            ..item("weapons/weapons", json!(400))
        };
        assert_eq!(total(&whole, Size::Usual), Ok(107.0));
    }

    #[test]
    fn a_part_can_cost_a_share_of_the_whole() {
        let mut lining = item("armor/armors", json!(0));
        lining.data["rules"] = json!({"wholePrice": 1.1});
        let whole = |parts| OwnedItem {
            quantity: 2.0,
            children: parts,
            ..item("armor/armors", json!(300))
        };
        let pocket = item("armor/mods", json!(200));
        assert_eq!(
            total(&whole(vec![pocket.clone()]), Size::Usual),
            Ok(1_000.0)
        );
        let price = total(&whole(vec![pocket, lining]), Size::Usual).unwrap();
        assert!((price - 1_100.0).abs() < 1e-6, "{price}");
    }

    #[test]
    fn a_price_counts_grade_quantity_and_parts() {
        let mut part = item("cyberware/cyberwares", json!("Rating * 30"));
        part.rating = 2;
        let mut gift = item("cyberware/cyberwares", json!(5_000));
        gift.included = true;
        let whole = OwnedItem {
            grade: Some(Grade {
                cost: 3.0,
                ..Default::default()
            }),
            quantity: 2.0,
            children: vec![part, gift],
            ..item("cyberware/cyberwares", json!("100"))
        };
        assert_eq!(total(&whole, Size::Usual), Ok(960.0));
    }

    #[test]
    fn some_prices_are_for_several_pieces() {
        let mut rounds = item("weapons/ammunition", json!(70));
        rounds.data["costPer"] = json!(10);
        rounds.quantity = 25.0;
        assert_eq!(total(&rounds, Size::Usual), Ok(175.0));
    }

    #[test]
    fn size_can_make_things_dearer() {
        let near = |a: Result<f64, Said>, b: f64| assert!((a.unwrap() - b).abs() < 1e-6);
        let (coat, hammer) = (
            item("armor/armors", json!(200)),
            item("weapons/weapons", json!(200)),
        );
        near(total(&coat, Size::Small), 220.0);
        near(total(&hammer, Size::Small), 200.0);
        near(total(&hammer, Size::Large), 220.0);
        near(
            total(
                &item("lifestyles/lifestyles", json!(200)),
                Buyer {
                    lifestyle: 35,
                    ..Size::Large.into()
                },
            ),
            270.0,
        );
        near(
            total(&item("lifestyles/lifestyles", json!(200)), Size::Large),
            200.0,
        );
    }

    #[test]
    fn what_has_no_price_is_named() {
        let mut odd = item("gear/gears", json!(null));
        assert!(total(&odd, Size::Usual).unwrap_err().contains("Bucket"));
        odd.data = json!({"cost": 5});
        odd.quantity = f64::NAN;
        assert!(total(&odd, Size::Usual).is_err());
    }
}
