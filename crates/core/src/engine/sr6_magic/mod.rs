//! SR6: magic, from choosing a tradition to casting in play. Page numbers are those of the core
//! rulebook.

pub mod astral;
pub mod creation;
pub mod data;
pub mod events;
pub mod foci;
pub mod grades;
pub mod mentors;
pub mod powers;
pub mod preparations;
pub mod rolls;
pub mod spells;
pub mod spirits;
pub mod tradition;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::engine::{sr6_gear::bonuses::Bonuses, sr6_traits};
use crate::model::said::Said;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    items::OwnedItem,
    magic::MagicTradition,
    rule_table::Rule,
};
use astral::Astral;
use data::rules;
use foci::{Awake, FocusLine, Use};
use grades::NextGrade;
use mentors::MentorLine;
use powers::Sr6Power;
use preparations::Prepared;
use rolls::MagicRoll;
use spells::{Caster, MagicStart, Sr6Ritual, Sr6Spell};
use spirits::SpiritSheet;
use tradition::Tradition;

/// What an Awakened character can do now. Dice don't count wounds and sustained spells.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sr6Magic {
    /// What Essence leaves of it.
    pub magic: i32,
    /// What Essence took of it.
    pub lost: i32,
    /// Of initiation, as far as it counts.
    pub grade: u8,
    pub next_grade: NextGrade,
    /// Dice more to resist drain after a Minor Action.
    pub grade_drain: i32,
    /// Dice more to shield others from spells.
    pub grade_shield: i32,
    /// None: the character follows none.
    pub tradition: Option<String>,
    pub mentor: Option<MentorLine>,
    /// Dice to resist the drain of spells, spirits and preparations.
    pub drain: Option<i32>,
    /// By an optional rule a dram is a hit against drain (Companion p. 148).
    #[serde(default)]
    pub dram_soaks: bool,
    /// Preparations that can be made at once: 1, or Magic by the same rule.
    #[serde(default)]
    pub batch: i32,
    /// Of combat spells and in astral combat.
    pub attack_rating: Option<i32>,
    /// Most adjustments that a spell can have.
    pub adjustments: i32,
    pub spells: Vec<Sr6Spell>,
    pub rituals: Vec<Sr6Ritual>,
    /// Spells that can be sustained without losing dice.
    pub sustains: i32,
    /// As long as their drain is no higher.
    pub sustains_drain: i32,
    /// Dice that each of the others takes.
    pub sustain_penalty: i32,
    /// None: the character can't see the astral plane.
    pub astral: Option<Astral>,
    /// Spirits, artifacts and defending against magic.
    pub rolls: Vec<MagicRoll>,
    pub foci: Vec<FocusLine>,
    pub preparations: Vec<Prepared>,
    pub spirits: Vec<SpiritSheet>,
    /// None: the character can't summon any.
    pub spirit_force: Option<Points>,
    pub reagents: Vec<Reagents>,
    /// Only while the character is made.
    pub start: Option<MagicStart>,
    /// For adepts, in hundredths.
    pub power_points: Option<Points>,
    /// From whatever source.
    pub powers: Vec<Sr6Power>,
    /// Dice to resist the drain of powers.
    pub power_drain: Option<i32>,
    /// What isn't as the rules have it.
    pub problems: Vec<Said>,
}

/// Drams that someone has along.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Reagents {
    pub id: String,
    pub name: String,
    pub drams: i32,
}

