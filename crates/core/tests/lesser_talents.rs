//! SR5 talents beside those of the core rulebook. What the priorities give is invented here; the
//! game data has the real numbers.

use personafix_core::engine::{learning, magic, spell_limits};
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    magic::MagicTradition::{self, *},
    priority::PriorityLevel::{self, *},
};
use personafix_core::rules::{sr5::SR5Rules, sr5_priority, traits::CharacterRules};
use serde_json::{Value, json};

fn build(method: BuildMethod) -> BuildSettings {
    let row = |level: &str, tradition: &str, magic: u8| json!({"level": level, "tradition": tradition, "magic": magic, "source": "XX"});
    let mut apprentice = row("B", "Apprentice", 4);
    apprentice["groups"] = json!(["Sorcery", "Conjuring"]);
    apprentice["count"] = json!(1);
    apprentice["rating"] = json!(3);
    let mut explorer = row("C", "Explorer", 3);
    explorer["skills"] = json!(["Assensing", "Arcana"]);
    explorer["count"] = json!(1);
    explorer["rating"] = json!(5);
    let all = [
        apprentice,
        explorer,
        row("C", "Enchanter", 2),
        row("D", "Aware", 1),
    ];
    BuildSettings {
        method,
        sr5_talents: serde_json::from_value(json!(all)).unwrap(),
        ..BuildSettings::standard(Edition::SR5)
    }
}

fn quality(kind: MagicTradition, choice: &str) -> Value {
    let name = kind.quality().unwrap();
    let mut bonus = json!({"enableattribute": {"name": "MAG"}});
    bonus["unlockskills"] = match kind {
        Apprentice => json!(["Sorcery", "Conjuring"]),
        Enchanter => json!("Enchanting"),
        _ => json!(name),
    };
    if kind == Apprentice {
        bonus["limitspellcategory"] = json!("");
        bonus["limitspiritcategory"] = json!("");
    }
    json!({"id": name, "name": name, "quality_type": "Positive", "cost": 15, "source": "XX",
        "page": "1", "improvements": [], "incompatible_with": [], "free": true, "choice": choice,
        "data": {"name": name, "bonus": bonus}})
}

fn draft(kind: MagicTradition, level: PriorityLevel, magic: u8, more: Value) -> CharacterDraft {
    let mut all = json!({
        "name": "Test", "edition": "SR5", "metatype": "Human", "magic_tradition": kind,
        "build": build(BuildMethod::SumToTen),
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": magic,
            "resonance": null,
        },
        "skills": [], "skill_groups": [],
        "qualities": [quality(kind, "Health, Spirit of Air")],
        "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "nuyen_spent": 0, "creation_points_spent": 0,
        "priority_selection": {"metatype": "E", "attributes": "A", "magic_or_resonance": level,
            "skills": "B", "resources": "D"},
    });
    for (key, value) in more.as_object().unwrap() {
        all[key] = value.clone();
    }
    serde_json::from_value(all).unwrap()
}

fn group(name: &str, rating: u8, free: u8) -> Value {
    json!({"name": name, "skills": [format!("{name} skill")], "rating": rating, "free": free,
        "categories": ["Magical Active"]})
}

fn skill(name: &str, group: Option<&str>, rating: u8, free: u8) -> Value {
    json!({"id": name, "name": name, "rating": rating, "free": free, "linked_attribute": "MAG",
        "group": group, "category": "Magical Active", "improvements": [], "specializations": []})
}

fn computed(d: &CharacterDraft) -> ComputedCharacter {
    SR5Rules.apply_improvements(&d.as_base(), &[])
}

fn wrong(d: &CharacterDraft, field: &str) -> bool {
    let errors = SR5Rules.validate_creation(d);
    errors.iter().any(|e| e.field.starts_with(field))
}

const ROWS: [(MagicTradition, PriorityLevel, u8); 4] = [
    (Apprentice, B, 4),
    (Explorer, C, 3),
    (Enchanter, C, 2),
    (Aware, D, 1),
];

#[test]
fn each_is_there_where_the_table_has_it() {
    for (kind, own, magic) in ROWS {
        for level in [A, B, C, D] {
            let d = draft(kind, level, magic, json!({}));
            assert_eq!(
                !wrong(&d, "magic_tradition"),
                level == own,
                "{kind:?} {level:?}"
            );
        }
        assert!(!wrong(
            &draft(kind, own, magic, json!({})),
            "attributes.magic"
        ));
        assert!(wrong(
            &draft(kind, own, magic - 1, json!({})),
            "attributes.magic"
        ));
        // Special points raise it.
        let raised = draft(kind, own, magic + 1, json!({}));
        let lines = SR5Rules.budget(&raised);
        assert_eq!(lines.iter().find(|b| b.key == "special").unwrap().spent, 1);
    }
}

