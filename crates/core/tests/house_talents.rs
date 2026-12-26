//! What a table's own rules change about skills, spells, complex forms, foci and those who serve,
//! with the numbers worked out by hand.

mod house;

use house::{build, item, items, rules, runner};
use personafix_core::engine::{
    learning, magic,
    pools::{self, SkillFacts, SkillPool},
    requirements::{Facts, check},
    resonance,
};
use personafix_core::model::{
    build::BuildMethod,
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    magic::{GradeStep, MagicTradition},
    qualities::Quality,
    rule_table::Rule,
};
use serde_json::{Value, json};

fn compute(d: &CharacterDraft) -> ComputedCharacter {
    let fact = |name: &str, attribute: &str, defaults| SkillFacts {
        name: name.to_string(),
        attribute: attribute.to_string(),
        defaults,
        ..Default::default()
    };
    let facts = [
        fact("Pistols", "AGI", true),
        fact("Computer", "LOG", true),
        fact("Spellcasting", "MAG", false),
    ];
    let mut now = rules(d.edition).apply_improvements(&d.as_base(), &[]);
    now.total_karma_earned = 500;
    now.pools = pools::of(&now, &facts);
    now.magic = magic::of(&now);
    now.resonance = resonance::of(&now);
    now.learning = learning::of(&now, &facts);
    now
}

fn problems(d: &CharacterDraft) -> Vec<String> {
    let now = compute(d);
    let all = magic::problems(&now).into_iter();
    all.chain(resonance::problems(&now, true))
        .map(|p| p.1.into())
        .collect()
}

fn quality(bonus: Value) -> Quality {
    Quality {
        name: "Test".to_string(),
        data: Some(json!({ "bonus": bonus })),
        ..Default::default()
    }
}

fn pistols(d: &CharacterDraft) -> SkillPool {
    let mut all = compute(d).pools.skills.into_iter();
    all.find(|s| s.name == "Pistols").unwrap()
}

fn skills(all: &[(&str, &str, u8)]) -> Value {
    all.iter()
        .map(|(name, attribute, rating)| {
            json!({"id": name, "name": name, "linked_attribute": attribute, "rating": rating,
                   "group": null, "specializations": []})
        })
        .collect()
}

#[test]
fn sr4_skills_can_be_limited_otherwise() {
    let mut d = runner(Edition::SR4, BuildMethod::BuildPoints);
    let bonus = |to_base: bool, value: &str| {
        let mut skill = json!({"name": "Pistols", "bonus": value});
        if to_base {
            skill["applytorating"] = "yes".into();
        }
        json!({ "specificskill": skill })
    };
    // Untrained: Agility 3 less 1, and 2 dice only if the table says so.
    d.qualities = vec![quality(bonus(false, "2"))];
    assert_eq!(pistols(&d).pool, Some(2));
    build(&mut d).insert(Rule::UntrainedBonuses, 1);
    assert_eq!((pistols(&d).pool, pistols(&d).bonus), (Some(4), 2));
    // Rating 4 with 4 more stops at 6.
    d.skills = serde_json::from_value(skills(&[("Pistols", "AGI", 4)])).unwrap();
    d.qualities = vec![quality(bonus(true, "4"))];
    assert_eq!(pistols(&d).rating, 6);
    build(&mut d).insert(Rule::BonusCap, 0);
    assert_eq!(pistols(&d).rating, 8);
    // 4 + 3 + 20 dice: twice 4 + 3 is less than 20, so 20 it is.
    d.qualities = vec![quality(bonus(false, "20"))];
    assert_eq!(pistols(&d).pool, Some(27));
    build(&mut d).insert(Rule::PoolCap, 1);
    assert_eq!(pistols(&d).pool, Some(20));
    // With 6 and 6 it is 24.
    d.attributes.agility = 6;
    d.skills[0].rating = 6;
    assert_eq!(pistols(&d).pool, Some(24));
}

