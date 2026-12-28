//! Taking a drug on top of another, or of itself (SR5 p. 415, SR4A p. 257). Invented drugs.

use personafix_core::engine::drugs::{self, DrugSheet};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::character::{CharacterBase, CharacterDraft, ComputedCharacter};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

fn drug(name: &str, rating: u8, bonus: Value) -> Value {
    json!({"id": name, "kind": "drugs/drugs", "name": name, "quantity": 9, "data": {
        "name": name, "category": "Drugs", "rating": rating.to_string(), "threshold": "2",
        "addictiontype": "Both", "bonus": bonus}})
}

fn user(edition: &str) -> CharacterBase {
    let quick = json!({"attribute": {"name": "REA", "value": "1"}, "initiativedice": "1"});
    let odd = json!({"attribute": [{"name": "CHA", "value": "1"}, {"name": "REA", "value": "-1"}]});
    let draft: CharacterDraft = serde_json::from_value(json!({
        "name": "Test", "edition": edition, "metatype": "Human",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 4, "logic": 2,
            "intuition": 3, "charisma": 2, "edge": 2, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
        "items": [
            drug("Quick", 5, quick),
            drug("Odd", 3, odd),
            drug("Calm", 7, json!({"attribute": {"name": "WIL", "value": "1"}})),
        ],
    }))
    .unwrap();
    draft.as_base()
}

fn change(name: &str, change: Value) -> Value {
    json!({"ItemChanged": {"item_id": name, "item_name": name, "change": change,
        "nuyen": 0, "karma": 0}})
}

fn after(edition: &str, events: &[Value]) -> ComputedCharacter {
    let rules: &dyn CharacterRules = match edition {
        "SR4" => &SR4Rules,
        _ => &SR5Rules,
    };
    let events: Vec<LedgerEvent> = serde_json::from_value(json!(events)).unwrap();
    project(&user(edition), &events, rules)
}

fn sheet(c: &ComputedCharacter, name: &str) -> DrugSheet {
    drugs::of(c)
        .into_iter()
        .find(|d| d.item_id == name)
        .unwrap()
}

/// SR5 p. 415: the ratings of those that overlap, against Body + Willpower.
#[test]
fn drugs_with_a_shared_effect_overlap() {
    let sober = after("SR5", &[]);
    // How many there are isn't part of the name.
    assert_eq!(sheet(&sober, "Quick").name, "Quick");
    assert!(
        drugs::of(&sober)
            .iter()
            .all(|d| d.overdose.is_none() && d.doses == 0)
    );
    let high = after("SR5", &[change("Quick", json!({"active": true}))]);
    let more = sheet(&high, "Odd").overdose.unwrap();
    assert_eq!((more.boxes, more.resist), (8, 3 + 4));
    assert_eq!(more.with, ["Quick"]);
    assert!(sheet(&high, "Calm").overdose.is_none());
    // Two doses of one overlap as well.
    let quick = sheet(&high, "Quick");
    assert_eq!((quick.doses, quick.overdose.unwrap().boxes), (1, 10));
}

/// Every dose counts, whether they were bought together or one by one.
#[test]
fn a_third_dose_counts_the_first_two() {
    let together = [
        change("Quick", json!({"active": true})),
        change("Quick", json!({"quantity": 8, "doses": 2})),
    ];
    let third = sheet(&after("SR5", &together), "Quick").overdose;
    assert_eq!(third.map(|o| o.boxes), Some(15));
    let mut base = user("SR5");
    let mut more = base.items[0].clone();
    more.id = "Quick2".into();
    base.items.push(more);
    let apart: Vec<LedgerEvent> = serde_json::from_value(json!([
        change("Quick", json!({"active": true})),
        change("Quick2", json!({"active": true})),
    ]))
    .unwrap();
    let third = sheet(&project(&base, &apart, &SR5Rules), "Quick2").overdose;
    assert_eq!(third.map(|o| o.boxes), Some(15));
}

/// SR4A p. 257, a guideline: a box for as many doses as Body.
#[test]
fn sr4_counts_the_doses() {
    let mut events = vec![change("Quick", json!({"active": true}))];
    assert!(sheet(&after("SR4", &events), "Quick").overdose.is_none());
    events.push(change("Quick", json!({"quantity": 8, "doses": 2})));
    let c = after("SR4", &events);
    let third = sheet(&c, "Quick");
    assert_eq!((third.doses, third.quantity), (2, 8.0));
    assert_eq!(third.overdose.map(|o| (o.boxes, o.resist)), Some((1, 0)));
    // Another drug has its own count.
    assert!(sheet(&c, "Odd").overdose.is_none());
    events.push(change("Quick", json!({"quantity": 7, "doses": 3})));
    assert!(sheet(&after("SR4", &events), "Quick").overdose.is_none());
}

#[test]
fn doses_end_when_it_wears_off_and_can_be_taken_back() {
    let mut events = vec![
        change("Quick", json!({"active": true})),
        change("Quick", json!({"quantity": 8, "doses": 2})),
    ];
    // Each dose is a use.
    let c = after("SR5", &events);
    assert_eq!(c.base.purchases.habits.len(), 1);
    let mut undone = events.clone();
    undone.push(json!({"Undone": {"position": 1, "what": "Quick"}}));
    let back = sheet(&after("SR5", &undone), "Quick");
    assert_eq!((back.doses, back.quantity), (1, 9.0));
    events.push(change("Quick", json!({"active": false, "quantity": 7})));
    let c = after("SR5", &events);
    assert_eq!(sheet(&c, "Quick").doses, 0);
    assert!(sheet(&c, "Odd").overdose.is_none());
}

/// Arsenal p. 73, an optional rule: only said.
#[test]
fn sr4_tells_what_tolerance_would_ask_for() {
    let told = |edition: &str, level: &str| {
        let mut base = user(edition);
        base.qualities = serde_json::from_value(json!([{"id": "q", "name": level,
            "quality_type": "Negative", "cost": -5, "source": "XX", "page": "1",
            "improvements": [], "incompatible_with": [], "choice": "Quick"}]))
        .unwrap();
        let rules: &dyn CharacterRules = if edition == "SR4" {
            &SR4Rules
        } else {
            &SR5Rules
        };
        let c = project(&base, &[], rules);
        let facts: Vec<String> = sheet(&c, "Quick")
            .facts
            .iter()
            .map(|f| f.to_string())
            .collect();
        facts.into_iter().find(|f| f.contains("tolerance"))
    };
    assert!(told("SR4", "Addiction (Mild)").unwrap().contains("2 doses"));
    assert!(
        told("SR4", "Addiction (Moderate)")
            .unwrap()
            .contains("3 doses")
    );
    assert_eq!(told("SR5", "Addiction (Mild)"), None);
}
