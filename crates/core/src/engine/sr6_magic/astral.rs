//! Seeing the astral plane, going there and fighting on it. p. 159-161.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    foci::{Awake, Use},
    tradition::Tradition,
};
use crate::engine::{pools::Pools, sr6_gear::bonuses::Bonuses};
use crate::model::{attributes::Attributes, magic::MagicTradition};

/// The power that lets adepts see it `gives` this.
const PERCEPTION: &str = "astral perception";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Astral {
    /// Dice to read auras.
    pub assensing: i32,
    pub defense_rating: i32,
    /// Dice to defend against attacks.
    pub defense: i32,
    /// Dice against damage.
    pub resist: i32,
    /// Dice to attack without a weapon. None: untrained.
    pub unarmed: Option<i32>,
    /// None: without a tradition there is no telling.
    pub unarmed_damage: Option<i32>,
    /// Dice to attack with a weapon focus. None: there is no active one.
    pub weapon: Option<i32>,
    /// None: the character can't leave its body.
    pub projection: Option<Projection>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Projection {
    pub initiative: i32,
    pub initiative_dice: i32,
    /// Hours before it costs Essence.
    pub hours: i32,
}

/// Rank and specializations of a skill, without its attribute.
fn trained(pools: &Pools, name: &str, specialization: &str) -> Option<i32> {
    let skill = pools.skills.iter().find(|s| s.name == name)?;
    let special = skill.specializations.iter();
    let special = special.filter(|s| s.name == specialization);
    let special = special.map(|s| i32::from(s.bonus)).max().unwrap_or(0);
    (skill.rating > 0).then_some(skill.rating + skill.bonus + special)
}

/// None: the character can't see the astral plane.
pub fn of(
    talent: Option<MagicTradition>,
    a: &Attributes,
    tradition: Option<&Tradition>,
    pools: &Pools,
    bonuses: &Bonuses,
    foci: &Awake,
) -> Option<Astral> {
    use MagicTradition::*;
    let projects = matches!(
        talent,
        Some(Magician | AspectedSorcery | AspectedConjuring | AspectedEnchanting)
    );
    if !projects && !(super::has_powers(talent) && bonuses.gives(PERCEPTION)) {
        return None;
    }
    let [logic, intuition, willpower] = [a.logic, a.intuition, a.willpower].map(i32::from);
    let magic = a.magic.map_or(0, i32::from);
    let focus = foci.only(Use::Weapon);
    Some(Astral {
        // It can be tried without the skill, at one die less (p. 93).
        assensing: intuition + trained(pools, "Astral", "").unwrap_or(-1),
        defense_rating: intuition + bonuses.astral_defense_rating(),
        defense: intuition + logic,
        resist: willpower,
        unarmed: trained(pools, "Astral", "Astral Combat").map(|t| t + willpower),
        unarmed_damage: tradition.map(|t| (t.rating + 1) / 2),
        weapon: match focus {
            0 => None,
            force => trained(pools, "Close Combat", "").map(|t| t + willpower + force),
        },
        projection: projects.then_some(Projection {
            initiative: logic + intuition,
            initiative_dice: 2,
            hours: magic * 2,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::super::{foci::tests::focus, spells::tests::skilled};
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{edition::Edition, items::OwnedItem};
    use serde_json::json;

    #[test]
    fn only_magicians_leave_their_bodies() {
        let mut a = base(Edition::SR6).attributes;
        (a.logic, a.intuition, a.willpower, a.magic) = (3, 4, 5, Some(6));
        let pools = skilled("Astral", 2, 6, "Astral Combat");
        let items = [focus(2, "Spoon", json!({"": "weapon"}))];
        let tradition = Tradition {
            name: String::new(),
            attribute: String::new(),
            rating: 5,
            willpower: 5,
        };
        let eyes = [OwnedItem {
            equipped: true,
            data: json!({"effects": [
                {"gives": ["astral perception"]}, {"astralDefenseRating": 1},
            ]}),
            ..Default::default()
        }];
        let of = |talent, powers| {
            let bonuses = Bonuses::of(&items).with(powers);
            let foci = Awake::of(&items);
            super::of(Some(talent), &a, Some(&tradition), &pools, &bonuses, &foci)
        };
        let mage = of(MagicTradition::Magician, &[]).unwrap();
        let projection = mage.projection.unwrap();
        assert_eq!((projection.initiative, projection.hours), (7, 12));
        assert_eq!((mage.assensing, mage.unarmed), (6, Some(9)));
        assert_eq!((mage.unarmed_damage, mage.weapon), (Some(3), None));
        assert_eq!((mage.defense_rating, mage.defense, mage.resist), (4, 7, 5));

        assert_eq!(of(MagicTradition::Adept, &[]), None);
        let adept = of(MagicTradition::Adept, &eyes).unwrap();
        assert_eq!((adept.projection, adept.defense_rating), (None, 5));
    }
}
