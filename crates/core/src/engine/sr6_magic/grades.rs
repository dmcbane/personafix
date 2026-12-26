//! Initiation, and the metamagics that it teaches. p. 167-168.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{data::rules, has_powers, tradition::METAMAGIC};
use crate::engine::sr6_arts::infected;
use crate::model::said::{self, Said};
use crate::model::{
    character::{CharacterBase, CharacterDraft},
    items::OwnedItem,
};
use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
use crate::say;

/// What another grade takes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NextGrade {
    pub grade: u8,
    pub karma: i32,
    /// Why it can't be reached now. Empty: it can.
    pub blocked: Said,
}

/// What Essence leaves of Magic.
pub fn magic(base: &CharacterBase) -> u8 {
    let magic = base.attributes.magic.unwrap_or(0);
    magic.saturating_sub(base.essence().magic_loss)
}

pub fn taken(base: &CharacterBase) -> u8 {
    base.purchases.initiations.len().min(255) as u8
}

/// The grade that counts: never more than Magic.
pub fn grade(base: &CharacterBase) -> u8 {
    taken(base).min(magic(base))
}

/// How far above 6 Magic can be raised, before what Essence took of it. Only full points of
/// Essence lower the maximum, but any part of a point costs one of Magic (p. 38).
pub fn more_magic(base: &CharacterBase) -> i32 {
    let essence = base.essence();
    let gone = base.attributes.essence - essence.essence.0;
    let gone = match infected::lives_on_essence(base) {
        // More Essence than usual lets it have more Magic.
        true => gone,
        false => gone.max(0),
    };
    i32::from(grade(base)) - gone / 100 + i32::from(essence.magic_loss)
}

/// A grade above Magic or Resonance is lost, and has to be bought again when that has risen
/// (p. 167, 195).
pub fn lose(base: &mut CharacterBase) {
    let most = usize::from(magic(base));
    base.purchases.initiations.truncate(most);
    let resonance = base.attributes.resonance.unwrap_or(0);
    let most = resonance.saturating_sub(base.essence().resonance_loss);
    base.purchases.submersions.truncate(most.into());
}

pub fn next(base: &CharacterBase) -> NextGrade {
    let grade = taken(base).saturating_add(1);
    let magic = magic(base);
    NextGrade {
        grade,
        karma: SR6Rules.initiation_karma_cost(grade) as i32,
        blocked: match grade > magic {
            true => say!("Grade {grade} takes Magic {grade}", grade),
            false => Said::default(),
        },
    }
}

/// The metamagics that still work: with fewer grades, the last ones don't.
pub fn metamagics(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    let all = base.items.iter().filter(|i| i.kind == METAMAGIC);
    all.take(grade(base).into())
}

/// How many of them do something. What can't be read is among the [`problems`].
pub fn count(base: &CharacterBase, what: fn(&super::data::MagicRules) -> bool) -> i32 {
    let all = metamagics(base);
    let all = all.filter_map(|i| rules(Some(&i.data), &i.name).ok());
    all.filter(what).count() as i32
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let mut out = vec![];
    let all: Vec<&OwnedItem> = base.items.iter().filter(|i| i.kind == METAMAGIC).collect();
    let grades = usize::from(taken(base));
    for (i, item) in all.iter().enumerate().skip(grades) {
        let needed = i + 1;
        out.push(say!(
            "{name} needs grade {needed} of initiation",
            name = said::name(&item.kind, &item.name),
            needed
        ));
    }
    for (i, item) in all.iter().enumerate() {
        let name = said::name(&item.kind, &item.name);
        let own = match rules(Some(&item.data), &item.name) {
            Ok(own) => own,
            Err(e) => {
                out.push(e);
                continue;
            }
        };
        if item.data["adeptsOnly"] == true && !has_powers(base.magic_tradition) {
            out.push(say!("{name} is only for adepts", name = &name));
        }
        if !own.repeatable && all[..i].iter().any(|o| o.name == item.name) {
            out.push(say!("{name} is there twice", name = &name));
        }
        for q in &base.qualities {
            let forbids = rules(q.data.as_ref(), &q.name).map(|r| r.forbids);
            if forbids.is_ok_and(|f| f.contains(&item.catalog_id)) {
                out.push(say!(
                    "{quality} rules out {name}",
                    quality = q.said(),
                    name = &name
                ));
            }
        }
    }
    out
}

