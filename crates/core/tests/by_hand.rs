//! What players write about one thing they own, and bonuses they make up.

use personafix_core::engine::{arms, bonus_guide::average, by_hand::bonus_counts, prices};
use personafix_core::ledger::events::{ItemChange, LedgerEvent};
use personafix_core::ledger::projection::project;
use personafix_core::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition::{self, SR4, SR5, SR6},
    items::{ByHand, MADE_UP, OwnedItem},
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};
use serde_json::{Value, json};

fn item(kind: &str, data: Value) -> OwnedItem {
    OwnedItem {
        id: "it".to_string(),
        kind: kind.to_string(),
        name: "Spanner".to_string(),
        data,
        ..Default::default()
    }
}

fn after(edition: Edition, item: OwnedItem, by_hand: ByHand) -> ComputedCharacter {
    let mut base = average(edition);
    base.items = vec![item];
    let change = ItemChange {
        by_hand: Some(by_hand),
        ..Default::default()
    };
    let event = LedgerEvent::ItemChanged {
        item_id: "it".to_string(),
        item_name: "Spanner".to_string(),
        change: Box::new(change),
        nuyen: 0,
        karma: 0,
    };
    let rules: Box<dyn CharacterRules> = match edition {
        SR4 => Box::new(SR4Rules),
        SR5 => Box::new(SR5Rules),
        SR6 => Box::new(SR6Rules),
    };
    project(&base, &[event], rules.as_ref())
}

fn bonus(edition: Edition) -> Value {
    match edition {
        SR6 => json!([{"attributes": {"body": 2}}]),
        _ => json!({"specificattribute": {"name": "BOD", "val": "2"}}),
    }
}

#[test]
fn a_thing_does_what_was_written_about_it() {
    for edition in [SR4, SR5, SR6] {
        let own = ByHand {
            bonus: bonus(edition),
            ..Default::default()
        };
        for kind in ["gear/gears", "armor/armors"] {
            let mut thing = item(kind, json!({"cost": "7"}));
            let now = after(edition, thing.clone(), own.clone());
            assert_eq!(now.computed_attributes.body, 5, "{edition} {kind}");
            thing.stored = "At home".to_string();
            let now = after(edition, thing, own.clone());
            assert_eq!(now.computed_attributes.body, 3, "{edition} {kind}");
        }
    }
}

#[test]
fn a_name_and_a_price_of_its_own() {
    for edition in [SR4, SR5, SR6] {
        let own = ByHand {
            name: "Old Faithful".to_string(),
            price: Some(3),
            ..Default::default()
        };
        let mut thing = item("gear/gears", json!({"cost": "7"}));
        thing.quantity = 2.0;
        let now = after(edition, thing.clone(), own);
        let now = &now.base.items[0];
        assert_eq!(now.name, "Spanner");
        assert_eq!(now.label(), "Old Faithful (Spanner) ×2");
        assert_eq!(prices::shown(&thing, edition), 14);
        assert_eq!(prices::shown(now, edition), 6);
        // Taken back.
        let back = after(edition, now.clone(), ByHand::default());
        assert_eq!(back.base.items[0], thing);
        assert!(!serde_json::to_string(&thing).unwrap().contains("by_hand"));
    }
}

#[test]
fn made_up_bonuses_count_on_top_and_cost_nothing() {
    for edition in [SR4, SR5, SR6] {
        let data = match edition {
            SR6 => json!({"effects": bonus(edition)}),
            _ => {
                let mut bonus = bonus(edition);
                bonus["@unique"] = json!("custom");
                json!({ "bonus": bonus })
            }
        };
        let mut base = average(edition);
        let made_up = |id: &str| OwnedItem {
            id: id.to_string(),
            ..item(MADE_UP, data.clone())
        };
        base.items = vec![made_up("a")];
        let of = |base: &CharacterBase| match edition {
            SR4 => SR4Rules.apply_improvements(base, &[]),
            SR5 => SR5Rules.apply_improvements(base, &[]),
            SR6 => SR6Rules.apply_improvements(base, &[]),
        };
        assert_eq!(of(&base).computed_attributes.body, 5, "{edition}");
        assert_eq!(base.as_draft().items_price(), (0.0, vec![]));
        base.items[0].equipped = false;
        assert_eq!(of(&base).computed_attributes.body, 3, "{edition}");
    }
}

/// Where the best of several bonuses counts, or one kind shuts out the others.
#[test]
fn a_bonus_by_hand_is_on_top_of_the_best() {
    for edition in [SR4, SR5] {
        let mut best = json!({"name": "BOD", "val": "3"});
        best["@precedence"] = json!("0");
        let thing = item("gear/gears", json!({"bonus": {"specificattribute": best}}));
        let own = ByHand {
            bonus: bonus(edition),
            ..Default::default()
        };
        let now = after(edition, thing, own);
        assert_eq!(now.computed_attributes.body, 8, "{edition}");
    }
}

/// The app offers a bonus where it does something, and nowhere else.
#[test]
fn a_bonus_is_offered_where_it_counts() {
    let nest = |outer: &str, inner: &str| {
        let mut out = item(outer, json!({}));
        out.id = "out".to_string();
        out.children = vec![item(inner, json!({}))];
        out
    };
    let cases = |edition| {
        [
            (item("gear/gears", json!({})), true),
            (item("weapons/weapons", json!({})), edition != SR6),
            (item("vehicles/vehicles", json!({})), false),
            (item("drugs/drugs", json!({})), true),
            (nest("armor/armors", "armor/mods"), true),
            (nest("weapons/weapons", "weapons/accessories"), false),
            (nest("vehicles/vehicles", "gear/gears"), false),
        ]
    };
    for edition in [SR4, SR5, SR6] {
        for (mut thing, counts) in cases(edition) {
            let what = format!("{edition} {thing:?}");
            let mut base = average(edition);
            base.items = vec![thing.clone()];
            assert_eq!(bonus_counts(&base, "it"), counts, "{what}");
            let own = ByHand {
                bonus: bonus(edition),
                ..Default::default()
            };
            thing.active = true;
            let now = after(edition, thing, own);
            let body = if counts { 5 } else { 3 };
            assert_eq!(now.computed_attributes.body, body, "{what}");
        }
    }
}

#[test]
fn sheets_show_both_names() {
    for edition in [SR4, SR5] {
        let own = ByHand {
            name: "Old Faithful".to_string(),
            ..Default::default()
        };
        let club = json!({"category": "Clubs", "type": "Melee", "damage": "2P", "ap": "0"});
        let now = after(edition, item("weapons/weapons", club), own);
        let all = arms::of(&now, &Default::default()).weapons;
        let names: Vec<_> = all.iter().map(|w| w.name.as_str()).collect();
        assert!(names.contains(&"Old Faithful (Spanner)"), "{names:?}");
    }
}