/// Those that are in use, wherever they are kept.
fn reagents(items: &[OwnedItem]) -> Vec<Reagents> {
    let mut out = vec![];
    for item in items.iter().filter(|i| i.in_use()) {
        // What can't be read is reported with the gear.
        if rules(Some(&item.data), &item.name).is_ok_and(|r| r.reagents) {
            out.push(Reagents {
                id: item.id.clone(),
                name: item.name.clone(),
                drams: item.quantity.clamp(0.0, 1e6) as i32,
            });
        }
        out.extend(reagents(&item.children));
    }
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Points {
    pub used: i32,
    pub available: i32,
}

impl Points {
    pub fn is_over(self) -> bool {
        self.used > self.available
    }
}

/// Adepts and mystic adepts (p. 156-158).
pub fn has_powers(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(talent, Some(Adept | MysticAdept | AlternateMystic))
}

/// What is wrong with someone's magic, and where. Empty for those without any.
pub fn problems(base: &CharacterBase) -> Vec<(&'static str, Said)> {
    let at = |place: &'static str| move |problem: Said| (place, problem);
    let talent = base.magic_tradition;
    let mut out: Vec<(&str, Said)> = powers::all_problems(base)
        .into_iter()
        .map(at("adept_powers"))
        .collect();
    out.extend(
        spells::problems(talent, &base.spells)
            .into_iter()
            .map(at("spells")),
    );
    out.extend(tradition::problems(base).into_iter().map(at("tradition")));
    out.extend(grades::problems(base).into_iter().map(at("initiation")));
    out.extend(mentors::problems(base).into_iter().map(at("mentor")));
    out.extend(spirits::problems(base).into_iter().map(at("spirits")));
    out.extend(
        preparations::problems(base)
            .into_iter()
            .map(at("preparations")),
    );
    out.extend(foci::problems(base).into_iter().map(at("gear")));
    out
}

/// How many spells or complex forms don't cost dice to sustain, and up to which drain for spells
/// (p. 71).
pub fn sustains(base: &CharacterBase) -> (i32, i32) {
    let mut out = (0, 0);
    for q in &base.qualities {
        // What can't be read is reported with the qualities.
        let own = rules(q.data.as_ref(), &q.name).unwrap_or_default();
        if own.sustains > 0 {
            let spells = own.sustains.saturating_mul(q.level.max(1).into());
            out = (out.0 + spells.min(100), own.sustains_drain.max(out.1));
        }
    }
    out
}

/// Dice that each spell takes that is kept up (p. 132), and what qualities add to it.
fn sustain_penalty(base: &CharacterBase) -> i32 {
    let all = base.qualities.iter();
    let own = all.map(|q| rules(q.data.as_ref(), &q.name).map_or(0, |r| r.sustain_penalty));
    2 + own.sum::<i32>().clamp(0, 100)
}

/// None: the character isn't Awakened. Needs the pools.
pub fn of(c: &ComputedCharacter) -> Option<Sr6Magic> {
    let talent = c.base.magic_tradition;
    let magic = i32::from(c.computed_attributes.magic?);
    let a = &c.computed_attributes;
    let adept = has_powers(talent);
    // What can't be read is among the problems.
    let tradition = tradition::of(&c.base.items, a).ok().flatten();
    let awake = Awake::of(&c.base.items);
    let caster = Caster {
        talent,
        magic,
        tradition: tradition.as_ref(),
        pools: &c.pools,
        foci: &awake,
    };
    let (spells, rituals) = caster.all(&c.base.spells);
    let grade = grades::grade(&c.base);
    let by_grade = |what| match grades::count(&c.base, what) {
        0 => 0,
        _ => i32::from(grade),
    };
    let items = sr6_traits::extras(&c.base);
    let bonuses = Bonuses::at_table(&c.base).with(&items);
    let (sustains, sustains_drain) = sustains(&c.base);
    let grade_shield = by_grade(|r| r.shield_dice);
    let better = talent.is_some_and(|t| t.aspect().is_some());
    let better = better && c.base.rules().on(Rule::BetterAspected);
    let enchants = talent == Some(MagicTradition::AspectedEnchanting);
    Some(Sr6Magic {
        magic,
        lost: c.base.essence().magic_loss.into(),
        sustains,
        sustains_drain,
        sustain_penalty: sustain_penalty(&c.base),
        astral: astral::of(talent, a, tradition.as_ref(), &c.pools, &bonuses, &awake),
        grade,
        next_grade: grades::next(&c.base),
        grade_drain: match by_grade(|r| r.drain_dice) {
            0 => 0,
            dice => dice + awake.only(Use::Drain),
        },
        grade_shield,
        rolls: rolls::all(&c.pools, &awake, grade_shield),
        foci: foci::lines(&c.base),
        preparations: preparations::all(&c.base, &caster),
        spirits: spirits::all(&c.base, &c.pools),
        reagents: reagents(&c.base.items),
        spirit_force: spirits::summons(talent).then(|| spirits::force(&c.base)),
        drain: tradition.as_ref().map(Tradition::drain),
        dram_soaks: better && !enchants,
        batch: if better && enchants { magic.max(1) } else { 1 },
        mentor: mentors::line(&c.base, a),
        attack_rating: caster.attack_rating(),
        adjustments: caster.adjustments(),
        spells,
        rituals,
        start: None,
        power_points: adept.then(|| powers::points(&c.base)),
        powers: powers::of(&c.base, magic, awake.dice(Use::Magic, "")),
        // p. 156
        power_drain: adept.then(|| i32::from(a.body) + i32::from(a.willpower)),
        problems: problems(&c.base).into_iter().map(|(_, p)| p).collect(),
        tradition: tradition.map(|t| t.name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sr6::pools;
    use crate::model::qualities::Quality;
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};
    use foci::tests::focus;
    use grades::tests::initiate;
    use mentors::tests::walrus;
    use serde_json::json;
    use spells::tests::{dance, hum};
    use tradition::tests::belief;

    fn now(base: &CharacterBase) -> Sr6Magic {
        let mut c = SR6Rules.apply_improvements(base, &[]);
        c.pools = pools(&c, &[]);
        of(&c).unwrap()
    }

    #[test]
    fn essence_takes_magic_and_what_depends_on_it() {
        let mut c = initiate(5, 1);
        c.magic_tradition = Some(MagicTradition::MysticAdept);
        c.purchases.power_points = Some(3);
        c.spells = vec![hum("Hum"), dance()];
        c.items = vec![
            belief(json!({"traditionAttribute": "INT"})),
            focus(4, "", json!({"": "magic"})),
        ];
        let before = now(&c);
        assert_eq!((before.magic, before.lost, before.grade), (5, 0, 1));
        assert_eq!(before.power_points.unwrap().available, 300);
        assert!(before.problems.is_empty(), "{:?}", before.problems);
        c.items.push(OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": 1.2}),
            ..Default::default()
        });
        let after = now(&c);
        assert_eq!((after.magic, after.lost), (3, 2));
        assert_eq!(after.adjustments, 3);
        assert_eq!(after.power_points.unwrap().available, 100);
        assert_eq!(after.attack_rating, Some(before.attack_rating.unwrap() - 2));
        // What was learned stays, but the focus is too strong now.
        assert_eq!((after.spells.len(), after.rituals.len()), (1, 1));
        assert_eq!(after.problems.len(), 1);
    }

    #[test]
    fn reagents_are_counted_wherever_they_are() {
        let dust = |id: &str, quantity, children| OwnedItem {
            id: id.to_string(),
            quantity,
            data: json!({"magic": {"reagents": true}}),
            children,
            ..Default::default()
        };
        let mut c = initiate(5, 0);
        let bag = OwnedItem {
            quantity: 7.0,
            children: vec![dust("b", 3.0, vec![])],
            ..Default::default()
        };
        let home = OwnedItem {
            stored: "home".to_string(),
            ..dust("c", 9.0, vec![])
        };
        c.items = vec![dust("a", 2.0, vec![]), bag, home];
        let all = now(&c).reagents;
        let all: Vec<_> = all.iter().map(|r| (r.id.as_str(), r.drams)).collect();
        assert_eq!(all, [("a", 2), ("b", 3)]);
    }

    #[test]
    fn a_quality_helps_to_sustain() {
        let mut c = initiate(5, 0);
        assert_eq!(now(&c).sustains, 0);
        c.qualities = vec![Quality {
            level: 2,
            data: Some(json!({"magic": {"sustains": 1, "sustainsDrain": 4, "hasMentor": true}})),
            ..Default::default()
        }];
        c.items = vec![walrus("Nap")];
        let now = now(&c);
        assert_eq!((now.sustains, now.sustains_drain), (2, 4));
        assert_eq!(now.sustain_penalty, 2);
        assert_eq!(now.mentor.unwrap().name, "Walrus");
        c.qualities[0].data = Some(json!({"magic": {"sustainPenalty": 3}}));
        assert_eq!(self::now(&c).sustain_penalty, 5);
    }
}
