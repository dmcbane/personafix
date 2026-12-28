//! Rebuilds the characters with which the user's own book explains the other ways to make one.
//! What to expect is in the ignored `vendor/sr6-book/expected/`: nothing from the book is here.

use std::collections::BTreeMap;

use personafix_core::{
    model::{
        character::CharacterDraft,
        magic::MagicTradition,
        priority::PrioritySelection,
        qualities::{Quality, QualityType},
        skills::{Skill, Specialization},
        sr6_life::{ANY_TYPE, LifeStep, Sr6Life},
        sr6_methods::Sr6Method,
        validation::ValidationSeverity,
    },
    rules::{sr6::SR6Rules, sr6_life_path::apply, traits::CharacterRules},
};
use personafix_data::{
    sr6::{metatypes, presets, settle, skills},
    sr6_life::modules,
    sr6_matrix::resonance,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::SqlitePool;

#[derive(Deserialize)]
struct Expected {
    examples: Vec<Example>,
    lives: Vec<Life>,
}

#[derive(Deserialize)]
struct Life {
    name: String,
    method: String,
    metatype: String,
    /// Name, karma, the part of the life or the number of the module, and level.
    qualities: Vec<(String, i32, serde_json::Value, u8)>,
    life: Sr6Life,
    steps: Vec<serde_json::Value>,
    attributes: BTreeMap<String, u8>,
    skills: BTreeMap<String, u8>,
    contacts: BTreeMap<String, (u8, u8)>,
    nuyen: i64,
    karma_left: i64,
    /// Bought at the end, and what is left then.
    karma: BTreeMap<String, u8>,
    karma_left_after: i64,
}

#[derive(Deserialize)]
struct Example {
    name: String,
    method: String,
    metatype: String,
    priorities: Option<PrioritySelection>,
    talent: Option<MagicTradition>,
    attributes: BTreeMap<String, u8>,
    adjusted: BTreeMap<String, u8>,
    karma: BTreeMap<String, u8>,
    /// Name, rank and specialization.
    skills: Vec<(String, u8, Option<String>)>,
    /// How many complex forms; which doesn't matter.
    #[serde(default)]
    forms: usize,
    /// Used, and available.
    budget: BTreeMap<String, (i64, i64)>,
}

fn expected() -> Expected {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/sr6-book/expected/sr6create.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

async fn pool() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    SqlitePool::connect(&url).await.unwrap()
}

/// Someone of this metatype who has nothing yet.
async fn blank(pool: &SqlitePool, method: &str, metatype: &str) -> CharacterDraft {
    let all = presets(pool).await.unwrap();
    let preset = all.iter().find(|p| p.settings.name == method);
    let preset = preset.unwrap_or_else(|| panic!("no {method}"));
    let all = metatypes(pool).await.unwrap();
    let mut all = all.iter();
    let option = all.find(|m| m.limits.metatype.name() == metatype).unwrap();
    let mut draft: CharacterDraft = serde_json::from_value(json!({
        "name": "", "edition": "SR6", "metatype": metatype,
        "racial_limits": option.limits, "build": preset.settings,
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap();
    settle(pool, &mut draft).await.unwrap();
    draft
}

fn errors(draft: &CharacterDraft) -> Vec<String> {
    let all = SR6Rules.validate_creation(draft).into_iter();
    let errors = all.filter(|e| e.severity == ValidationSeverity::Error);
    let errors = errors.map(|e| e.message);
    // They stop before the shopping.
    errors
        .map(String::from)
        .filter(|e| !e.contains("nuyen left"))
        .collect()
}

fn check_budget(name: &str, draft: &CharacterDraft, wanted: &BTreeMap<String, (i64, i64)>) {
    let budget = SR6Rules.budget(draft);
    for (key, wanted) in wanted {
        let line = budget.iter().find(|b| b.key == *key).unwrap();
        let ours = (line.spent, line.available.unwrap());
        assert_eq!(ours, *wanted, "{name}: {key}");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_examples_with_points_come_out_as_printed() {
    let pool = pool().await;
    let facts = skills(&pool).await.unwrap();
    let forms = resonance(&pool).await.unwrap().forms;
    let expected = expected().examples;
    assert!(!expected.is_empty());
    for example in &expected {
        let name = &example.name;
        let mut draft = blank(&pool, &example.method, &example.metatype).await;
        draft.priority_selection = example.priorities.clone();
        draft.magic_tradition = example.talent;
        let mut attributes = serde_json::to_value(&draft.attributes).unwrap();
        for (name, value) in &example.attributes {
            attributes[name] = json!(value);
        }
        draft.attributes = serde_json::from_value(attributes).unwrap();
        draft.purchases.attribute_adjusted = example.adjusted.clone();
        draft.purchases.attribute_karma = example.karma.clone();
        for (name, rating, special) in &example.skills {
            let fact = facts.iter().find(|f| f.name == *name).unwrap();
            let special = special.iter().map(|name| Specialization {
                name: name.clone(),
                bonus: 2,
                ..Default::default()
            });
            draft.skills.push(Skill {
                name: name.clone(),
                linked_attribute: fact.attribute.clone(),
                rating: *rating,
                specializations: special.collect(),
                ..Default::default()
            });
        }
        let known = forms.iter().filter(|f| f.pick.is_none());
        draft.complex_forms = known.take(example.forms).map(|f| f.entry.clone()).collect();
        assert_eq!(draft.complex_forms.len(), example.forms);
        assert_eq!(errors(&draft), Vec::<String>::new(), "{name}");
        check_budget(name, &draft, &example.budget);
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_life_in_the_book_comes_out_as_printed() {
    let pool = pool().await;
    let facts = skills(&pool).await.unwrap();
    let all = modules(&pool).await.unwrap();
    let lives = expected().lives;
    assert!(!lives.is_empty());
    for wanted in lives {
        let name = &wanted.name;
        let mut draft = blank(&pool, &wanted.method, &wanted.metatype).await;
        let mut life = wanted.life;
        for step in wanted.steps {
            let module = all.iter().find(|m| m.name == step["module"]).unwrap();
            let mut chosen = step.clone();
            chosen["module"] = serde_json::to_value(module).unwrap();
            life.steps.push(LifeStep::deserialize(&chosen).unwrap());
        }
        for (name, cost, place, level) in wanted.qualities {
            let list = match place.as_u64() {
                Some(i) => &mut life.steps[i as usize].qualities,
                None => {
                    let parts = ["born", "growing", "coming"];
                    let part = parts.iter().position(|p| place == **p).unwrap();
                    &mut life.early_qualities[part]
                }
            };
            list.push(name.clone());
            let quality_type = match cost < 0 {
                true => QualityType::Negative,
                false => QualityType::Positive,
            };
            draft.qualities.push(Quality {
                name,
                cost,
                level,
                quality_type,
                data: Some(json!({})),
                ..Default::default()
            });
        }
        draft.purchases.sr6.life = Some(life);
        apply(&mut draft, &facts).unwrap();
        assert_eq!(errors(&draft), Vec::<String>::new(), "{name}");
        let have = serde_json::to_value(&draft.attributes).unwrap();
        for (attribute, value) in &wanted.attributes {
            assert_eq!(have[attribute], *value, "{name}: {attribute}");
        }
        let ranks = draft.skills.iter().map(|s| (s.name.clone(), s.rating));
        assert_eq!(ranks.collect::<BTreeMap<_, _>>(), wanted.skills, "{name}");
        let people = draft.contacts.iter();
        let people = people.map(|c| (c.name.clone(), (c.connection, c.loyalty)));
        assert_eq!(people.collect::<BTreeMap<_, _>>(), wanted.contacts);
        let left = |draft: &CharacterDraft, key: &str| {
            let budget = SR6Rules.budget(draft);
            let line = budget.iter().find(|b| b.key == key).unwrap();
            line.available.unwrap() - line.spent
        };
        assert_eq!(left(&draft, "resources"), wanted.nuyen, "{name}");
        assert_eq!(left(&draft, "karma"), wanted.karma_left, "{name}");
        draft.purchases.attribute_karma = wanted.karma;
        apply(&mut draft, &facts).unwrap();
        assert_eq!(errors(&draft), Vec::<String>::new(), "{name}");
        assert_eq!(left(&draft, "karma"), wanted.karma_left_after, "{name}");
    }
}

/// Without this, a module could name something that nobody can choose.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_module_fits_the_method() {
    let pool = pool().await;
    let facts = skills(&pool).await.unwrap();
    let presets = presets(&pool).await.unwrap();
    let mut methods = presets.iter().map(|p| &p.settings.sr6_method);
    let rules = methods.find_map(|m| match m {
        Some(Sr6Method::LifePath(rules)) => Some(rules),
        _ => None,
    });
    let rules = rules.unwrap();
    let skill = |name: &String| facts.iter().any(|f| f.name == *name && !f.knowledge);
    assert!(rules.childhood_skills.iter().all(skill));
    let all = modules(&pool).await.unwrap();
    assert!(all.len() > 80);
    for m in &all {
        let known = |t: &String| t == ANY_TYPE || rules.contact_types.contains(t);
        assert!(m.contact_types.iter().all(known), "{}", m.name);
        // Those who give contact points say for whom.
        let spent = m.event || (m.contact_points > 0) != m.contact_types.is_empty();
        assert!(spent, "{}", m.name);
        for choice in &m.choices {
            assert!(choice.choose > 0 && choice.bonus > 0, "{}", m.name);
        }
    }
}

/// The optional tests against addiction find it by its name, and start with its first level.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn a_failed_test_against_addiction_finds_its_quality() {
    let all = personafix_data::sr6::qualities(&pool().await)
        .await
        .unwrap();
    let mut named = all.offers.iter();
    let found = named.find(|o| o.quality.name == personafix_core::engine::sr6_habits::ADDICTION);
    let levels: Vec<u8> = found.unwrap().prices.iter().map(|p| p.level).collect();
    assert_eq!(levels, [1, 2, 3, 4, 5, 6]);
}
