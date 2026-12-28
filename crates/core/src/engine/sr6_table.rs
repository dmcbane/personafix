//! Tests of SR6's optional rules that change numbers on the sheet (Companion p. 145-153). What they
//! do stands where those numbers are worked out.

use serde_json::{Value, json};

use super::{pools::SkillFacts, sr6};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    items::OwnedItem,
    qualities::Quality,
    rule_table::Rule,
    skills::{Skill, Specialization},
};
use crate::rules::{sr6::SR6Rules, sr6_creation::tests::blank, traits::CharacterRules};

fn item(kind: &str, name: &str, data: Value) -> OwnedItem {
    serde_json::from_value(json!({"id": name, "kind": kind, "name": name, "rating": 0,
        "wireless": true, "data": data, "children": []}))
    .unwrap()
}

fn quality() -> Quality {
    serde_json::from_value(
        json!({"id": "", "name": "", "quality_type": "Positive", "cost": 0,
        "source": "", "page": "", "improvements": [], "incompatible_with": []}),
    )
    .unwrap()
}

/// Someone strong with a bit of everything.
pub(crate) fn sample() -> CharacterBase {
    let mut base = blank().as_base();
    base.attributes.strength = 8;
    base.attributes.agility = 3;
    base.attributes.body = 6;
    base.attributes.reaction = 4;
    let skill = |name: &str, code: &str| Skill {
        name: name.to_string(),
        linked_attribute: code.to_string(),
        rating: 4,
        ..Default::default()
    };
    base.skills = vec![
        skill("Close Combat", "AGI"),
        skill("Squirting", "AGI"),
        skill("Con", "CHA"),
        skill("Engineering", "LOG"),
        Skill {
            specializations: vec![Specialization {
                name: "Cybertechnology".to_string(),
                bonus: 2,
                karma: false,
                free: false,
            }],
            ..skill("Biotech", "LOG")
        },
    ];
    base.qualities = [("Lucky Socks", 5), ("Lucky Coat", 8)]
        .map(|(name, cost)| Quality {
            id: name.to_string(),
            name: name.to_string(),
            cost,
            data: Some(json!({"name": name, "play": {"lines": [
                {"at": ["Con"], "edge": 1, "text": "on Sundays"}]}})),
            ..quality()
        })
        .to_vec();
    base.items = vec![
        item(
            "weapons/weapons",
            "Mop",
            json!({"attackRatings": [6, null, null, null, null], "damageValue": 3, "damageType": "S",
                "rules": {"skill": "Close Combat", "attackAttribute": "strength"}}),
        ),
        item(
            "weapons/weapons",
            "Feather",
            json!({"attackRatings": [6, null, null, null, null], "damageValue": 3, "damageType": "S",
                "rules": {"skill": "Close Combat"}}),
        ),
        item(
            "weapons/weapons",
            "Hose",
            json!({"attackRatings": [9, 7, 3, null, null], "damageValue": 4, "damageType": "S",
                "firingModes": ["SA", "BF"], "magazines": [{"rounds": 20, "load": "t"}],
                "rules": {"skill": "Squirting", "ammunition": ["Water"]}}),
        ),
        item(
            "cyberware/cyberwares",
            "Springs",
            json!({"ess": 1.5, "effects": [{"alone": true, "attributes": {"reaction": 2}, "initiativeDice": 4}]}),
        ),
        item(
            "bioware/biowares",
            "Gland",
            json!({"ess": 1.25, "effects": [{"attributes": {"reaction": 1}, "stacksByRule": true}]}),
        ),
        item(
            "lifestyles/lifestyles",
            "Tent",
            json!({"cost": 1, "rules": {"healingDice": -3}}),
        ),
        item(
            "lifestyles/lifestyles",
            "Inn",
            json!({"cost": 1, "rules": {"healingDice": 3}}),
        ),
    ];
    base
}

/// The whole sheet by these rules.
pub(crate) fn sheet(base: &CharacterBase, rules: &[Rule]) -> ComputedCharacter {
    let mut base = base.clone();
    let build = base.build.as_mut().unwrap();
    build.house.rules = rules.iter().map(|r| (*r, 1)).collect();
    let mut c = SR6Rules.apply_improvements(&base, &[]);
    c.pools = sr6::pools(&c, &[] as &[SkillFacts]);
    sr6::arm(&mut c);
    c
}

fn with(rule: Rule) -> ComputedCharacter {
    sheet(&sample(), &[rule])
}

fn weapon<'a>(c: &'a ComputedCharacter, name: &str) -> &'a super::sr6_gear::arms::Sr6Weapon {
    let all = &c.sr6.as_ref().unwrap().weapons;
    all.iter().find(|w| w.name == name).unwrap()
}