/// Everybody starts at grade 0 (p. 70).
pub fn at_creation(draft: &CharacterDraft) -> Option<Said> {
    let taken = !draft.purchases.initiations.is_empty();
    taken.then(|| say!("Nobody starts as an initiate"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::{edition::Edition, magic::MagicTradition, qualities::Quality};
    use serde_json::{Value, json};

    pub(crate) fn lesson(name: &str, data: Value) -> OwnedItem {
        OwnedItem {
            kind: METAMAGIC.to_string(),
            catalog_id: name.to_string(),
            name: name.to_string(),
            data,
            ..Default::default()
        }
    }

    pub(crate) fn initiate(magic: u8, grades: usize) -> CharacterBase {
        let mut c = base(Edition::SR6);
        c.magic_tradition = Some(MagicTradition::Magician);
        (c.attributes.magic, c.attributes.essence) = (Some(magic), 600);
        c.purchases.initiations = vec![Default::default(); grades];
        c
    }

    #[test]
    fn grades_never_exceed_magic() {
        let mut c = initiate(2, 1);
        let two = next(&c);
        assert_eq!((two.grade, two.karma, &*two.blocked), (2, 12, ""));
        c.purchases.initiations.push(Default::default());
        assert_eq!(next(&c).blocked, "Grade 3 takes Magic 3");
        assert_eq!(
            next(&c).blocked.template(),
            "Grade {grade} takes Magic {grade}"
        );
        c.essence_hole = 100;
        assert_eq!((taken(&c), grade(&c)), (2, 1));
        c.items = vec![lesson("a", json!({})), lesson("b", json!({}))];
        assert_eq!(metamagics(&c).count(), 1);
        assert!(problems(&c).is_empty());
    }

    /// p. 167 and 195
    #[test]
    fn a_lost_grade_has_to_be_bought_again() {
        let grade = |new_grade, resonance: bool| {
            let (karma_cost, step, nuyen) = (0, Default::default(), 0);
            match resonance {
                false => LedgerEvent::Initiated {
                    new_grade,
                    karma_cost,
                    step,
                    nuyen,
                },
                true => LedgerEvent::Submerged {
                    new_grade,
                    karma_cost,
                    step,
                    nuyen,
                },
            }
        };
        let raise = |attribute: &str| LedgerEvent::AttributeImproved {
            attribute: attribute.to_string(),
            from: 2,
            to: 3,
            karma_cost: 0,
        };
        let plate = OwnedItem {
            id: "plate".to_string(),
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": 1}),
            ..Default::default()
        };
        let plate = LedgerEvent::ItemAcquired {
            item: Box::new(plate),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        for (name, resonance) in [("magic", false), ("resonance", true)] {
            let mut c = initiate(2, 0);
            if resonance {
                c.magic_tradition = Some(MagicTradition::Technomancer);
                c.attributes.resonance = c.attributes.magic.take();
            }
            let mut events = vec![grade(1, resonance), grade(2, resonance)];
            let now = |events: &[LedgerEvent]| {
                let c = project(&c, events, &SR6Rules);
                c.initiation_grade.max(c.submersion_grade)
            };
            assert_eq!(now(&events), 2);
            events.push(plate.clone());
            assert_eq!(now(&events), 1, "{name}");
            events.push(raise(name));
            assert_eq!(now(&events), 1, "{name}");
            events.push(grade(2, resonance));
            assert_eq!(now(&events), 2, "{name}");
        }
    }

    #[test]
    fn a_grade_raises_the_limit_of_magic_and_whole_points_of_essence_lower_it() {
        let mut c = initiate(6, 2);
        assert_eq!(more_magic(&c), 2);
        // One of Magic is gone, but not of the limit: 7 bought for the 6 that are left.
        c.essence_hole = 30;
        assert_eq!(more_magic(&c), 3);
        c.essence_hole = 230;
        // 2 grades, less 2 whole points, and 3 that were bought and lost.
        assert_eq!(more_magic(&c), 3);
    }

    #[test]
    fn each_grade_teaches_one_thing() {
        let mut c = initiate(4, 2);
        let more = json!({"magic": {"repeatable": true, "powerPoints": 1}});
        c.items = vec![lesson("More", more.clone()), lesson("More", more)];
        assert!(problems(&c).is_empty());
        assert_eq!(count(&c, |r| r.power_points > 0), 2);
        c.items = vec![lesson("Veil", json!({})), lesson("Veil", json!({}))];
        assert_eq!(problems(&c), ["Veil is there twice"]);
        c.items = vec![lesson("Kick", json!({"adeptsOnly": true}))];
        assert_eq!(problems(&c).len(), 1);
        c.items = vec![lesson("Veil", json!({}))];
        c.qualities = vec![Quality {
            name: "Neon".to_string(),
            data: Some(json!({"magic": {"forbids": ["Veil"]}})),
            ..Default::default()
        }];
        assert_eq!(problems(&c), ["Neon rules out Veil"]);
        c.qualities.clear();
        c.purchases.initiations.clear();
        assert_eq!(problems(&c).len(), 1);
    }
}
