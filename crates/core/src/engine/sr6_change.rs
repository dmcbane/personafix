//! SR6: optional rules that turn someone into something else in play: training to bear more
//! augmentations, awakening late, and burning out. Page numbers are those of the Companion.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::sr6_magic::{
    grades::NextGrade,
    tradition::{MENTOR, METAMAGIC, PREPARATION, SPIRIT, TRADITION},
};
use super::sr6_matrix::emerged::{ECHO, SPRITE};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::Rule;
use crate::model::said::Said;
use crate::model::{character::CharacterBase, items::OwnedItem, magic::MagicTradition};
use crate::say;

/// Karma for the first grade is one more than this (p. 146).
const GRADE: i32 = 10;
/// Hundredths of Essence that a grade makes room for.
const ROOM: i32 = 100;
const ASPECTED: i32 = 15;
const FULL: i32 = 25;
/// What a burnout has no more. Foci stay, unbound.
const MAGICAL: [&str; 7] = [
    TRADITION,
    MENTOR,
    METAMAGIC,
    SPIRIT,
    PREPARATION,
    ECHO,
    SPRITE,
];

/// A talent that can still come, and its karma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Awakening {
    pub talent: MagicTradition,
    pub karma: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Change {
    /// Grades of training to bear augmentations.
    pub transhuman: u8,
    /// None: the table doesn't have them, or not for this character.
    pub next: Option<NextGrade>,
    /// Empty: it can't awaken.
    pub awakenings: Vec<Awakening>,
    pub burned_out: bool,
}

/// Essence in hundredths that the grades made room for.
pub fn room(base: &CharacterBase) -> i32 {
    i32::from(base.purchases.sr6.transhuman) * ROOM
}

fn special(base: &CharacterBase) -> bool {
    base.attributes.magic.is_some() || base.attributes.resonance.is_some()
}

fn next(base: &CharacterBase) -> Option<NextGrade> {
    let taken = base.purchases.sr6.transhuman;
    let open = base.rules().on(Rule::Transhumanism) && !special(base);
    (open && taken < u8::MAX).then(|| NextGrade {
        grade: taken + 1,
        karma: GRADE + i32::from(taken) + 1,
        blocked: Said::default(),
    })
}

fn awakenings(base: &CharacterBase) -> Vec<Awakening> {
    use MagicTradition::*;
    let mine = &base.purchases.sr6;
    let rules = base.rules();
    // Nobody walks both ways at once (sidebar on p. 146).
    if !rules.on(Rule::LateAwakening) || special(base) || mine.burned_out || mine.transhuman > 0 {
        return vec![];
    }
    let other = rules.on(Rule::AlternateMystics);
    let all = [
        Magician,
        Adept,
        MysticAdept,
        AlternateMystic,
        AspectedSorcery,
        AspectedConjuring,
        AspectedEnchanting,
        Technomancer,
    ];
    let all = all.into_iter().filter(|t| *t != AlternateMystic || other);
    let price = |talent: MagicTradition| match talent.aspect() {
        Some(_) => ASPECTED,
        None => FULL,
    };
    let one = |talent| Awakening {
        talent,
        karma: price(talent),
    };
    all.map(one).collect()
}

pub fn sheet(base: &CharacterBase) -> Sr6Change {
    Sr6Change {
        transhuman: base.purchases.sr6.transhuman,
        next: next(base),
        awakenings: awakenings(base),
        burned_out: base.purchases.sr6.burned_out,
    }
}

/// Karma that an event takes, and what was paid. None: it is about something else.
pub fn price(base: &CharacterBase, event: &LedgerEvent) -> Result<Option<(i32, i32)>, Said> {
    match event {
        LedgerEvent::Transhumanized {
            new_grade,
            karma_cost,
        } => {
            let next = next(base).ok_or_else(|| {
                say!(
                    "Only the mundane can train for more augmentations, if the house rules have it"
                )
            })?;
            match *new_grade == next.grade {
                true => Ok(Some((next.karma, *karma_cost))),
                false => Err(say!("The next grade is {grade}", grade = next.grade)),
            }
        }
        LedgerEvent::Awakened { talent, karma_cost } => {
            let mut all = awakenings(base).into_iter();
            let one = all
                .find(|a| a.talent == *talent)
                .ok_or_else(|| say!("This character can't awaken"))?;
            Ok(Some((one.karma, *karma_cost)))
        }
        _ => Ok(None),
    }
}