fn pool(c: &ComputedCharacter, skill: &str) -> i32 {
    let mut all = c.pools.skills.iter();
    all.find(|s| s.name == skill).unwrap().pool.unwrap()
}

fn test(c: &ComputedCharacter, name: &str) -> i32 {
    c.pools.tests.iter().find(|t| t.name == name).unwrap().value
}

#[test]
fn swc_p150_the_strong_can_do_without_agility() {
    let usual = sheet(&sample(), &[]);
    let c = with(Rule::StrengthForAgility);
    assert_eq!(weapon(&usual, "Mop").strong, None);
    for name in ["Mop", "Unarmed"] {
        let (before, now) = (weapon(&usual, name), weapon(&c, name));
        assert_eq!(
            (now.pool, now.attack_ratings),
            (before.pool, before.attack_ratings)
        );
        let strong = now.strong.as_ref().unwrap();
        assert_eq!(strong.pool, before.pool.unwrap() + 5);
        assert_eq!(strong.attack_rating, before.attack_ratings[0].unwrap() - 5);
    }
    assert_eq!(
        (&weapon(&c, "Feather").strong, &weapon(&c, "Hose").strong),
        (&None, &None)
    );
}

#[test]
fn swc_p150_strength_adds_to_melee_damage() {
    let mut base = sample();
    let damage = |base: &CharacterBase, name| {
        let c = sheet(base, &[Rule::StrongDamage]);
        weapon(&c, name).damage.clone()
    };
    assert_eq!(
        ["Mop", "Feather", "Hose", "Unarmed"].map(|n| damage(&base, n)),
        ["4S", "3S", "4S", "5S"]
    );
    base.attributes.strength = 10;
    assert_eq!(["Mop", "Unarmed"].map(|n| damage(&base, n)), ["5S", "7S"]);
    // What has such a bonus of its own doesn't get both.
    base.attributes.strength = 7;
    base.items[0].data["rules"]["strongDamage"] = json!({"strength": 7, "damage": 1});
    assert_eq!(damage(&base, "Mop"), "4S");
    base.attributes.strength = 6;
    assert_eq!(["Mop", "Unarmed"].map(|n| damage(&base, n)), ["3S", "3S"]);
}

