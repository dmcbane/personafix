//! Street Grimoire p. 139: an art brings one of its lessons along. Everything here is invented.

use personafix_core::engine::{arts, learning, magic, may_take, pools};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{character::ComputedCharacter, magic::Spell};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

/// Someone with this many grades and these things, and karma for ten more lessons.
fn initiate(
    grades: usize,
    items: Vec<Value>,
    spells: Vec<Value>,
    house: Value,
) -> ComputedCharacter {
    let base = serde_json::from_value(json!({
        "id": "", "campaign_id": "", "name": "", "edition": "SR5", "metatype": "Human",
        "magic_tradition": "Magician",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 5, "logic": 4,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": 6,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": spells,
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null, "items": items,
        "purchases": {"initiations": vec![json!({}); grades]},
    }))
    .unwrap();
    let mut c = SR5Rules.apply_improvements(&base, &[]);
    if let Some(rule) = house.as_str() {
        let mut build = personafix_core::model::build::BuildSettings::standard(c.base.edition);
        let rule = serde_json::from_value(json!(rule)).unwrap();
        build.house.rules.insert(rule, 1);
        c.base.build = Some(build);
    }
    c.pools = pools::of(&c, &[]);
    c.magic = magic::of(&c);
    c.total_karma_earned = 150;
    c
}

fn plain(grades: usize, items: Vec<Value>) -> ComputedCharacter {
    initiate(grades, items, vec![], Value::Null)
}

fn item(kind: &str, name: &str, grade: i32, data: Value) -> Value {
    json!({"id": format!("{kind} {name}"), "kind": kind, "name": name, "rating": grade,
        "quantity": 1, "data": data, "equipped": true})
}

fn art(name: &str, grade: i32) -> Value {
    item(arts::ART, name, grade, json!({"source": "XX"}))
}

fn metamagic(name: &str, art: &str, grade: i32, along: bool) -> Value {
    let data = json!({"source": "XX", "required": {"allof": {"art": art}}});
    let mut item = item(arts::METAMAGIC, name, grade, data);
    item["included"] = json!(along);
    item
}

fn ritual(name: &str, art: &str, along: bool) -> Value {
    json!({
        "id": name, "name": name, "category": "Rituals", "spell_type": "Mana", "range": "LOS",
        "damage": "", "duration": "I", "drain": "F", "source": "XX", "page": "1", "free": along,
        "data": {"source": "XX", "required": {"allof": {"metamagicart": art}}},
    })
}

fn learns(c: &ComputedCharacter, lesson: &Value, karma: i32) -> bool {
    let event: LedgerEvent = match lesson.get("kind") {
        Some(_) => serde_json::from_value(json!({"ItemAcquired": {
            "item": lesson, "parent_id": null, "nuyen": 0, "karma": karma}})),
        None => serde_json::from_value(json!({"SpellLearned": {
            "spell": lesson, "karma_cost": karma}})),
    }
    .unwrap();
    learning::check(c, &event).is_ok() && may_take::check(&c.base, &event).is_ok()
}

#[test]
fn an_art_brings_one_lesson() {
    let c = plain(1, vec![art("Tides", 1)]);
    assert_eq!(arts::open(&c.base), ["Tides"]);
    assert_eq!(c.magic.open_arts, ["Tides"]);
    // The grade went into the art, so it costs karma on its own and nothing with the art.
    assert!(learns(&c, &metamagic("Ebb", "Tides", 1, false), 15));
    assert!(learns(&c, &metamagic("Ebb", "Tides", 1, true), 0));
    assert!(!learns(&c, &metamagic("Ebb", "Tides", 1, true), 15));
    assert!(learns(&c, &ritual("Flood", "Tides", true), 0));
    assert!(learns(&c, &ritual("Flood", "Tides", false), 5));
    // Not of another art.
    assert!(!learns(&c, &metamagic("Glow", "Embers", 1, true), 0));
    assert!(!learns(&c, &ritual("Pyre", "Embers", true), 0));

    // Once it is learned, the next one costs what it did.
    let c = plain(1, vec![art("Tides", 1), metamagic("Ebb", "Tides", 1, true)]);
    assert!(arts::open(&c.base).is_empty());
    assert!(!learns(&c, &metamagic("Flow", "Tides", 1, true), 0));
    assert!(learns(&c, &metamagic("Flow", "Tides", 1, false), 15));
    assert_eq!(magic::learned_karma(&c.base), 0);
    let c = plain(2, vec![art("Tides", 1), metamagic("Ebb", "Tides", 1, true)]);
    assert!(learns(&c, &metamagic("Flow", "Tides", 2, false), 0));

    let known = vec![ritual("Flood", "Tides", true)];
    let c = initiate(1, vec![art("Tides", 1)], known, Value::Null);
    assert!(arts::open(&c.base).is_empty());
}

