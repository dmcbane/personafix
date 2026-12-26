//! What a table's own rules change.

use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{character::CharacterBase, house_rules::HouseRules, rule_table::Rule};
use personafix_core::rules::sr5::SR5Rules;
use serde_json::json;

fn runner() -> CharacterBase {
    serde_json::from_value(json!({
        "id": "c", "campaign_id": "t", "name": "Runner", "edition": "SR5", "metatype": "Human",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 2, "essence": 600, "magic": null,
            "resonance": null
        },
        "skills": [], "skill_groups": [], "knowledge_skills": [], "qualities": [],
        "augmentations": [], "spells": [], "adept_powers": [], "complex_forms": [],
        "contacts": [], "weapons": [], "armor": [], "gear": [], "vehicles": [],
        "items": [{"id": "i", "kind": "gear/gears", "name": "Lamp", "data": {"source": "FAR"}}],
        "priority_selection": null, "magic_tradition": null, "tradition_name": null, "notes": ""
    }))
    .unwrap()
}

#[test]
fn a_table_can_change_its_rules_later() {
    let house = HouseRules {
        books: Some(vec![]),
        ..Default::default()
    };
    let mut events = vec![
        LedgerEvent::KarmaReceived {
            amount: 50,
            reason: String::new(),
            run_id: None,
        },
        LedgerEvent::AttributeImproved {
            attribute: "body".to_string(),
            from: 3,
            to: 4,
            karma_cost: 20,
        },
    ];
    let before = project(&runner(), &events, &SR5Rules);
    assert_eq!(before.other_books, []);
    events.push(LedgerEvent::HouseRulesChanged {
        house: Box::new(house.clone()),
    });
    let after = project(&runner(), &events, &SR5Rules);
    assert_eq!(after.other_books[0].name, "Lamp");
    assert_eq!(after.base.items.len(), 1);
    assert_eq!(after.base.build.unwrap().house, house);
    assert_eq!(after.total_karma_spent, before.total_karma_spent);
}

#[test]
fn prices_in_play_follow_the_rules_of_the_time() {
    use personafix_core::engine::learning;
    let improve = |karma_cost| LedgerEvent::AttributeImproved {
        attribute: "body".to_string(),
        from: 3,
        to: 4,
        karma_cost,
    };
    let change = |rule, value| LedgerEvent::HouseRulesChanged {
        house: Box::new(HouseRules {
            rules: [(rule, value)].into(),
            ..Default::default()
        }),
    };
    let mut events = vec![LedgerEvent::KarmaReceived {
        amount: 50,
        reason: String::new(),
        run_id: None,
    }];
    let check = |events: &[LedgerEvent], event: &LedgerEvent| {
        let mut now = project(&runner(), events, &SR5Rules);
        now.learning = learning::of(&now, &[]);
        learning::check(&now, event)
    };
    assert_eq!(check(&events, &improve(20)), Ok(()));
    events.push(change(Rule::AttributeKarma, 3));
    assert!(check(&events, &improve(20)).is_err());
    assert_eq!(check(&events, &improve(12)), Ok(()));
    assert!(check(&events, &change(Rule::NuyenPerKarma, 0)).is_err());
}

mod every_rule {
    use std::collections::BTreeMap;

    use personafix_core::engine::{
        arms, critter, learning, magic, matrix, movement,
        movement::Rates,
        people,
        pools::{self, SkillFacts},
        resonance,
    };
    use personafix_core::model::{
        build::{BuildMethod, BuildSettings},
        character::CharacterDraft,
        edition::Edition,
        rule_table::{Rule, RuleKind, list},
    };
    use personafix_core::rules::{
        career::starting_balance, sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules,
    };
    use serde_json::{Value, json};