fn magician(edition: Edition) -> CharacterDraft {
    let method = match edition {
        Edition::SR4 => BuildMethod::BuildPoints,
        _ => BuildMethod::Karma,
    };
    let mut d = runner(edition, method);
    d.magic_tradition = Some(MagicTradition::Magician);
    d.attributes.magic = Some(6);
    d.skills = serde_json::from_value(skills(&[("Spellcasting", "MAG", 4)])).unwrap();
    d
}

fn focus(name: &str, force: i32, parts: Vec<Value>) -> Value {
    let mut all = item(
        "gear/gears",
        name,
        force,
        json!({"category": "Foci"}),
        parts,
    );
    all["bonded"] = false.into();
    all
}

#[test]
fn foci_can_be_stacked() {
    for edition in [Edition::SR4, Edition::SR5] {
        let mut d = magician(edition);
        let centering = focus("Centering Focus", 2, vec![]);
        d.items = items(vec![focus("Power Focus", 4, vec![centering])]);
        let foci = |d: &CharacterDraft| compute(d).magic.foci;
        // Power 8 or 6 and centering 6 or 3 for each Force.
        let karma = if edition == Edition::SR4 { 44 } else { 30 };
        let stack = &foci(&d)[0];
        assert_eq!(foci(&d).len(), 1);
        assert_eq!((stack.force, stack.karma, stack.bonded), (6, karma, false));
        assert_eq!(stack.name, "Power Focus + Centering Focus");
        // It counts as one, with the Force of both.
        d.items[0].bonded = true;
        assert_eq!(magic::bonded_force(&compute(&d)), 6);
        assert_eq!(magic::bonding_karma(&compute(&d)), karma);
        assert_eq!(problems(&d), Vec::<String>::new());
        d.items[0].rating = 5;
        assert_eq!(
            problems(&d),
            ["Stacked foci have Force 7 together; 6 is the most"]
        );
        build(&mut d).insert(Rule::HigherStacks, 1);
        assert_eq!(problems(&d), Vec::<String>::new());
    }
}

#[test]
fn a_bonded_stack_does_what_all_its_foci_do() {
    let mut d = magician(Edition::SR5);
    let mut inner = focus("Spellcasting Focus", 2, vec![]);
    inner["data"]["bonus"] = json!({"specificskill": {"name": "Spellcasting", "bonus": "Rating"}});
    d.items = items(vec![focus("Power Focus", 1, vec![inner])]);
    let dice = |d: &CharacterDraft| {
        let all = compute(d).pools.skills;
        all.into_iter()
            .find(|s| s.name == "Spellcasting")
            .unwrap()
            .bonus
    };
    assert_eq!(dice(&d), 0);
    d.items[0].bonded = true;
    assert_eq!(dice(&d), 2);
}

#[test]
fn the_force_of_spirits_has_a_limit() {
    for edition in [Edition::SR4, Edition::SR5] {
        let mut d = magician(edition);
        let magic = i32::from(d.attributes.magic.unwrap());
        let spirit = |force| {
            items(vec![item(
                "traditions/spirits",
                "Ghost",
                force,
                json!({}),
                vec![],
            )])
        };
        let strong = |d: &CharacterDraft, new| magic::too_strong(&compute(d), new).len();
        d.items = spirit(magic);
        assert_eq!(strong(&d, true), 0);
        d.items = spirit(magic + 1);
        assert_eq!((strong(&d, true), strong(&d, false)), (1, 0));
        d.items = spirit(2 * magic + 1);
        assert_eq!(strong(&d, false), 1);
    }
    // The part of an SR4 mystic adept's Magic that goes to powers doesn't count.
    let mut d = magician(Edition::SR4);
    d.magic_tradition = Some(MagicTradition::MysticAdept);
    d.purchases.power_points = Some(2);
    d.items = items(vec![item(
        "traditions/spirits",
        "Ghost",
        5,
        json!({}),
        vec![],
    )]);
    assert_eq!(magic::too_strong(&compute(&d), true).len(), 1);
    build(&mut d).insert(Rule::SpiritForceByTotal, 1);
    assert_eq!(magic::too_strong(&compute(&d), true).len(), 0);
}