/// Such as from Chummer, where both took a grade.
#[test]
fn what_was_paid_for_stays_as_it_was() {
    let c = plain(
        2,
        vec![art("Tides", 1), metamagic("Ebb", "Tides", 2, false)],
    );
    assert!(arts::open(&c.base).is_empty());
    assert_eq!(magic::learned_karma(&c.base), 0);
    assert!(learns(&c, &metamagic("Flow", "Tides", 2, false), 15));
    // Files don't even say which art it is from.
    let mut tides = art("Tides", 1);
    tides["data"]["guid"] = json!("x");
    let mut ebb = metamagic("Ebb", "Tides", 2, false);
    ebb["data"] = json!({"guid": "y"});
    assert!(arts::open(&plain(2, vec![tides, ebb]).base).is_empty());
    // A metamagic of the core rulebook can be learned before its art.
    let c = plain(
        2,
        vec![metamagic("Ebb", "Tides", 1, false), art("Tides", 2)],
    );
    assert_eq!(arts::open(&c.base), ["Tides"]);
}

#[test]
fn each_art_brings_its_own() {
    let both = metamagic("Steam", "Tides", 2, true);
    let mut both = both;
    both["data"]["required"] = json!({"allof": {"art": ["Tides", "Embers"]}});
    let ebb = metamagic("Ebb", "Tides", 1, true);
    let arts = [art("Tides", 1), art("Embers", 2)];
    let c = plain(2, [arts.to_vec(), vec![both, ebb]].concat());
    assert!(arts::open(&c.base).is_empty());
    let c = plain(
        2,
        [arts.to_vec(), vec![metamagic("Ebb", "Tides", 1, true)]].concat(),
    );
    assert_eq!(arts::open(&c.base), ["Embers"]);
}

#[test]
fn tables_without_arts_have_none_to_enter() {
    let c = initiate(1, vec![art("Tides", 1)], vec![], json!("ignore_arts"));
    assert!(arts::open(&c.base).is_empty());
}

#[test]
fn a_new_character_needs_the_art() {
    let wrong = |items: Vec<Value>| arts::problems(&plain(1, items).base).len();
    let ebb = metamagic("Ebb", "Tides", 1, true);
    assert_eq!(wrong(vec![art("Tides", 1), ebb.clone()]), 0);
    assert_eq!(wrong(vec![ebb.clone()]), 1);
    let flow = metamagic("Flow", "Tides", 1, true);
    assert_eq!(wrong(vec![art("Tides", 1), ebb.clone(), flow]), 1);
    // Another one that was paid for takes nothing from it.
    let paid = metamagic("Flow", "Tides", 1, false);
    assert_eq!(wrong(vec![art("Tides", 1), ebb.clone(), paid]), 0);
    let mut c = initiate(
        1,
        vec![art("Tides", 1)],
        vec![
            ritual("Flood", "Tides", true),
            ritual("Drought", "Tides", false),
        ],
        Value::Null,
    );
    assert_eq!(arts::problems(&c.base).len(), 0);
    c.base.items.clear();
    assert_eq!(arts::problems(&c.base).len(), 1);
    // The table did without arts later, or a file doesn't say what it belongs to.
    let c = initiate(
        1,
        vec![art("Tides", 1), ebb.clone()],
        vec![],
        json!("ignore_arts"),
    );
    assert_eq!(arts::problems(&c.base).len(), 0);
    let mut of_file = ebb;
    of_file["data"] = json!({"guid": "y"});
    assert_eq!(wrong(vec![of_file]), 0);
    // Those of a mentor spirit and the like need none.
    let mut gift = metamagic("Ebb", "Tides", 1, true);
    gift["id"] = json!("granted:mentor:0");
    assert_eq!(wrong(vec![gift]), 0);
    let spell: Spell = serde_json::from_value(ritual("Flood", "Tides", true)).unwrap();
    let mut c = plain(1, vec![]);
    c.base.spells = vec![spell];
    assert_eq!(arts::problems(&c.base).len(), 1);
}

/// The art is taken away after its lesson was learned.
#[test]
fn a_lesson_without_its_art_is_told() {
    use personafix_core::ledger::projection::project;
    let start = plain(1, vec![]).base;
    let learned = |item: Value| json!({"ItemAcquired": {"item": item, "parent_id": null, "nuyen": 0, "karma": 0}});
    let told = |gone: Value| {
        let mut events = vec![
            learned(art("Tides", 1)),
            learned(metamagic("Ebb", "Tides", 1, true)),
        ];
        events.extend(gone.is_object().then_some(gone));
        let events: Vec<LedgerEvent> = serde_json::from_value(json!(events)).unwrap();
        let after = project(&start, &events, &SR5Rules);
        let mut all = after
            .validation_errors
            .iter()
            .map(|e| e.message.to_string());
        all.any(|m| m.contains("none of the arts"))
    };
    assert!(!told(Value::Null));
    assert!(told(json!({"ItemRemoved": {
        "item_id": format!("{} Tides", arts::ART), "item_name": "Tides", "reason": ""}})));
}