#[test]
fn one_of_the_groups_is_free() {
    let with = |groups: Value| draft(Apprentice, B, 4, json!({"skill_groups": groups}));
    assert!(!wrong(
        &with(json!([group("Sorcery", 3, 3)])),
        "skill_groups"
    ));
    assert!(!wrong(
        &with(json!([group("Conjuring", 3, 3)])),
        "skill_groups"
    ));
    assert!(wrong(
        &with(json!([group("Sorcery", 4, 4)])),
        "skill_groups"
    ));
    assert!(wrong(
        &with(json!([group("Stealth", 3, 3)])),
        "skill_groups"
    ));
    let both = json!([group("Sorcery", 3, 3), group("Conjuring", 3, 3)]);
    assert!(wrong(&with(both), "skill_groups"));
}

#[test]
fn only_the_named_skills_are_free() {
    let with = |skills: Value| draft(Explorer, C, 3, json!({"skills": skills}));
    assert!(!wrong(
        &with(json!([skill("Assensing", None, 5, 5)])),
        "skills"
    ));
    assert!(wrong(
        &with(json!([skill("Assensing", None, 6, 6)])),
        "skills"
    ));
    assert!(wrong(
        &with(json!([skill("Astral Combat", None, 5, 5)])),
        "skills"
    ));
    let two = json!([skill("Assensing", None, 5, 5), skill("Arcana", None, 5, 5)]);
    assert!(wrong(&with(two), "skills"));
}

#[test]
fn each_learns_only_what_it_may() {
    for (kind, level, magic) in ROWS {
        let c = computed(&draft(kind, level, magic, json!({})));
        let groups = ["Sorcery", "Conjuring", "Enchanting"]
            .map(|g| learning::unlocked(&c.base, &c.effects, "Some", "Magical Active", g));
        let spells = ["Combat", "Health", "Rituals", "Enchantments"]
            .map(|s| spell_limits::allows(&c.base, &c.effects, s, "LOS", ""));
        let (own_groups, own_spells) = match kind {
            Apprentice => ([true, true, false], [false, true, false, false]),
            Enchanter => ([false, false, true], [true, true, false, true]),
            _ => ([false; 3], [false; 4]),
        };
        assert_eq!((groups, spells), (own_groups, own_spells), "{kind:?}");
        assert!(learning::unlocked(
            &c.base,
            &c.effects,
            "Assensing",
            "Magical Active",
            ""
        ));
        // Of those in the core rulebook only full magicians project (p. 313).
        let projects = magic::of(&c).astral.is_some();
        assert_eq!(projects, kind == Explorer, "{kind:?}");
    }
}

/// Without a choice nothing says which spells it can't learn.
#[test]
fn an_apprentice_chooses_a_kind_of_spell() {
    let unsaid = json!({"qualities": [quality(Apprentice, "")]});
    let d = draft(Apprentice, B, 4, unsaid);
    assert!(wrong(&d, "qualities"));
    let c = computed(&d);
    assert!(!spell_limits::allows(
        &c.base, &c.effects, "Combat", "LOS", ""
    ));
    assert!(!wrong(&draft(Apprentice, B, 4, json!({})), "qualities"));
}

#[test]
fn bought_with_karma_it_starts_at_one() {
    for (kind, ..) in ROWS {
        let mut d = draft(kind, B, 1, json!({"priority_selection": null}));
        d.build = Some(build(BuildMethod::Karma));
        for field in ["attributes.magic", "magic_tradition", "qualities"] {
            assert!(!wrong(&d, field), "{kind:?} {field}");
        }
    }
}

/// Saved before these were talents.
#[test]
fn an_older_character_still_has_its_magic() {
    let mut d = draft(Explorer, C, 3, json!({"magic_tradition": null}));
    d.build.as_mut().unwrap().sr5_talents.clear();
    let c = computed(&d);
    assert_eq!(c.computed_attributes.magic, Some(3));
    assert!(learning::unlocked(
        &c.base,
        &c.effects,
        "Assensing",
        "Magical Active",
        ""
    ));
    let old = serde_json::to_value(BuildSettings::standard(Edition::SR5)).unwrap();
    let mut old = old.as_object().unwrap().clone();
    old.remove("sr5_talents");
    let old: BuildSettings = serde_json::from_value(old.into()).unwrap();
    assert!(old.sr5_talents.is_empty());
    assert_eq!(sr5_priority::start(&old, C, Explorer), None);
    assert_eq!(sr5_priority::start(&old, C, Magician), Some(3));
}

#[test]
fn an_apprentice_calls_only_the_chosen_kind_of_spirit() {
    let mut d = draft(Apprentice, B, 4, json!({}));
    d.items = serde_json::from_value(json!([{
        "id": "t", "kind": "traditions/traditions", "name": "Any", "rating": 0, "quantity": 1,
        "data": {"spirits": {"spiritcombat": "Spirit of Fire", "spirithealth": "Spirit of Air"}},
    }]))
    .unwrap();
    let own = magic::of(&computed(&d)).spirits;
    let own: Vec<_> = own.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(own, ["Spirit of Air"]);
}