#[test]
fn the_table_says_how_many_can_serve() {
    let mut d = magician(Edition::SR5);
    let served = |kind: &str| {
        let mut all: Vec<Value> = (0..4)
            .map(|n| item(kind, &format!("Servant {n}"), 1, json!({}), vec![]))
            .collect();
        all.iter_mut().for_each(|s| s["bonded"] = true.into());
        items(all)
    };
    d.items = served("traditions/spirits");
    assert_eq!(problems(&d), ["4 spirits are bound; 3 is the most"]);
    build(&mut d).insert(Rule::BoundSpirits, 2);
    assert_eq!(problems(&d), Vec::<String>::new());

    let mut d = runner(Edition::SR5, BuildMethod::Karma);
    d.magic_tradition = Some(MagicTradition::Technomancer);
    d.attributes.resonance = Some(4);
    d.items = served("streams/spirits");
    assert_eq!(problems(&d), ["4 sprites are registered; 3 is the most"]);
    build(&mut d).insert(Rule::SpritesByLogic, 1);
    d.attributes.logic = 4;
    assert_eq!(problems(&d), Vec::<String>::new());
    build(&mut d).insert(Rule::RegisteredSprites, 0);
    assert_eq!(problems(&d), ["4 sprites are registered; 0 is the most"]);
}

#[test]
fn arts_can_be_left_out() {
    let mut d = magician(Edition::SR5);
    let needs = |tag: &str| json!({"name": "Rite", "required": {"allof": {tag: "Invocation"}}});
    let allowed = |d: &CharacterDraft, tag| {
        check(&needs(tag), "metamagic", &Facts::from_draft(d, 6.0)).allowed()
    };
    assert!(!allowed(&d, "art") && !allowed(&d, "metamagicart"));
    build(&mut d).insert(Rule::IgnoreArts, 1);
    assert!(allowed(&d, "art") && allowed(&d, "metamagicart"));
    assert!(!allowed(&d, "metamagic"));
}

#[test]
fn improved_ability_goes_by_the_skill() {
    let mut d = magician(Edition::SR5);
    d.magic_tradition = Some(MagicTradition::Adept);
    let power = |rating: u8| {
        json!([{"id": "p", "name": "Improved Ability (skill)", "cost": 50, "levels": true,
                "rating": rating, "choice": "Spellcasting", "source": "", "page": ""}])
    };
    let too_high = |d: &CharacterDraft| {
        let all = problems(d).into_iter();
        all.filter(|p| p.contains("above level"))
            .collect::<Vec<_>>()
    };
    d.skills[0].rating = 3;
    d.adept_powers = serde_json::from_value(power(2)).unwrap();
    assert_eq!(too_high(&d), Vec::<String>::new());
    // Half of 3, rounded up.
    d.adept_powers = serde_json::from_value(power(3)).unwrap();
    assert_eq!(
        too_high(&d),
        ["Improved Ability (skill) can't be above level 2"]
    );
    build(&mut d).insert(Rule::MoreImprovedAbility, 1);
    d.adept_powers = serde_json::from_value(power(5)).unwrap();
    assert_eq!(too_high(&d), Vec::<String>::new());
}

