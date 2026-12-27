//! SR5 aspected magicians: core rulebook p. 65 and 69. The entries are invented.

use personafix_core::engine::{learning, magic, spell_limits};
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    magic::MagicTradition::{self, *},
    priority::PriorityLevel,
};
use personafix_core::rules::{
    sr5::SR5Rules,
    sr5_priority::{free_group, starting_magic},
    traits::CharacterRules,
};
use serde_json::{Value, json};

const KINDS: [(MagicTradition, &str); 3] = [
    (AspectedSorcery, "Sorcery"),
    (AspectedConjuring, "Conjuring"),
    (AspectedEnchanting, "Enchanting"),
];

/// Magic at priority C, and nothing learned.
fn draft(tradition: MagicTradition, more: Value) -> CharacterDraft {
    let mut all = json!({
        "name": "Test", "edition": "SR5", "metatype": "Human", "magic_tradition": tradition,
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": 3,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "nuyen_spent": 0, "creation_points_spent": 0,
        "priority_selection": {"metatype": "E", "attributes": "A", "magic_or_resonance": "C",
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

fn skill(name: &str, group: Option<&str>) -> Value {
    json!({"id": name, "name": name, "rating": 1, "linked_attribute": "MAG", "group": group,
        "category": "Magical Active", "improvements": [], "specializations": []})
}

fn computed(d: &CharacterDraft) -> ComputedCharacter {
    SR5Rules.apply_improvements(&d.as_base(), &[])
}

fn wrong(d: &CharacterDraft, field: &str) -> bool {
    let errors = SR5Rules.validate_creation(d);
    errors.iter().any(|e| e.field == field)
}

fn spent(d: &CharacterDraft, key: &str) -> i64 {
    let lines = SR5Rules.budget(d);
    lines.iter().find(|b| b.key == key).unwrap().spent
}

#[test]
fn the_priority_gives_magic_and_a_group() {
    use PriorityLevel::*;
    for (kind, name) in KINDS {
        let magic = PriorityLevel::ALL.map(|level| starting_magic(level, kind));
        assert_eq!(magic, [None, Some(5), Some(3), Some(2), None], "{name}");
        assert_eq!(free_group(A, kind), None);
        assert_eq!(free_group(B, kind), Some((name, 4)));
        assert_eq!(free_group(C, kind), Some((name, 2)));
        assert_eq!(free_group(D, kind), None);
    }
    assert_eq!(free_group(B, Magician), None);
}

#[test]
fn the_group_is_free_up_to_its_rating_and_no_other_is() {
    for (kind, name) in KINDS {
        let with = |g: Value| draft(kind, json!({"skill_groups": [g]}));
        let free = with(group(name, 3, 2));
        assert!(!wrong(&free, "skill_groups"), "{name}");
        assert_eq!(spent(&free, "skill_groups"), 1);
        assert_eq!(spent(&free, "free_groups"), 1);
        assert!(wrong(&with(group(name, 3, 3)), "skill_groups"));
        assert!(wrong(&with(group("Stealth", 2, 2)), "skill_groups"));
    }
    let magician = draft(Magician, json!({"skill_groups": [group("Sorcery", 2, 2)]}));
    assert!(wrong(&magician, "skill_groups"));
}

#[test]
fn only_one_kind_of_magic_can_be_learned() {
    for (kind, name) in KINDS {
        let c = computed(&draft(kind, json!({})));
        let can =
            |skill, group| learning::unlocked(&c.base, &c.effects, skill, "Magical Active", group);
        for (_, other) in KINDS {
            assert_eq!(can("Some", other), other == name, "{name}, {other}");
        }
        assert!(can("Assensing", ""));
        for (_, other) in KINDS {
            let one = draft(kind, json!({"skills": [skill("Some", Some(other))]}));
            assert_eq!(wrong(&one, "skills"), other != name, "{name}, {other}");
        }
    }
}

#[test]
fn spells_go_with_the_kind() {
    let may = |kind, category| {
        let c = computed(&draft(kind, json!({})));
        spell_limits::allows(&c.base, &c.effects, category, "LOS", "")
    };
    assert_eq!(
        ["Combat", "Rituals", "Enchantments"].map(|c| may(AspectedSorcery, c)),
        [true, true, false]
    );
    assert_eq!(
        ["Combat", "Rituals", "Enchantments"].map(|c| may(AspectedConjuring, c)),
        [false; 3]
    );
    assert_eq!(
        ["Combat", "Rituals", "Enchantments"].map(|c| may(AspectedEnchanting, c)),
        [true, false, true]
    );
    assert_eq!(
        ["Combat", "Rituals", "Enchantments"].map(|c| may(Magician, c)),
        [true; 3]
    );
}

#[test]
fn only_a_full_magician_projects() {
    let astral = |kind| {
        let now = computed(&draft(kind, json!({})));
        magic::of(&now).astral.is_some()
    };
    assert!(astral(Magician));
    for kind in [
        AspectedSorcery,
        AspectedConjuring,
        AspectedEnchanting,
        Adept,
        MysticAdept,
    ] {
        assert!(!astral(kind), "{kind:?}");
    }
}

/// However it is made, it has its Magic, and only its own group can be learned.
#[test]
fn every_way_of_making_a_character_can_make_one() {
    for (kind, name) in KINDS {
        for method in [
            BuildMethod::Priority,
            BuildMethod::SumToTen,
            BuildMethod::Karma,
            BuildMethod::LifeModules,
        ] {
            let by_priority = matches!(method, BuildMethod::Priority | BuildMethod::SumToTen);
            let made = |of: &str| {
                let group = Some(of);
                let mut d = draft(kind, json!({"skills": [skill("Some", group)]}));
                let mut build = BuildSettings::standard(Edition::SR5);
                build.method = method;
                d.build = Some(build);
                if !by_priority {
                    (d.priority_selection, d.attributes.magic) = (None, Some(1));
                }
                d
            };
            let own = made(name);
            for field in ["attributes.magic", "magic_tradition", "skills"] {
                assert!(!wrong(&own, field), "{method:?} {name}: {field}");
            }
            for (_, other) in KINDS.iter().filter(|(_, other)| *other != name) {
                assert!(wrong(&made(other), "skills"), "{method:?} {name}: {other}");
            }
        }
    }
}
