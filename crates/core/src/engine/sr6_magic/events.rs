//! What an Awakened character does with karma in play.

use super::{
    foci, grades,
    spells::{LEARN, enchants},
    tradition::{PREPARATION, SPIRIT, is_magical},
};
use crate::ledger::events::LedgerEvent;
use crate::model::said::{self, Said};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    items::find_mut,
    magic::{GradeStep, MagicTradition},
};
use crate::say;

/// What it costs by the rules, and what the event says. None: not an event of magic.
type Price = Option<(i32, i32)>;

/// Whether the rules allow it.
pub fn price(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Price, Said> {
    let talent = c.base.magic_tradition;
    if talent.is_none() || talent == Some(MagicTradition::Technomancer) {
        return Ok(None);
    }
    // Refuses what makes something wrong that wasn't.
    let allowed = |after: &CharacterBase, karma: i32, paid: i32| {
        let known = super::problems(&c.base);
        let mut new = super::problems(after).into_iter();
        match new.find(|p| !known.contains(p)) {
            Some((_, problem)) => Err(problem),
            None => Ok(Some((karma, paid))),
        }
    };
    let mut after = c.base.clone();
    match event {
        LedgerEvent::SpellLearned { spell, karma_cost } => {
            after.spells.push(spell.as_ref().clone());
            allowed(&after, LEARN, *karma_cost)
        }
        LedgerEvent::ItemAcquired {
            item, karma, nuyen, ..
        } if is_magical(&item.kind) => {
            if *nuyen != 0 {
                return Err(say!(
                    "{name} isn't for sale",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            after.items.push(item.as_ref().clone());
            allowed(&after, 0, *karma)
        }
        // A focus made by enchanting takes karma equal to its Force (p. 152).
        LedgerEvent::ItemAcquired {
            item, karma, nuyen, ..
        } if *karma != 0 && foci::is_focus(item) => {
            if !enchants(talent) {
                return Err(say!("This kind of character doesn't make foci"));
            }
            if *nuyen != 0 || item.bonded {
                return Err(say!(
                    "{name} takes only karma to make, and more to bond",
                    name = said::name(&item.kind, &item.name)
                ));
            }
            let most = i32::from(grades::magic(&c.base));
            if !(1..=most).contains(&item.rating) {
                return Err(say!(
                    "The Force of a focus that you make is 1 to {most}, not {rating}",
                    most,
                    rating = item.rating
                ));
            }
            after.items.push(item.as_ref().clone());
            allowed(&after, item.rating, *karma)
        }
        // What was learned or chosen stays. Spirits leave, and preparations are used up.
        LedgerEvent::ItemRemoved { item_id, .. } => {
            let mut own = c.base.items.iter();
            match own.find(|i| i.id == *item_id) {
                Some(i) if is_magical(&i.kind) && ![SPIRIT, PREPARATION].contains(&&*i.kind) => {
                    Err(say!(
                        "{name} can't be given up",
                        name = said::name(&i.kind, &i.name)
                    ))
                }
                _ => Ok(None),
            }
        }
        LedgerEvent::ItemChanged {
            item_id,
            change,
            nuyen,
            karma,
            ..
        } => {
            let item = find_mut(&mut after.items, item_id);
            let item = item.ok_or_else(|| say!("The character doesn't have this item"))?;
            let (bonded, name) = (item.bonded, said::name(&item.kind, &item.name));
            // A preparation loses Potency with time (p. 150).
            let fades = item.kind == PREPARATION
                && change.choice.is_none()
                && change.rating.is_some_and(|r| (1..item.rating).contains(&r));
            if fades && *nuyen == 0 {
                return Ok(Some((0, *karma)));
            }
            let other = change.rating.is_some() || change.choice.is_some();
            if other && (bonded || is_magical(&item.kind)) {
                return Err(say!("{name} can't become another one", name));
            }
            if change.bonded != Some(true) || bonded {
                return Ok(None);
            }
            if !foci::is_focus(item) {
                return Err(say!("{name} isn't a focus", name));
            }
            if *nuyen != 0 {
                return Err(say!("Bonding {name} takes karma, not nuyen", name));
            }
            change.apply(item);
            let price = foci::bonding(item)?;
            allowed(&after, price, *karma)
        }
        LedgerEvent::Initiated {
            new_grade,
            karma_cost,
            step,
            nuyen,
        } => {
            let next = grades::next(&c.base);
            if *step != GradeStep::default() || *nuyen != 0 {
                return Err(say!("SR6 has only one way to initiate"));
            }
            if *new_grade != next.grade {
                return Err(say!("The next grade is {grade}", grade = next.grade));
            }
            match next.blocked.is_empty() {
                true => Ok(Some((next.karma, *karma_cost))),
                false => Err(next.blocked),
            }
        }
        LedgerEvent::PowerPointsChanged { .. } => Err(say!(
            "SR6 divides Magic between spells and powers only at the start"
        )),
        LedgerEvent::PowerChanged { power } => {
            // Only what the book gives a power for is free, and the app works that out itself.
            if power.granted {
                return Err(say!("{name} has to be paid for", name = power.said()));
            }
            after.adept_powers.retain(|p| p.id != power.id);
            after.adept_powers.push(power.as_ref().clone());
            allowed(&after, 0, 0)
        }
        LedgerEvent::PowerRemoved { power_id, .. } => {
            let mut own = c.base.adept_powers.iter();
            match own.any(|p| p.id == *power_id) {
                true => Ok(Some((0, 0))),
                false => Err(say!("The character doesn't have this power")),
            }
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        foci::tests::focus,
        grades::tests::{initiate, lesson},
        powers::tests::power,
        spells::tests::hum,
        spirits::tests::soap,
    };
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::events::ItemChange;
    use crate::model::{edition::Edition, items::OwnedItem, magic::AdeptPower};
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use serde_json::json;

    fn adept() -> CharacterBase {
        let mut c = base(Edition::SR6);
        c.magic_tradition = Some(MagicTradition::Adept);
        c.attributes.magic = Some(2);
        c.adept_powers = vec![power("Hop", 1, "", json!({}))];
        c
    }

    fn check(c: &CharacterBase, event: LedgerEvent) -> Result<Price, Said> {
        price(&SR6Rules.apply_improvements(c, &[]), &event)
    }

    fn change(power: AdeptPower) -> LedgerEvent {
        LedgerEvent::PowerChanged {
            power: Box::new(power),
        }
    }

    #[test]
    fn powers_take_free_power_points() {
        let c = adept();
        assert_eq!(
            check(&c, change(power("Hop", 2, "", json!({})))),
            Ok(Some((0, 0)))
        );
        let refused = check(&c, change(power("Hop", 3, "", json!({}))));
        assert!(refused.unwrap_err().contains("2.25 power points"));
        // Whatever the event says that it costs.
        let cheap = AdeptPower {
            cost: 1,
            ..power("Hop", 3, "", json!({}))
        };
        assert!(check(&c, change(cheap)).is_err());
        let free = AdeptPower {
            granted: true,
            ..power("Hop", 1, "", json!({}))
        };
        assert!(check(&c, change(free)).is_err());
        let gone = |id: &str| LedgerEvent::PowerRemoved {
            power_id: id.to_string(),
            power_name: "Hop".to_string(),
        };
        assert!(check(&c, gone("id Hop")).is_ok());
        assert!(check(&c, gone("other")).is_err());
    }

    #[test]
    fn a_spell_costs_five_karma() {
        let mut c = base(Edition::SR6);
        (c.magic_tradition, c.attributes.magic) = (Some(MagicTradition::Magician), Some(3));
        c.spells = vec![hum("Hum")];
        let learn = |name: &str, karma_cost| LedgerEvent::SpellLearned {
            spell: Box::new(hum(name)),
            karma_cost,
        };
        assert_eq!(check(&c, learn("Buzz", 5)), Ok(Some((5, 5))));
        assert_eq!(check(&c, learn("Buzz", 0)), Ok(Some((5, 0))));
        assert_eq!(
            check(&c, learn("Hum", 5)).unwrap_err(),
            "Hum is there twice"
        );
        c.magic_tradition = Some(MagicTradition::Adept);
        assert!(check(&c, learn("Buzz", 5)).is_err());
    }

    #[test]
    fn a_focus_that_someone_makes_takes_karma_for_its_force() {
        let mut c = base(Edition::SR6);
        (c.magic_tradition, c.attributes.magic) = (Some(MagicTradition::Magician), Some(3));
        let make = |force, karma, nuyen, bonded| LedgerEvent::ItemAcquired {
            item: Box::new(OwnedItem {
                bonded,
                ..focus(force, "", json!({"": "magic"}))
            }),
            parent_id: None,
            nuyen,
            karma,
        };
        assert_eq!(check(&c, make(2, 2, 0, false)), Ok(Some((2, 2))));
        assert_eq!(check(&c, make(3, 2, 0, false)), Ok(Some((3, 2))));
        for wrong in [
            make(4, 4, 0, false),
            make(2, 2, 50, false),
            make(2, 2, 0, true),
        ] {
            assert!(check(&c, wrong).is_err());
        }
        // Found or bought.
        assert_eq!(check(&c, make(4, 0, 0, false)), Ok(None));
        c.magic_tradition = Some(MagicTradition::Adept);
        assert!(check(&c, make(2, 2, 0, false)).is_err());
    }

    #[test]
    fn initiation_teaches_one_metamagic_a_grade() {
        let c = initiate(2, 0);
        let grade = |new_grade, karma_cost| LedgerEvent::Initiated {
            new_grade,
            karma_cost,
            step: GradeStep::default(),
            nuyen: 0,
        };
        assert_eq!(check(&c, grade(1, 11)), Ok(Some((11, 11))));
        assert!(check(&c, grade(2, 12)).is_err());
        assert!(check(&initiate(1, 1), grade(2, 12)).is_err());
        let learn = |name: &str| LedgerEvent::ItemAcquired {
            item: Box::new(lesson(name, json!({}))),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        assert!(check(&c, learn("Veil")).is_err());
        let mut one = initiate(2, 1);
        assert_eq!(check(&one, learn("Veil")), Ok(Some((0, 0))));
        one.items = vec![lesson("Veil", json!({}))];
        assert!(check(&one, learn("Glow")).is_err());
    }

    #[test]
    fn bonding_a_focus_takes_karma() {
        let mut c = initiate(3, 0);
        let mut bauble = focus(2, "", json!({"": "magic"}));
        bauble.bonded = false;
        let stone = OwnedItem {
            id: "stone".to_string(),
            ..Default::default()
        };
        c.items = vec![bauble.clone(), stone];
        let bond = |item_id: &str, karma| LedgerEvent::ItemChanged {
            item_id: item_id.to_string(),
            item_name: String::new(),
            change: Box::new(ItemChange {
                bonded: Some(true),
                ..Default::default()
            }),
            nuyen: 0,
            karma,
        };
        assert_eq!(check(&c, bond(&bauble.id, 4)), Ok(Some((4, 4))));
        assert!(check(&c, bond("stone", 0)).is_err());
        c.attributes.magic = Some(1);
        assert!(
            check(&c, bond(&bauble.id, 4))
                .unwrap_err()
                .contains("above")
        );
        c.items[0].bonded = true;
        let bigger = LedgerEvent::ItemChanged {
            item_id: bauble.id,
            item_name: String::new(),
            change: Box::new(ItemChange {
                rating: Some(6),
                ..Default::default()
            }),
            nuyen: 0,
            karma: 0,
        };
        assert!(check(&c, bigger).is_err());
    }

    #[test]
    fn what_was_learned_is_not_given_up() {
        let mut c = initiate(2, 1);
        c.items = vec![lesson("Veil", json!({}))];
        c.items[0].id = "veil".to_string();
        let gone = LedgerEvent::ItemRemoved {
            item_id: "veil".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        assert!(check(&c, gone).is_err());
    }

    #[test]
    fn spirits_come_and_go() {
        let mut c = initiate(1, 0);
        let summon = |force| LedgerEvent::ItemAcquired {
            item: Box::new(soap(force, "")),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        assert_eq!(check(&c, summon(2)), Ok(Some((0, 0))));
        assert!(check(&c, summon(4)).unwrap_err().contains("Force 4 of 3"));
        c.items = vec![soap(2, "")];
        let change = |change| LedgerEvent::ItemChanged {
            item_id: "soap".to_string(),
            item_name: String::new(),
            change: Box::new(change),
            nuyen: 0,
            karma: 0,
        };
        let served = ItemChange {
            quantity: Some(1.0),
            ..Default::default()
        };
        assert_eq!(check(&c, change(served)), Ok(None));
        let stronger = ItemChange {
            rating: Some(3),
            ..Default::default()
        };
        assert!(check(&c, change(stronger)).is_err());
        let gone = LedgerEvent::ItemRemoved {
            item_id: "soap".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        assert_eq!(check(&c, gone), Ok(None));
    }

    #[test]
    fn a_preparation_only_gets_weaker() {
        let mut c = initiate(3, 0);
        c.spells = vec![hum("Hum")];
        c.items = vec![OwnedItem {
            id: "jar".to_string(),
            kind: PREPARATION.to_string(),
            name: "Hum".to_string(),
            rating: 3,
            choice: "Contact".to_string(),
            ..Default::default()
        }];
        let potency = |rating| LedgerEvent::ItemChanged {
            item_id: "jar".to_string(),
            item_name: String::new(),
            change: Box::new(ItemChange {
                rating: Some(rating),
                ..Default::default()
            }),
            nuyen: 0,
            karma: 0,
        };
        assert_eq!(check(&c, potency(2)), Ok(Some((0, 0))));
        assert!(check(&c, potency(4)).is_err());
        assert!(check(&c, potency(0)).is_err());
    }
}
