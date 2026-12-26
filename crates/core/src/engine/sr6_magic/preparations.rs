//! Preparations: spells put into things. The rating of the item is its Potency, the choice what
//! triggers it, and its data that of the spell. p. 149-151.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    data::rules,
    foci::Use,
    spells::{Caster, enchants},
    tradition::PREPARATION,
};
use crate::model::said::{self, Said, k};
use crate::model::{character::CharacterBase, items::OwnedItem, magic::Spell};
use crate::say;

/// What sets it off, with the drain that adds. Whoever made it does so at will; the next living
/// thing that touches it; or a clock.
pub const TRIGGERS: [(&str, i32); 3] = [(k("Command"), 2), (k("Contact"), 1), (k("Time"), 2)];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Prepared {
    pub id: String,
    pub name: String,
    pub trigger: String,
    pub potency: i32,
    /// Dice when it goes off.
    pub pool: i32,
    /// Hours until it loses the first point of Potency.
    pub hours: i32,
    /// Metres that a spell with a line of sight reaches from it.
    pub range: i32,
    /// Before net hits. Empty: it does none.
    pub damage: String,
    /// Metres around it. 0: it affects no area.
    pub radius: i32,
}

fn own(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    base.items.iter().filter(|i| i.kind == PREPARATION)
}

/// Those that can't be read are among the [`problems`].
pub fn all(base: &CharacterBase, caster: &Caster) -> Vec<Prepared> {
    let one = |item: &OwnedItem| {
        let spell = Spell {
            name: item.name.clone(),
            data: Some(item.data.clone()),
            ..Default::default()
        };
        let spell = caster.spell(&spell).ok()?;
        let made = rules(Some(&item.data), &item.name).ok()?;
        let potency = item.rating.clamp(0, 100);
        // "3P" becomes "5P" with two more.
        let letters = spell
            .damage
            .trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = &spell.damage[..spell.damage.len() - letters.len()];
        let damage = match digits.parse::<i32>() {
            Ok(number) => format!("{}{letters}", number.saturating_add(made.amp_up)),
            Err(_) => String::new(),
        };
        Some(Prepared {
            id: item.id.clone(),
            name: item.name.clone(),
            trigger: item.choice.clone(),
            potency,
            pool: potency + caster.magic + caster.foci.dice(Use::Magic, ""),
            hours: potency * 2,
            range: potency * caster.magic,
            damage,
            radius: spell.radius.saturating_add(2 * made.more_area),
        })
    };
    own(base).filter_map(one).collect()
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let mut out = vec![];
    for item in own(base) {
        let name = &item.name;
        if !enchants(base.magic_tradition) {
            out.push(say!(
                "{name}: this kind of character can't prepare it",
                name = said::name("spells/spells", name)
            ));
        }
        if !TRIGGERS.iter().any(|t| t.0 == item.choice) {
            out.push(say!(
                "{name}: choose what triggers it",
                name = said::name("spells/spells", name)
            ));
        } else if item.data["category"] == "Health" && item.choice != TRIGGERS[0].0 {
            out.push(say!(
                "{name}: only a command can trigger a Health spell",
                name = said::name("spells/spells", name)
            ));
        }
        if !(1..=100).contains(&item.rating) {
            out.push(say!(
                "{name}: a preparation needs a Potency",
                name = said::name("spells/spells", name)
            ));
        }
        if !base.spells.iter().any(|s| s.name == *name) {
            out.push(say!(
                "{name}: only a known spell can be prepared",
                name = said::name("spells/spells", name)
            ));
        }
        match rules(Some(&item.data), name) {
            Ok(r) if (0..=100).contains(&r.amp_up) && (0..=100).contains(&r.more_area) => {}
            Ok(_) => out.push(say!(
                "{name}: its adjustments can't be right",
                name = said::name("spells/spells", name)
            )),
            Err(e) => out.push(e),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{
        foci::{Awake, tests::focus},
        grades::tests::initiate,
        spells::tests::hum,
    };
    use super::*;
    use crate::engine::pools::Pools;
    use serde_json::json;

    fn jar(spell: &Spell, trigger: &str, potency: i32) -> OwnedItem {
        OwnedItem {
            kind: PREPARATION.to_string(),
            name: spell.name.clone(),
            rating: potency,
            choice: trigger.to_string(),
            data: spell.data.clone().unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn a_preparation_goes_by_its_potency() {
        let mut c = initiate(5, 0);
        let mut boom = hum("Boom");
        boom.data = Some(
            json!({"category": "Combat", "damageType": "P", "drainValue": 2,
            "keywords": ["Area"], "magic": {"ampUp": 2, "moreArea": 1}}),
        );
        c.spells = vec![boom.clone(), hum("Hum")];
        c.items = vec![jar(&boom, "Contact", 3), jar(&hum("Hum"), "Command", 1)];
        assert!(problems(&c).is_empty());
        let (pools, foci) = (Pools::default(), Awake::default());
        let caster = Caster {
            talent: c.magic_tradition,
            magic: 5,
            tradition: None,
            pools: &pools,
            foci: &foci,
        };
        let made = &all(&c, &caster)[0];
        assert_eq!((made.pool, made.hours, made.range), (8, 6, 15));
        assert_eq!((made.damage.as_str(), made.radius), ("5P", 4));
        assert_eq!(all(&c, &caster)[1].damage, "");
        let helped = [focus(2, "", json!({"": "magic"}))];
        let caster = Caster {
            foci: &Awake::of(&helped),
            ..caster
        };
        assert_eq!(all(&c, &caster)[0].pool, 10);

        c.items = vec![jar(&hum("Hum"), "Contact", 1)];
        assert_eq!(problems(&c).len(), 1);
        c.items = vec![jar(&boom, "Smell", 0)];
        assert_eq!(problems(&c).len(), 2);
        c.items = vec![jar(&hum("Buzz"), "Command", 1)];
        assert_eq!(problems(&c).len(), 1);
    }
}