#[test]
fn swc_p150_strength_holds_a_burst_down() {
    let mut base = sample();
    let close = |base: &CharacterBase| {
        let c = sheet(base, &[Rule::StrongRecoil]);
        let modes = &weapon(&c, "Hose").modes;
        modes
            .iter()
            .map(|m| m.attack_ratings[0].unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(close(&base), [8, 6]);
    base.attributes.strength = 12;
    assert_eq!(close(&base), [9, 7]);
    base.items[2].data["offhand"] = json!("True");
    assert_eq!(close(&base), [7, 5]);
}

#[test]
fn swc_p151_a_turn_can_start_with_six_minor_actions() {
    let minor = |c: ComputedCharacter| c.sr6.unwrap().minor_actions;
    assert_eq!(minor(sheet(&sample(), &[])), 5);
    assert_eq!(minor(with(Rule::SixMinorActions)), 6);
}

#[test]
fn swc_p149_the_gland_adds_to_everything() {
    let reaction = |c: ComputedCharacter| c.computed_attributes.reaction;
    assert_eq!(reaction(sheet(&sample(), &[])), 6);
    assert_eq!(reaction(with(Rule::StackingGland)), 7);
    // But nothing goes above the most that can be added.
    let mut base = sample();
    base.items[3].data["effects"][0]["attributes"]["reaction"] = json!(4);
    assert_eq!(reaction(sheet(&base, &[Rule::StackingGland])), 8);
}

#[test]
fn swc_p153_fast_reflexes_twitch() {
    let (usual, c) = (sheet(&sample(), &[]), with(Rule::TwitchyReflexes));
    assert_eq!(pool(&c, "Con"), (pool(&usual, "Con") - 4).max(0));
    assert_eq!(pool(&c, "Engineering"), pool(&usual, "Engineering"));
    let skill = c.pools.skills.iter().find(|s| s.name == "Engineering");
    assert_eq!(skill.unwrap().situational[0].value, -4);
    // Switched off, they do nothing.
    let mut base = sample();
    base.items[3].equipped = false;
    let calm = sheet(&base, &[Rule::TwitchyReflexes]);
    assert_eq!(pool(&calm, "Con"), pool(&usual, "Con"));
}

#[test]
fn swc_p145_healing_can_be_easier() {
    let healing = |rules: &[Rule]| sheet(&sample(), rules).sr6.unwrap().healing;
    // Essence 3.25, of which 1.25 went into bioware.
    let usual = healing(&[]);
    assert_eq!(
        (usual.threshold, usual.ports, usual.bioware),
        (1, None, None)
    );
    let bio = healing(&[Rule::BiowareHeals]);
    assert_eq!((bio.threshold, bio.bioware), (0, Some(125)));
    let ports = healing(&[Rule::HealingPorts]).ports.unwrap();
    assert_eq!(
        (ports.pool, ports.threshold),
        (usual.pool.map(|p| p + 2), 3)
    );
}

#[test]
fn swc_p145_the_best_home_counts_for_healing() {
    let (usual, c) = (sheet(&sample(), &[]), with(Rule::LifestyleHealing));
    for name in ["Healing: Stun", "Healing: Physical"] {
        assert_eq!(test(&c, name), test(&usual, name) + 3);
    }
    let mut base = sample();
    base.items.truncate(6);
    let c = sheet(&base, &[Rule::LifestyleHealing]);
    assert_eq!(
        test(&c, "Healing: Physical"),
        test(&usual, "Healing: Physical") - 3
    );
    // Game data made before says nothing about it, which isn't kept quiet.
    base.items[5].data = json!({"cost": 1});
    let c = sheet(&base, &[Rule::LifestyleHealing]);
    assert!(
        c.unapplied
            .iter()
            .any(|n| n.to_string().starts_with("Tent"))
    );
}

#[test]
fn someone_with_all_essence_and_implants_is_not_natural() {
    let mut base = sample();
    base.items.truncate(3);
    let natural = |base: &CharacterBase| sheet(base, &[]).sr6.unwrap().healing.natural;
    assert!(natural(&base));
    base.items = vec![item("cyberware/cyberwares", "Plug", json!({"ess": 0.5}))];
    (base.purchases.sr6.transhuman, base.essence_hole) = (1, 50);
    assert_eq!(sheet(&base, &[]).computed_attributes.essence, 600);
    assert!(!natural(&base));
}

#[test]
fn swc_p143_a_table_can_change_how_edge_comes() {
    use super::sr6_edge::Sr6Edge;
    let edge = |rules: &[Rule]| sheet(&sample(), rules).sr6.unwrap().edge;
    let usual = Sr6Edge {
        most: 2,
        ..Default::default()
    };
    assert_eq!(edge(&[]), usual);
    let per_test = Sr6Edge {
        most: 3,
        per_test: true,
        bank: true,
        ..usual
    };
    assert_eq!(edge(&[Rule::EdgePerTest, Rule::EdgeBank]), per_test);
}

#[test]
fn swc_p144_the_edge_of_cheap_qualities_does_not_last() {
    let fleeting = |rules: &[Rule]| {
        let play = sheet(&sample(), rules).sr6.unwrap().play;
        let all = play.reminders.into_iter();
        all.map(|r| (r.source, r.fleeting)).collect::<Vec<_>>()
    };
    let all = |socks| {
        [
            ("Lucky Socks".to_string(), socks),
            ("Lucky Coat".to_string(), false),
        ]
    };
    assert_eq!(fleeting(&[]), all(false));
    assert_eq!(fleeting(&[Rule::CheapEdge]), all(true));
}

#[test]
fn swc_p145_wounds_can_bleed_and_kill() {
    let states = |rules: &[Rule]| {
        let play = sheet(&sample(), rules).sr6.unwrap().play;
        let all = play.states.into_iter();
        all.filter(|s| ["bleeding", "deaths-door"].contains(&s.id.as_str()))
            .collect::<Vec<_>>()
    };
    assert!(states(&[]).is_empty());
    let all = states(&[Rule::Bleeding, Rule::DeathsDoor]);
    let blood = all[0].status.as_ref().unwrap();
    assert!(blood.unresisted && blood.damage == "Physical");
    // As many rounds as Body.
    assert_eq!(all[1].most, 6);
}

#[test]
fn swc_p148_aspected_magicians_can_do_more() {
    use crate::model::magic::MagicTradition::{self, *};
    let magic = |talent: MagicTradition, rules: &[Rule]| {
        let mut base = sample();
        // Nothing here takes Essence.
        base.items.clear();
        (base.magic_tradition, base.attributes.magic) = (Some(talent), Some(4));
        let magic = sheet(&base, rules).sr6.unwrap().magic.unwrap();
        (magic.dram_soaks, magic.batch)
    };
    let rule = [Rule::BetterAspected];
    assert_eq!(magic(AspectedEnchanting, &[]), (false, 1));
    assert_eq!(magic(AspectedEnchanting, &rule), (false, 4));
    assert_eq!(magic(AspectedSorcery, &rule), (true, 1));
    assert_eq!(magic(AspectedConjuring, &rule), (true, 1));
    assert_eq!(magic(Magician, &rule), (false, 1));
}