#[test]
fn sr4_forms_can_be_rolled_with_an_attribute() {
    let mut d = runner(Edition::SR4, BuildMethod::BuildPoints);
    d.magic_tradition = Some(MagicTradition::Technomancer);
    d.attributes.resonance = Some(4);
    d.attributes.logic = 5;
    d.skills = serde_json::from_value(skills(&[("Computer", "LOG", 3)])).unwrap();
    let form = |category: &str| {
        json!({"id": "f", "name": "Form", "category": category, "rating": 2, "target": "",
               "duration": "", "fading": "", "source": "", "page": "",
               "data": {"skill": "Computer"}})
    };
    d.complex_forms = serde_json::from_value(json!([form("Hacking")])).unwrap();
    let dice = |d: &CharacterDraft| compute(d).resonance.forms.remove(0);
    assert_eq!((dice(&d).pool, dice(&d).by_attribute.len()), (Some(5), 0));
    build(&mut d).insert(Rule::FormsWithAttribute, 1);
    let by = dice(&d).by_attribute;
    assert_eq!(by.len(), 8);
    assert!(by.contains(&("LOG".to_string(), 8)) && by.contains(&("BOD".to_string(), 6)));

    d.complex_forms = serde_json::from_value(json!([form("Autosoft")])).unwrap();
    let barred = "Technomancers can't learn autosofts such as Form";
    assert_eq!(problems(&d), [barred]);
    build(&mut d).insert(Rule::AutosoftForms, 1);
    assert_eq!(problems(&d), Vec::<String>::new());
}

#[test]
fn sr4_detection_spells_can_be_extended() {
    let mut d = magician(Edition::SR4);
    d.spells = serde_json::from_value(json!([
        {"id": "s", "name": "Look", "category": "Detection", "spell_type": "Mana", "range": "T",
         "damage": "", "duration": "S", "drain": "(F/2)-1", "source": "", "page": "",
         "extended": true}
    ]))
    .unwrap();
    // 2 more than half of Force 6, less 1.
    assert_eq!(compute(&d).magic.spells[0].drain_by_force[5], 4);
    assert_eq!(problems(&d), ["Look can't be cast on an extended area"]);
    build(&mut d).insert(Rule::ExtendAnyDetection, 1);
    assert_eq!(problems(&d), Vec::<String>::new());
}

#[test]
fn sustaining_costs_dice() {
    for edition in [Edition::SR4, Edition::SR5] {
        let mut d = magician(edition);
        let sustain = |d: &CharacterDraft| compute(d).pools.sustain;
        assert_eq!((sustain(&d).dice, sustain(&d).free), (2, vec![]));
        build(&mut d).insert(Rule::SustainDice, 3);
        assert_eq!(sustain(&d).dice, 3);
    }
    let mut d = magician(Edition::SR5);
    let free = |more: Value| quality(json!({ "penaltyfreesustain": more }));
    d.qualities = vec![
        free(json!({"count": "2"})),
        free(json!({"count": "1", "force": "3"})),
    ];
    assert_eq!(compute(&d).pools.sustain.free, [(3, 1), (0, 2)]);
    let drug = json!({"category": "Drugs"});
    d.items = items(vec![item("gear/gears", "Psyche", 0, drug, vec![])]);
    assert_eq!(compute(&d).pools.sustain.dice, 2);
    d.items[0].active = true;
    assert_eq!(compute(&d).pools.sustain.dice, 1);
}

#[test]
fn bonuses_to_magic_can_count_for_spirits() {
    let mut d = magician(Edition::SR5);
    let magic = i32::from(d.attributes.magic.unwrap());
    let bonus = json!({"bonus": {"specificattribute": {"name": "MAG", "val": "1"}}});
    d.items = items(vec![
        item("gear/gears", "Charm", 0, bonus, vec![]),
        item("traditions/spirits", "Ghost", magic + 1, json!({}), vec![]),
    ]);
    assert_eq!(magic::too_strong(&compute(&d), true).len(), 1);
    build(&mut d).insert(Rule::SpiritForceWithBonuses, 1);
    assert_eq!(magic::too_strong(&compute(&d), true).len(), 0);
}

#[test]
fn grades_wait_until_play() {
    let mut d = magician(Edition::SR5);
    d.purchases.initiations = vec![GradeStep::default()];
    let waits = |d: &CharacterDraft| {
        let all = rules(Edition::SR5).validate_creation(d);
        all.iter().any(|e| e.field == "initiation")
    };
    assert!(waits(&d));
    build(&mut d).insert(Rule::InitiationAtCreation, 1);
    assert!(!waits(&d));
}