    fn rules_of(edition: Edition) -> &'static dyn CharacterRules {
        match edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        }
    }

    fn item(kind: &str, name: &str, rating: i32, mut data: Value, children: Vec<Value>) -> Value {
        data["name"] = name.into();
        json!({"id": format!("{kind}:{name}"), "kind": kind, "name": name, "rating": rating,
               "data": data, "children": children})
    }

    fn focus(name: &str) -> Value {
        item(
            "gear/gears",
            name,
            2,
            json!({"category": "Foci", "cost": "1"}),
            vec![],
        )
    }

    const FOCI: [&str; 22] = [
        "Power Focus",
        "Weapon Focus",
        "Centering Focus",
        "Masking Focus",
        "Spellcasting Focus",
        "Ritual Spellcasting Focus",
        "Counterspelling Focus",
        "Sustaining Focus",
        "Summoning Focus",
        "Banishing Focus",
        "Binding Focus",
        "Anchoring Focus",
        "Shielding Focus",
        "Divining Focus",
        "Dowsing Focus",
        "Infusion Focus",
        "Symbolic Link Focus",
        "Alchemical Focus",
        "Disenchanting Focus",
        "Flexible Signature Focus",
        "Spell Shaping Focus",
        "Qi Focus",
    ];

    /// Someone with a bit of everything, much of it beyond the limits.
    fn draft(edition: Edition, method: BuildMethod, talent: &str) -> CharacterDraft {
        let mut build = BuildSettings::standard(edition);
        build.method = method;
        let matrix = talent == "Technomancer";
        let ware = |name: &str, slot: &str, grade: &str, parts: Vec<Value>| {
            let data = json!({"category": "Cyberlimb", "limbslot": slot, "ess": "0.5",
                              "cost": "100", "capacity": "1", "avail": "4R"});
            let mut ware = item("cyberware/cyberwares", name, 1, data, parts);
            ware["grade"] = json!({"name": grade, "cost": 1.0, "essence": 1.0, "avail": 0});
            ware
        };
        let part = |name: &str, rating| {
            item(
                "cyberware/cyberwares",
                name,
                rating,
                json!({"capacity": "[2]"}),
                vec![],
            )
        };
        let strong = || vec![part("Enhanced Agility", 9), part("Enhanced Strength", 9)];
        let mut items: Vec<Value> = FOCI.iter().map(|f| focus(f)).collect();
        for focus in &mut items {
            focus["bonded"] = true.into();
        }
        items.extend([
            ware("Left leg", "leg", "Betaware", strong()),
            ware("Right leg", "leg", "Deltaware", strong()),
            ware("Skull", "skull", "Gammaware", strong()),
            ware("Torso", "torso", "Standard", strong()),
            item("gear/gears", "Bomb", 0, json!({"avail": "20F", "cost": "900"}), vec![]),
            item("weapons/weapons", "Gun", 0, json!({
                "category": "Pistols", "type": "Ranged", "damage": "5P", "mode": "SA", "ammo": "6(c)",
                "cost": "100", "avail": "2"
            }), vec![]),
            item("traditions/spirits", "Ghost", 3, json!({}),
                vec![item("traditions/fettering", "Bond", 0, json!({}), vec![])]),
            item("streams/spirits", "Bug", 3, json!({}), vec![]),
            item("metamagic/metamagics", "One", 0, json!({}), vec![]),
            item("metamagic/metamagics", "Two", 0, json!({}), vec![]),
            item("powers/enhancements", "Three", 0, json!({}), vec![]),
            item("martialarts/martialarts", "Kicking", 2, json!({}), (0..7)
                .map(|n| item("martialarts/techniques", &format!("Kick {n}"), 0, json!({}), vec![]))
                .collect()),
            item("martialarts/martialarts", "Biting", 2, json!({}), vec![]),
            item("programs/programs", "Search", 0, json!({"category": "Common Programs"}), vec![]),
            item("programs/programs", "Think", 0, json!({"category": "Advanced Programs"}), vec![]),
            item("martialarts/maneuvers", "Run", 0, json!({}), vec![]),
        ]);
        if matrix {
            // With one leg the skull or the torso makes a second limb.
            items.retain(|i| i["name"] != "Right leg");
        }
        // Too much for one: it slows down, and alone it does so as well.
        let heavy = json!({"b": "30", "i": "30", "armor": "9", "category": "Armor", "cost": "1"});
        items.push(item("armor/armors", "Plate", 0, heavy, vec![]));
        if edition == Edition::SR5 {
            let more = json!({"armor": "+20", "category": "Armor", "cost": "1"});
            items.push(item("armor/armors", "Shield", 0, more, vec![]));
        }
        let quality = |name: &str, kind: &str, cost: i32, bonus: Value| {
            json!({"id": name, "name": name, "quality_type": kind, "cost": cost, "source": "",
                   "page": "", "improvements": [], "incompatible_with": [],
                   "data": {"bonus": bonus}})
        };
        let grades = json!([{"group": false, "ordeal": false, "schooling": false}]);
        let mut d: CharacterDraft = serde_json::from_value(json!({
            "name": "All", "edition": edition, "metatype": "Ork",
            "attributes": {
                "body": 9, "agility": 6, "reaction": 3, "strength": 8, "willpower": 3, "logic": 2,
                "intuition": 2, "charisma": 1, "edge": 2, "essence": 600,
                "magic": if matrix { Value::Null } else { 6.into() },
                "resonance": if matrix { 6.into() } else { Value::Null }
            },
            "skills": [
                {"id": "1", "name": "Sneaking", "linked_attribute": "AGI", "group": null,
                 "rating": 7, "karma": 7, "category": "Physical Active",
                 "specializations": [{"name": "Crowds", "bonus": 2, "karma": true}]}
            ],
            "skill_groups": [{"name": "Stealth", "skills": ["Palming"], "rating": 7, "karma": 7}],
            "knowledge_skills": [
                {"name": "Bars", "category": "Street", "rating": 9, "karma": 9,
                 "specializations": [{"name": "Beer", "bonus": 2, "karma": true}]},
                {"name": "Maps", "category": "Academic", "rating": 7, "karma": 0}
            ],
            "qualities": [
                quality("Good", "Positive", 90, json!({})),
                quality("Bad", "Negative", 95, json!({})),
                quality("Fast", "Positive", 1, json!({"initiativepass": "9", "initiativedice": "9",
                    "cyberseeker": "AGI",
                    "matrixinitiativedice": if method == BuildMethod::Karma { "9" } else { "0" }})),
            ],
            "augmentations": [],
            "spells": [
                {"id": "s", "name": "Zap", "category": "Combat", "spell_type": "Mana", "range": "LOS",
                 "damage": "S", "duration": "I", "drain": "F", "source": "", "page": ""}
            ],
            "adept_powers": [],
            "complex_forms": if matrix {
                ["Matrix", "Skillsofts"].map(form).to_vec()
            } else { vec![] },
            "contacts": [
                {"id": "k", "name": "Ann", "connection": 5, "loyalty": 5, "archetype": "", "notes": ""}
            ],
            "weapons": [], "armor": [], "gear": [], "vehicles": [],
            "items": items,
            "priority_selection": if method == BuildMethod::Priority {
                json!({"metatype": "A", "attributes": "B", "magic_or_resonance": "C",
                       "skills": "D", "resources": "E"})
            } else { Value::Null },
            "magic_tradition": talent, "tradition_name": null,
            "purchases": {
                "nuyen_points": 200, "power_points": 2,
                "initiations": if matrix { json!([]) } else { grades.clone() },
                "submersions": if matrix { grades } else { json!([]) },
                "special_start": 1
            },
            "creation_points_spent": 0, "nuyen_spent": 0
        }))
        .unwrap();
        d.racial_limits = rules_of(edition).racial_limits(&d.metatype);
        d.build = Some(build);
        d
    }

    fn form(category: &str) -> Value {
        json!({"id": category, "name": category, "category": category, "rating": 3, "target": "",
               "duration": "", "fading": "", "source": "", "page": "",
               "data": {"bonus": {}}})
    }

    /// Everything the rules make of someone, in creation and in play.
    fn outcome(d: &CharacterDraft) -> Value {
        let rules = rules_of(d.edition);
        let facts = [
            SkillFacts {
                name: "Sneaking".to_string(),
                category: "Physical Active".to_string(),
                ..Default::default()
            },
            SkillFacts {
                name: "Palming".to_string(),
                group: "Stealth".to_string(),
                ..Default::default()
            },
        ];
        let mut now = rules.apply_improvements(&d.as_base(), &[]);
        now.pools = pools::of(&now, &facts);
        now.magic = magic::of(&now);
        now.resonance = resonance::of(&now);
        now.arms = arms::of(&now, &Default::default());
        now.learning = learning::of(&now, &facts);
        now.matrix = matrix::of(&now, &Default::default());
        now.people = people::of(&now, Default::default());
        now.movement = movement::of(
            &now,
            &[Rates {
                walk: [2.0; 3],
                run: [4.0; 3],
                ..Default::default()
            }],
        );
        let mut thrifty = d.clone();
        thrifty.qualities.clear();
        thrifty.purchases.nuyen_points = Some(1);
        thrifty.build.as_mut().unwrap().points = 100_000;
        let mut rich = d.clone();
        rich.items.clear();
        rich.build.as_mut().unwrap().points = 100_000;
        let groups = learning::at_creation(&now, &facts, true).groups;
        now.base.build = None;
        let mut spirit = d.clone();
        spirit.metatype = serde_json::from_value(json!("Free Spirit")).unwrap();
        json!([
            rules.budget(d),
            rules.validate_creation(d),
            rules.budget(&thrifty),
            starting_balance(&rich, rules),
            d.item_costs().get("gear/gears:Bomb"),
            d.item_costs().get("cyberware/cyberwares:Torso"),
            groups,
            critter::points_left(&spirit),
            now
        ])
    }

    /// No rule of the list may be there for show.
    #[test]
    fn changing_any_rule_changes_something() {
        use BuildMethod::*;
        for (edition, methods) in [
            (Edition::SR4, [BuildPoints, Karma]),
            (Edition::SR5, [Priority, Karma]),
        ] {
            let mut left: Vec<Rule> = list(edition).iter().map(|f| f.rule).collect();
            for method in methods {
                for talent in ["MysticAdept", "Technomancer"] {
                    let d = draft(edition, method, talent);
                    let usual = outcome(&d);
                    left.retain(|rule| {
                        let fact = list(edition).into_iter().find(|f| f.rule == *rule).unwrap();
                        let mut other = d.clone();
                        let value = match (fact.kind, fact.usual) {
                            (RuleKind::Switch, usual) => 1 - usual.unwrap(),
                            (RuleKind::Percent, Some(usual)) => usual + 50,
                            (_, Some(usual)) => usual + 6,
                            (_, None) => 8,
                        };
                        let rules = BTreeMap::from([(*rule, value)]);
                        other.build.as_mut().unwrap().house.rules = rules;
                        outcome(&other) == usual
                    });
                }
            }
            assert!(left.is_empty(), "{edition}: nothing comes of {left:?}");
        }
    }
}
