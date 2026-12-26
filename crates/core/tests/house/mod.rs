//! A plain new character, and what the rules say of it.
#![allow(dead_code)]

use std::collections::BTreeMap;

use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::CharacterDraft,
    edition::Edition,
    items::OwnedItem,
    rule_table::Rule,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

pub fn rules(edition: Edition) -> &'static dyn CharacterRules {
    match edition {
        Edition::SR4 => &SR4Rules,
        _ => &SR5Rules,
    }
}

/// A human with 3 in everything. With priorities there are skill points and karma.
pub fn runner(edition: Edition, method: BuildMethod) -> CharacterDraft {
    let mut draft: CharacterDraft = serde_json::from_value(json!({
        "name": "Runner", "edition": edition, "metatype": "Human", "racial_limits": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 2, "essence": 600, "magic": null,
            "resonance": null
        },
        "skills": [], "skill_groups": [], "knowledge_skills": [], "qualities": [],
        "augmentations": [], "spells": [], "adept_powers": [], "complex_forms": [],
        "contacts": [], "weapons": [], "armor": [], "gear": [], "vehicles": [], "items": [],
        "priority_selection": null, "magic_tradition": null, "tradition_name": null,
        "creation_points_spent": 0, "nuyen_spent": 0
    }))
    .unwrap();
    draft.racial_limits = rules(edition).racial_limits(&draft.metatype);
    let mut build = BuildSettings::standard(edition);
    build.method = method;
    draft.build = Some(build);
    if method == BuildMethod::Priority {
        draft.priority_selection = serde_json::from_value(json!({
            "metatype": "D", "attributes": "A", "magic_or_resonance": "E", "skills": "B",
            "resources": "C",
        }))
        .unwrap();
    }
    draft
}

/// The table's own rules.
pub fn build(draft: &mut CharacterDraft) -> &mut BTreeMap<Rule, i32> {
    &mut draft.build.as_mut().unwrap().house.rules
}

fn line(draft: &CharacterDraft, key: &str) -> i64 {
    let all = rules(draft.edition).budget(draft);
    let found = all.iter().find(|b| b.key == key);
    found.unwrap_or_else(|| panic!("no {key} in {all:?}")).spent
}

pub fn points(draft: &CharacterDraft, key: &str) -> i64 {
    line(draft, key)
}

/// With priorities only the sum is shown; the plain character spends no other karma.
pub fn karma_on(draft: &CharacterDraft, key: &str) -> i64 {
    let priority = draft.priority_selection.is_some();
    line(draft, if priority { "karma" } else { key })
}

pub fn problems(draft: &CharacterDraft) -> Vec<String> {
    let all = rules(draft.edition).validate_creation(draft).into_iter();
    all.map(|e| e.message.into()).collect()
}

pub fn item(kind: &str, name: &str, rating: i32, mut data: Value, children: Vec<Value>) -> Value {
    data["name"] = name.into();
    json!({"id": format!("{kind}:{name}"), "kind": kind, "name": name, "rating": rating,
           "data": data, "children": children})
}

pub fn items(all: Vec<Value>) -> Vec<OwnedItem> {
    serde_json::from_value(all.into()).unwrap()
}
