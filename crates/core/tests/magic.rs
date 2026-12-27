//! Worked examples for the Awakened. The numbers come from the rules and Chummer's code (its line
//! is named where it decides), not from what this program answers.

use personafix_core::engine::{
    learning, magic, pools,
    requirements::{Facts, check},
};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{
    character::ComputedCharacter,
    edition::Edition,
    magic::{AdeptPower, GradeStep},
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

/// Magic 6, Willpower 5, Logic 4 and Charisma 3, with `more` on top.
fn character(edition: Edition, tradition: &str, more: Value) -> ComputedCharacter {
    let mut all = json!({
        "id": "", "campaign_id": "", "name": "", "edition": edition, "metatype": "Human",
        "magic_tradition": tradition,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 5, "logic": 4,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": 6,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
    });
    for (key, value) in more.as_object().unwrap() {
        all[key] = value.clone();
    }
    let base = serde_json::from_value(all).unwrap();
    let mut c = match edition {
        Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
        _ => SR5Rules.apply_improvements(&base, &[]),
    };
    c.pools = pools::of(&c, &[]);
    c.magic = magic::of(&c);
    c
}

fn skill(name: &str, rating: u8) -> Value {
    json!({"id": name, "name": name, "rating": rating, "linked_attribute": "MAG", "group": null,
        "improvements": [], "specializations": []})
}

fn spell(category: &str, drain: &str, more: Value) -> Value {
    let mut spell = json!({
        "id": category, "name": category, "category": category, "spell_type": "Mana",
        "range": "LOS", "damage": "", "duration": "I", "drain": drain, "source": "", "page": "",
    });
    for (key, value) in more.as_object().unwrap() {
        spell[key] = value.clone();
    }
    spell
}

fn item(kind: &str, name: &str, rating: i32, data: Value) -> Value {
    json!({"id": name, "kind": kind, "name": name, "rating": rating, "quantity": 1, "data": data,
        "equipped": true})
}

fn power(name: &str, cost: i32, rating: u8, more: Value) -> Value {
    let mut power = json!({
        "id": name, "name": name, "cost": cost, "levels": true, "rating": rating,
        "source": "", "page": "",
    });
    for (key, value) in more.as_object().unwrap() {
        power[key] = value.clone();
    }
    power
}

#[test]
fn sr5_spells_have_a_pool_and_drain() {
    let mentor = json!({"bonus": {"spellcategory": {"name": "Combat", "val": "2"}}});
    let c = character(
        Edition::SR5,
        "Magician",
        json!({
            "skills": [skill("Spellcasting", 5)],
            "items": [item("mentors/mentors", "Shark", 0, mentor)],
            "spells": [
                spell("Combat", "F-3", json!({})),
                spell("Health", "F-3", json!({"limited": true})),
                spell("Illusion", "F-3", json!({"extended": true})),
                spell("Rituals", "Special", json!({})),
            ],
        }),
    );
    let [combat, health, illusion, ritual] = c.magic.spells.as_slice() else {
        panic!("four spells");
    };
    // Spellcasting 5 + Magic 6, and what the mentor adds to one category.
    assert_eq!((combat.pool, health.pool), (Some(13), Some(11)));
    // F-3, never below 2 (Spell.cs:1150), up to a Force of twice Magic.
    assert_eq!(combat.drain_by_force, [2, 2, 2, 2, 2, 3, 4, 5, 6, 7, 8, 9]);
    // Limited spells have 2 less drain, extended ones 2 more.
    assert_eq!((&*health.drain, &*illusion.drain), ("F-5", "F-1"));
    assert_eq!(ritual.skill, "Ritual Spellcasting");
    assert_eq!((ritual.pool, &*ritual.drain), (None, "Special"));
    assert!(ritual.drain_by_force.is_empty());
}

#[test]
fn sr4_drain_is_half_the_force_rounded_down() {
    let c = character(
        Edition::SR4,
        "Magician",
        json!({
            "skills": [skill("Spellcasting", 4)],
            "spells": [
                spell("Combat", "(F/2)-1", json!({})),
                spell("Health", "(Damage Value)-2", json!({})),
            ],
        }),
    );
    let combat = &c.magic.spells[0];
    assert_eq!(combat.pool, Some(10));
    assert_eq!(
        combat.drain_by_force[..8],
        [1, 1, 1, 1, 1, 2, 2, 3],
        "never below 1"
    );
    assert_eq!(c.magic.spells[1].drain, "(Damage Value)-2");
}

#[test]
fn a_tradition_gives_drain_and_spirits() {
    let tradition = json!({
        "drain": "{WIL} + {LOG}",
        "spirits": {"spiritcombat": "Spirit of Fire", "spirithealth": "Spirit of Man"},
    });
    let c = character(
        Edition::SR5,
        "Magician",
        json!({"items": [item(magic::TRADITION, "Hermetic", 0, tradition)]}),
    );
    assert_eq!(c.magic.drain_attributes, ["WIL", "LOG"]);
    let drain = c.pools.tests.iter().find(|t| t.name == "Drain").unwrap();
    assert_eq!(drain.value, 9);
    let spirits: Vec<_> = c
        .magic
        .spirits
        .iter()
        .map(|s| (&*s.category, &*s.name))
        .collect();
    assert_eq!(
        spirits,
        [("Combat", "Spirit of Fire"), ("Health", "Spirit of Man")]
    );
}

#[test]
fn an_sr4_mystic_adept_splits_magic() {
    let c = character(
        Edition::SR4,
        "MysticAdept",
        json!({
            "purchases": {"power_points": 2},
            "skills": [skill("Spellcasting", 4), skill("Summoning", 3)],
            "spells": [spell("Combat", "(F/2)", json!({}))],
            "adept_powers": [power("Combat Sense", 50, 3, json!({}))],
        }),
    );
    assert_eq!(c.magic.magician, 4);
    assert_eq!(c.magic.spells[0].pool, Some(8));
    let summoning = c.pools.skills.iter().find(|s| s.name == "Summoning");
    assert_eq!(summoning.unwrap().pool, Some(7));
    let points = c.magic.power_points.unwrap();
    assert_eq!((points.available, points.used), (200, 150));
}

#[test]
fn an_sr5_mystic_adept_buys_power_points() {
    let c = character(
        Edition::SR5,
        "MysticAdept",
        json!({
            "purchases": {"power_points": 3},
            "skills": [skill("Spellcasting", 4)],
            "spells": [spell("Combat", "F-3", json!({}))],
            "adept_powers": [power("Combat Sense", 50, 7, json!({}))],
        }),
    );
    // Magic isn't split.
    assert_eq!(c.magic.spells[0].pool, Some(10));
    let points = c.magic.power_points.unwrap();
    assert_eq!((points.available, points.used), (300, 350));
    let problems: Vec<_> = magic::problems(&c).into_iter().map(|p| p.1).collect();
    assert_eq!(
        problems,
        [
            "Powers cost 3.50 power points; there are 3",
            "Combat Sense can't be above level 6",
        ]
    );
}

#[test]
fn sr5_powers_with_free_levels_and_a_way() {
    // One free level of Killing Hands (no levels) and two of Danger Sense. Improved
    // Reflexes costs 0.5 once and 1 a level.
    let mentor = json!({"bonus": {"specificpower": [
        {"name": "Killing Hands", "val": "1"}, {"name": "Danger Sense", "val": "2"},
    ]}});
    let quality = |name: &str| {
        json!({
            "id": name, "name": name, "cost": 5, "quality_type": "Positive", "source": "",
            "page": "", "incompatible_with": [], "improvements": [],
        })
    };

    let discount = json!({"data": {
        "adeptway": "0.25",
        "adeptwayrequires": {"required": {"oneof": {"quality": "The Warrior's Way"}}},
    }, "way": true});
    let c = character(
        Edition::SR5,
        "Adept",
        json!({
            "items": [item("mentors/mentors", "Tiger", 0, mentor)],
            "qualities": [quality("The Warrior's Way"), quality("Mentor Spirit")],
            "adept_powers": [
                power("Killing Hands", 50, 0, json!({"levels": false, "granted": true})),
                power("Danger Sense", 25, 1, json!({})),
                power("Improved Reflexes", 100, 2,
                    json!({"extra_cost": 50, "data": {"maxlevels": "3"}})),
                power("Combat Sense", 50, 2, discount),
            ],
        }),
    );
    let [hands, danger, reflexes, combat] = c.magic.powers.as_slice() else {
        panic!("four powers");
    };
    assert_eq!((hands.level, hands.cost), (1, 0));
    assert_eq!((danger.level, danger.free, danger.cost), (3, 2, 25));
    assert_eq!((reflexes.level, reflexes.cost), (2, 250));
    assert_eq!((combat.cost, combat.can_discount), (75, true));
    assert_eq!(magic::problems(&c), []);
}

#[test]
fn foci_cost_karma_and_help_only_when_bonded() {
    let focus = |bonded: bool, name: &str, rating: i32, bonus: Value| {
        let mut focus = item(
            "gear/gears",
            name,
            rating,
            json!({"category": "Foci", "bonus": bonus}),
        );
        focus["bonded"] = json!(bonded);
        focus
    };
    let spellcasting = json!({
        "spellcategory": {"name": {"$text": "Combat", "@precedence": "0"}, "val": "Rating"},
    });
    let with = |edition, bonded: bool| {
        character(
            edition,
            "Magician",
            json!({
                "skills": [skill("Spellcasting", 5)],
                "spells": [spell("Combat", "F", json!({}))],
                "items": [
                    focus(bonded, "Spellcasting Focus, Combat", 3, spellcasting.clone()),
                    focus(true, "Power Focus", 2, json!({})),
                ],
            }),
        )
    };
    assert_eq!(with(Edition::SR5, false).magic.spells[0].pool, Some(11));
    assert_eq!(with(Edition::SR5, true).magic.spells[0].pool, Some(14));
    // SR5: Force x 2 for a spell focus and x 6 for a power focus. SR4: x 4 and x 8.
    assert_eq!(magic::bonding_karma(&with(Edition::SR5, true)), 6 + 12);
    assert_eq!(magic::bonding_karma(&with(Edition::SR5, false)), 12);
    assert_eq!(magic::bonding_karma(&with(Edition::SR4, true)), 12 + 16);
}

#[test]
fn a_focus_can_have_a_karma_price_of_its_own() {
    let mut key = item(
        "gear/gears",
        "Glass Key",
        0,
        json!({"category": "Foci", "bondingKarma": "7"}),
    );
    key["bonded"] = json!(true);
    let c = character(Edition::SR4, "Magician", json!({"items": [key]}));
    assert_eq!(magic::bonding_karma(&c), 7);
}

#[test]
fn too_many_foci_and_spirits_are_named() {
    let foci = (0..7).map(|n| {
        let mut focus = item(
            "gear/gears",
            &format!("Sustaining Focus, {n}"),
            5,
            json!({"category": "Foci"}),
        );
        focus["bonded"] = json!(true);
        focus
    });
    let spirits = (0..4).map(|n| {
        let mut spirit = item(magic::SPIRIT, &format!("Spirit {n}"), 4, json!({}));
        spirit["bonded"] = json!(true);
        spirit
    });
    let items: Vec<Value> = foci.chain(spirits).collect();
    let c = character(Edition::SR5, "Magician", json!({ "items": items }));
    let problems: Vec<_> = magic::problems(&c).into_iter().map(|p| p.1).collect();
    assert_eq!(
        problems,
        [
            "7 foci are bonded; Magic allows 6",
            "Bonded foci have Force 35 together; Magic allows 30",
            "4 spirits are bound; 3 is the most",
        ]
    );
}

#[test]
fn grades_get_dearer_and_discounts_are_rounded_up() {
    let step = |group, ordeal, schooling| GradeStep {
        group,
        ordeal,
        schooling,
    };
    let none = step(false, false, false);
    // 10 + 3 a grade in both editions.
    assert_eq!(magic::grade_karma(Edition::SR5, 1, none), 13);
    assert_eq!(magic::grade_karma(Edition::SR4, 4, none), 22);
    // 10% each in SR5: 13 x 0.8 = 10.4, for which a saved character paid 11.
    let both = step(false, true, true);
    assert_eq!(magic::grade_karma(Edition::SR5, 1, both), 11);
    // 20% each in SR4: 16 x 0.6 = 9.6.
    let both = step(true, true, false);
    assert_eq!(magic::grade_karma(Edition::SR4, 2, both), 10);
    assert_eq!(magic::grades_karma(Edition::SR5, &[none, none]), 13 + 16);
    let one = json!({"purchases": {"initiations": [{}]}});
    let c = character(Edition::SR5, "Magician", one.clone());
    assert_eq!(c.magic.next_grade, [16, 15, 13, 12]); // 16, 14.4, 12.8 and 11.2
    let c = character(Edition::SR4, "Magician", one);
    assert_eq!(c.magic.next_grade, [16, 13, 10]); // 16, 12.8 and 9.6
}

fn play(c: &ComputedCharacter, events: Value) -> ComputedCharacter {
    let events: Vec<LedgerEvent> = serde_json::from_value(events).unwrap();
    let mut after = project(&c.base, &events, &SR5Rules);
    after.pools = pools::of(&after, &[]);
    after.magic = magic::of(&after);
    after
}

#[test]
fn magic_grows_in_play() {
    let start = character(
        Edition::SR5,
        "MysticAdept",
        json!({
            "skills": [skill("Spellcasting", 4)],
            "adept_powers": [power("Combat Sense", 50, 2, json!({}))],
        }),
    );
    // Without a number of its own, it bought as many points as the powers need.
    assert_eq!(start.magic.power_points.unwrap().available, 100);
    let after = play(
        &start,
        json!([
            // As entries before 0.65 are, and as they are now.
            {"Initiated": {"new_grade": 1, "karma_cost": 13}},
            {"Initiated": {"new_grade": 2, "karma_cost": 15, "nuyen": 10000,
                "step": {"group": false, "ordeal": false, "schooling": true}}},
            {"SpellLearned": {"spell": spell("Combat", "F-3", json!({})), "karma_cost": 5}},
            {"PowerChanged": {"power": power("Combat Sense", 50, 3, json!({}))}},
        ]),
    );
    assert_eq!(after.initiation_grade, 2);
    assert_eq!((after.total_karma_spent, after.nuyen), (33, -10_000));
    assert_eq!(after.magic.spells[0].pool, Some(10));
    // A new level needs points that aren't there yet.
    let points = after.magic.power_points.unwrap();
    assert_eq!((points.available, points.used), (100, 150));
    let warned = |c: &ComputedCharacter| {
        let mut errors = c.validation_errors.iter();
        errors.any(|e| e.message.contains("power points"))
    };
    assert!(warned(&after));

    let after = play(
        &start,
        json!([
            {"PowerPointsChanged": {"points": 2, "karma_cost": 5}},
            {"PowerChanged": {"power": power("Combat Sense", 50, 3, json!({}))}},
        ]),
    );
    assert!(!warned(&after));
    let after = play(
        &start,
        json!([{"PowerRemoved": {"power_id": "Combat Sense", "power_name": "Combat Sense"}}]),
    );
    assert!(after.base.adept_powers.is_empty());
}

#[test]
fn what_a_tradition_taught_goes_with_it() {
    let learned = item(
        "metamagic/metamagics",
        "granted:Order:addmetamagic0",
        0,
        json!({}),
    );
    let start = character(
        Edition::SR5,
        "Magician",
        json!({"items": [item(magic::TRADITION, "Order", 0, json!({})), learned]}),
    );
    let after = play(
        &start,
        json!([{"ItemRemoved": {"item_id": "Order", "item_name": "Order", "reason": ""}}]),
    );
    assert!(after.base.items.is_empty());
}

#[test]
fn metamagics_beyond_one_a_grade_cost_karma() {
    let known = |name: &str, kind: &str| item(kind, name, 1, json!({}));
    let c = character(
        Edition::SR5,
        "Magician",
        json!({
            "purchases": {"initiations": [{}]},
            "items": [
                known("Masking", "metamagic/metamagics"),
                known("Quickening", "metamagic/arts"),
                known("Air Walking", "powers/enhancements"),
                known("granted:x:addmetamagic0", "metamagic/metamagics"),
            ],
        }),
    );
    // 15 for the second lesson of the grade, 2 for an enhancement.
    assert_eq!(magic::learned_karma(&c.base), 17);
}

/// Mentor Spirit asks for the quality Magician, which a priority replaces.
#[test]
fn a_talent_from_a_priority_counts_as_the_quality() {
    let mentor = json!({"required": {"oneof": {"quality": ["Magician", "Adept"]}}});
    let allowed = |tradition: Value, priority: Value| {
        let mut c = character(Edition::SR5, "Magician", json!({}));
        c.base.magic_tradition = serde_json::from_value(tradition).unwrap();
        c.base.priority_selection = serde_json::from_value(priority).unwrap();
        let facts = Facts::from_draft(&c.base.as_draft(), 6.0);
        check(&mentor, "quality", &facts).allowed()
    };
    let priority = json!({"metatype": "A", "attributes": "B", "magic_or_resonance": "C",
        "skills": "D", "resources": "E"});
    assert!(allowed(json!("Magician"), priority.clone()));
    assert!(!allowed(json!("Technomancer"), priority.clone()));
    assert!(!allowed(json!(null), priority));
    // Without priorities the quality itself is needed.
    assert!(!allowed(json!("Magician"), json!(null)));
}

/// Way of the Adept p. 13-14. The Way and its powers are invented.
#[test]
fn an_sr4_way_favors_some_powers_one_for_two_points_of_magic() {
    let lists = json!({
        "": ["Kneading", {"name": "Better Hands", "choice": ["Baking", "Icing"]}],
        "The Brewer's Way": ["Hops"],
    });
    let powers = |names: &[(&str, &str)], way: Value, magic: u8, pick: &str| {
        let one = |(n, (name, choice)): (usize, &(&str, &str))| {
            json!({"id": n.to_string(), "name": name, "cost": 100, "rating": 1, "levels": false,
                "source": "", "page": "", "choice": choice, "way": true, "data": {}})
        };
        let all: Vec<Value> = names.iter().enumerate().map(one).collect();
        let quality = json!({"id": "w", "name": "The Baker's Way", "cost": 10, "source": "",
            "quality_type": "Positive", "page": "", "incompatible_with": [], "improvements": [],
            "data": way, "choice": pick});
        let mut c = character(
            Edition::SR4,
            "Adept",
            json!({"adept_powers": all, "qualities": [quality]}),
        );
        c.computed_attributes.magic = Some(magic);
        c.magic = magic::of(&c);
        let wrong = magic::problems(&c).into_iter().map(|(_, p)| p.to_string());
        let wrong: Vec<String> = wrong.filter(|p| p.contains("cheaper")).collect();
        (c, wrong)
    };
    let known = json!({"favoredpowers": lists});
    let two = [("Kneading", ""), ("Better Hands", "Icing")];
    let (c, wrong) = powers(&two, known.clone(), 5, "");
    assert_eq!(wrong, [""; 0]);
    assert!(
        c.magic
            .powers
            .iter()
            .all(|p| p.can_discount && p.cost == 75)
    );

    let (_, wrong) = powers(&two, known.clone(), 3, "");
    assert_eq!(wrong, ["A Way makes 2 powers cheaper; Magic allows 1"]);

    let odd = [("Hops", ""), ("Better Hands", "Fencing")];
    let (c, wrong) = powers(&odd, known.clone(), 6, "");
    assert_eq!(
        wrong,
        ["Hops", "Better Hands"].map(|n| format!("No Way of the character makes {n} cheaper"))
    );
    assert!(!c.magic.powers.iter().any(|p| p.can_discount));
    // Some Ways take over the list of another.
    let (_, wrong) = powers(&odd[..1], known.clone(), 6, "The Brewer's Way");
    assert_eq!(wrong, [""; 0]);
    // In play a new one is refused; what is there already stays.
    let (c, _) = powers(&two, known.clone(), 3, "");
    let mut power = c.base.adept_powers[0].clone();
    let event = |power: &AdeptPower| LedgerEvent::PowerChanged {
        power: Box::new(power.clone()),
    };
    assert!(learning::check(&c, &event(&power)).is_ok());
    power.id = "new".to_string();
    let why = |c, power: &AdeptPower| learning::check(c, &event(power)).unwrap_err().to_string();
    assert_eq!(
        why(&c, &power),
        "A Way makes 3 powers cheaper; Magic allows 1"
    );
    power.name = "Hops".to_string();
    assert_eq!(
        why(&c, &power),
        "No Way of the character makes Hops cheaper"
    );
    power.way = false;
    assert!(learning::check(&c, &event(&power)).is_ok());
    // Without the lists of the book the player has to know.
    let (_, wrong) = powers(&odd, json!({}), 6, "");
    assert_eq!(wrong, [""; 0]);
}

/// Reagents of another tradition work at half strength (SR5 p. 316).
#[test]
fn reagents_of_another_tradition_count_half() {
    let reagents = |id: &str, choice: &str, quantity: i32| {
        let data = json!({"category": "Magical Supplies", "bonus": {"selecttradition": ""}});
        let mut one = item("gear/gears", "Odd Reagents", 0, data);
        one["id"] = json!(id);
        one["choice"] = json!(choice);
        one["quantity"] = json!(quantity);
        one
    };
    let mut lodge = reagents("e", "Theirs", 1);
    lodge["name"] = json!("Lodge Materials");
    let mut bag = item("gear/gears", "Bag", 0, json!({"category": "Bags"}));
    bag["children"] = json!([reagents("d", "Theirs", 3)]);
    let mut items = vec![
        reagents("a", "Mine", 8),
        reagents("b", "Theirs", 8),
        reagents("c", "", 5),
        lodge,
        bag,
    ];
    let counted = |items: &Vec<Value>| {
        let c = character(Edition::SR5, "Magician", json!({"items": items}));
        let all = c.magic.reagents.iter();
        all.map(|r| (r.item_id.clone(), r.drams, r.strength))
            .collect::<Vec<_>>()
    };
    let is = |id: &str, drams: f64, strength: f64| (id.to_string(), drams, strength);
    // Without a tradition none is another one's.
    assert_eq!(counted(&items)[1], is("b", 8.0, 8.0));
    items.push(item(magic::TRADITION, "Mine", 0, json!({})));
    let found = counted(&items);
    assert_eq!(
        found,
        [
            is("a", 8.0, 8.0),
            is("b", 8.0, 4.0),
            is("c", 5.0, 5.0),
            is("d", 3.0, 1.5)
        ]
    );
}

/// SR4: no more metamagics than Magic and the initiate grade together (Street Magic p. 52).
#[test]
fn magic_and_grade_limit_sr4_metamagics() {
    let learn = |edition, known: usize| {
        let known =
            (0..known).map(|n| item("metamagic/metamagics", &format!("Trick {n}"), 0, json!({})));
        let known: Vec<_> = known.collect();
        let step = json!({"group": false, "ordeal": false, "schooling": false});
        let mut c = character(
            edition,
            "Magician",
            json!({"items": known, "purchases": {"initiations": [step]}}),
        );
        c.total_karma_earned = 100;
        let one = item("metamagic/metamagics", "Another", 0, json!({}));
        let event = LedgerEvent::ItemAcquired {
            item: serde_json::from_value(one).unwrap(),
            parent_id: None,
            nuyen: 0,
            karma: 15,
        };
        learning::check(&c, &event)
    };
    // Magic 6 and grade 1.
    assert_eq!(learn(Edition::SR4, 6), Ok(()));
    assert!(
        learn(Edition::SR4, 7)
            .unwrap_err()
            .to_string()
            .contains('7')
    );
    assert_eq!(learn(Edition::SR5, 7), Ok(()));
}