/// The Essence stays as it is, but what is put in next fills the new room first.
pub fn train(base: &mut CharacterBase, grade: u8) {
    let before = room(base);
    base.purchases.sr6.transhuman = grade;
    base.essence_hole += (room(base) - before).max(0);
}

/// Magic or Resonance starts at 0. What Essence is gone already only lowers its maximum.
pub fn awaken(base: &mut CharacterBase, talent: MagicTradition) {
    let gone = base.essence();
    base.magic_tradition = Some(talent);
    base.purchases.sr6.awakened = true;
    if talent == MagicTradition::Technomancer {
        base.attributes.resonance = Some(0);
        base.purchases.sr6.spared = gone.resonance_loss;
    } else {
        base.attributes.magic = Some(0);
        base.purchases.sr6.spared = gone.magic_loss;
    }
}

/// How much Magic or Resonance there is, and how much Essence took. None: nothing can burn out.
pub fn at_stake(base: &CharacterBase) -> Option<(u8, u8)> {
    if !base.rules().on(Rule::BurningOut) {
        return None;
    }
    let essence = base.essence();
    let (value, lost) = match (base.attributes.magic, base.attributes.resonance) {
        (Some(magic), _) => (magic, essence.magic_loss),
        (None, resonance) => (resonance?, essence.resonance_loss),
    };
    Some((value.saturating_sub(lost), lost))
}

/// Someone who loses the last of it is mundane for good. Those who start at 0 have lost nothing.
pub fn burn_out(base: &mut CharacterBase, before: Option<(u8, u8)>) {
    let (Some((_, lost)), Some((left, gone))) = (before, at_stake(base)) else {
        return;
    };
    if left > 0 || gone <= lost {
        return;
    }
    fn unbind(items: &mut [OwnedItem]) {
        for item in items {
            item.bonded = false;
            unbind(&mut item.children);
        }
    }
    base.magic_tradition = None;
    base.attributes.magic = None;
    base.attributes.resonance = None;
    base.adept_powers.clear();
    base.spells.clear();
    base.complex_forms.clear();
    base.purchases.initiations.clear();
    base.purchases.submersions.clear();
    base.purchases.power_points = None;
    base.purchases.sr6.burned_out = true;
    base.items.retain(|i| !MAGICAL.contains(&i.kind.as_str()));
    unbind(&mut base.items);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::learning::check;
    use crate::engine::sr6_learning::of as learn;
    use crate::ledger::{accounts, projection::project};
    use crate::model::character::ComputedCharacter;
    use crate::rules::{sr6::SR6Rules, sr6_creation::tests::blank};
    use serde_json::json;

    fn someone(rules: &[Rule]) -> CharacterBase {
        let mut draft = blank();
        let build = draft.build.as_mut().unwrap();
        build.house.rules = rules.iter().map(|r| (*r, 1)).collect();
        draft.as_base()
    }

    /// Plays the events with 500 karma, each checked before it counts.
    fn play(base: &CharacterBase, new: &[LedgerEvent]) -> Result<ComputedCharacter, String> {
        let mut events = vec![LedgerEvent::KarmaReceived {
            amount: 500,
            reason: String::new(),
            run_id: None,
        }];
        let now = |events: &[LedgerEvent]| {
            let mut c = project(base, events, &SR6Rules);
            c.learning = learn(&c, &[], false);
            c
        };
        for event in new {
            check(&now(&events), event).map_err(|e| e.to_string())?;
            events.push(event.clone());
        }
        Ok(now(&events))
    }

    fn event(kind: &str, data: serde_json::Value) -> LedgerEvent {
        serde_json::from_value(json!({kind: data})).unwrap()
    }

    fn ware(id: &str, essence: f64) -> LedgerEvent {
        let item = json!({"id": id, "kind": "cyberware/cyberwares", "name": id, "rating": 0,
                          "data": {"ess": essence}, "children": []});
        event(
            "ItemAcquired",
            json!({"item": item, "parent_id": null, "nuyen": 0, "karma": 0}),
        )
    }

    fn lose(amount: i32) -> LedgerEvent {
        event("EssenceLost", json!({"amount": amount, "reason": ""}))
    }

    fn grade(new_grade: u8, karma_cost: i32) -> LedgerEvent {
        LedgerEvent::Transhumanized {
            new_grade,
            karma_cost,
        }
    }

    fn awakened(talent: MagicTradition, karma_cost: i32) -> LedgerEvent {
        LedgerEvent::Awakened { talent, karma_cost }
    }

    fn magic(to: u8) -> LedgerEvent {
        LedgerEvent::AttributeImproved {
            attribute: "magic".to_string(),
            from: to - 1,
            to,
            karma_cost: 5 * i32::from(to),
        }
    }

    fn essence(c: &ComputedCharacter) -> i32 {
        c.base.essence().essence.0
    }

    #[test]
    fn swc_p146_a_grade_makes_room_for_what_comes_later() {
        let base = someone(&[Rule::Transhumanism]);
        let first = [ware("arm", 2.5), grade(1, 11)];
        let c = play(&base, &first).unwrap();
        // It gives nothing back for what is there.
        assert_eq!((essence(&c), c.total_karma_spent), (350, 11));
        let with = |more: &[LedgerEvent]| play(&base, &[&first, more].concat());
        assert_eq!(essence(&with(&[ware("leg", 0.6)]).unwrap()), 350);
        assert_eq!(essence(&with(&[ware("leg", 1.25)]).unwrap()), 325);
        let c = with(&[grade(2, 12), ware("leg", 1.5), ware("eye", 0.75)]).unwrap();
        assert_eq!(essence(&c), 325);
        assert!(with(&[grade(2, 11)]).is_err());
        assert!(with(&[grade(3, 13)]).is_err());
        assert!(play(&someone(&[]), &[grade(1, 11)]).is_err());
        let mut mage = base.clone();
        mage.attributes.magic = Some(3);
        assert!(play(&mage, &[grade(1, 11)]).is_err());
    }

    #[test]
    fn swc_p146_magic_can_come_late() {
        use MagicTradition::*;
        let base = someone(&[Rule::LateAwakening]);
        let c = play(&base, &[ware("arm", 2.4), awakened(Magician, 25)]).unwrap();
        assert_eq!(c.base.magic_tradition, Some(Magician));
        assert_eq!(c.base.attributes.magic, Some(0));
        let most = |c: &ComputedCharacter| {
            let mut all = c.learning.attributes.iter();
            all.find(|r| r.name == "magic").unwrap().most
        };
        // An Essence of 3.6 allows a Magic of 4, and takes nothing of it.
        assert_eq!(most(&c), 4);
        let raised = [ware("arm", 2.4), awakened(Magician, 25), magic(1), magic(2)];
        let c = play(&base, &raised).unwrap();
        assert_eq!(c.computed_attributes.magic, Some(2));
        let less = play(&base, &[&raised[..], &[lose(60)]].concat()).unwrap();
        assert_eq!(less.computed_attributes.magic, Some(2));
        let less = play(&base, &[&raised[..], &[lose(70)]].concat()).unwrap();
        assert_eq!(less.computed_attributes.magic, Some(1));

        assert!(play(&base, &[awakened(AspectedSorcery, 15)]).is_ok());
        let c = play(&base, &[awakened(Technomancer, 25)]).unwrap();
        assert_eq!(
            (c.base.attributes.magic, c.base.attributes.resonance),
            (None, Some(0))
        );
        assert!(play(&base, &[awakened(Adept, 15)]).is_err());
        assert!(play(&base, &[awakened(AlternateMystic, 25)]).is_err());
        assert!(play(&base, &[awakened(Adept, 25), awakened(Magician, 25)]).is_err());
        assert!(play(&someone(&[]), &[awakened(Adept, 25)]).is_err());
        let both = someone(&[Rule::LateAwakening, Rule::Transhumanism]);
        assert!(play(&both, &[grade(1, 11), awakened(Adept, 25)]).is_err());
        assert!(play(&both, &[awakened(Adept, 25), grade(1, 11)]).is_err());
    }

    #[test]
    fn a_choice_made_by_mistake_can_be_taken_back() {
        let base = someone(&[Rule::LateAwakening, Rule::Transhumanism]);
        for event in [grade(1, 11), awakened(MagicTradition::Adept, 25)] {
            let last = accounts::last(std::slice::from_ref(&event)).unwrap();
            assert!(last.blocked.is_empty());
            let back = LedgerEvent::Undone {
                position: 0,
                what: String::new(),
            };
            let c = project(&base, &[event, back], &SR6Rules);
            assert_eq!(c.base.purchases, base.purchases);
            assert_eq!((c.base.attributes.magic, essence(&c)), (None, 600));
        }
    }

    #[test]
    fn half_a_power_point_comes_with_each_magic_of_a_late_mystic() {
        let base = someone(&[Rule::LateAwakening, Rule::AlternateMystics]);
        let all = [
            awakened(MagicTradition::AlternateMystic, 25),
            magic(1),
            magic(2),
            magic(3),
        ];
        let c = play(&base, &all).unwrap();
        let points = crate::engine::sr6_magic::powers::points(&c.base);
        assert_eq!(points.available, 150);
    }

    #[test]
    fn swc_p146_who_loses_the_last_of_it_is_mundane_for_good() {
        use MagicTradition::*;
        let mut mage = someone(&[Rule::BurningOut, Rule::LateAwakening]);
        mage.magic_tradition = Some(Magician);
        mage.attributes.magic = Some(2);
        mage.items = vec![
            serde_json::from_value(
                json!({"id": "f", "kind": "gear/gears", "name": "Bead", "rating": 1,
                "bonded": true, "data": {}, "children": []}),
            )
            .unwrap(),
            serde_json::from_value(
                json!({"id": "s", "kind": "traditions/spirits", "name": "Ghost",
                "rating": 1, "data": {}, "children": []}),
            )
            .unwrap(),
        ];
        let initiated = event("Initiated", json!({"new_grade": 1, "karma_cost": 11}));
        let c = play(&mage, &[initiated.clone(), lose(100)]).unwrap();
        assert_eq!(c.computed_attributes.magic, Some(1));
        assert!(!c.base.purchases.sr6.burned_out);

        let c = play(&mage, &[initiated, lose(100), lose(10)]).unwrap();
        assert!(c.base.purchases.sr6.burned_out);
        assert_eq!(
            (c.base.magic_tradition, c.base.attributes.magic),
            (None, None)
        );
        assert!(c.base.purchases.initiations.is_empty());
        assert_eq!((c.base.items.len(), c.base.items[0].bonded), (1, false));
        assert!(awakenings(&c.base).is_empty());

        // Not without the rule, and not because it starts at 0.
        mage.build.as_mut().unwrap().house.rules.clear();
        let c = play(&mage, &[lose(200)]).unwrap();
        assert_eq!(c.base.attributes.magic, Some(2));
        let late = someone(&[Rule::BurningOut, Rule::LateAwakening]);
        let start = [ware("arm", 0.5), awakened(Adept, 25)];
        let c = play(&late, &start).unwrap();
        assert!(!c.base.purchases.sr6.burned_out);
        let c = play(&late, &[&start[..], &[lose(60)]].concat()).unwrap();
        assert!(c.base.purchases.sr6.burned_out);
    }
}
