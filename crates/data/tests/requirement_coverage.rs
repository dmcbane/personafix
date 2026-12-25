//! Every condition in the game data must be one the requirement checker knows.

use std::collections::BTreeSet;
use std::path::Path;

use personafix_core::engine::requirements::{Facts, check};
use personafix_data::catalog::{Filter, load_dir};

/// Conditions the checker reports instead of deciding.
const NOT_DECIDED: [(&str, &str); 17] = [
    ("ess", "Essence spent on one grade of ware (@grade)"),
    (
        "parentdetails",
        "decided by details_match with the parent item",
    ),
    ("geardetails", "decided by details_match"),
    ("weapondetails", "decided by details_match"),
    ("vehicledetails", "decided by details_match"),
    ("weaponmountdetails", "limits mount options"),
    ("bodymin", "needs the vehicle"),
    ("bodymax", "needs the vehicle"),
    ("pilotmin", "needs the vehicle"),
    ("cyberwares", "SR4 count of several pieces of ware"),
    ("inherited", "SR4; Chummer never decides it either"),
    ("metagenetic", "SR4 flag on owned qualities"),
    ("skillgrouptotal", "SR4"),
    ("streetcredvsnotoriety", "SR4"),
    ("spelldescriptor", "needs spell details"),
    ("spellcategory", "needs spell details"),
    ("specialmodificationlimit", "needs weapon modifications"),
];

#[test]
#[ignore = "requires vendor data; run with: cargo test -- --ignored"]
fn every_condition_is_known() {
    let zero = |tags: &[&'static str]| tags.iter().map(|t| (*t, 0.0)).collect();
    let facts = Facts {
        identity: [
            "metatype",
            "metavariant",
            "metatypecategory",
            "tradition",
            "traditionspiritform",
            "gameplayoption",
        ]
        .map(|t| (t, String::new()))
        .into(),
        owned: [
            "quality",
            "metamagic",
            "echo",
            "art",
            "cyberware",
            "bioware",
            "critterpower",
            "power",
            "spell",
            "martialart",
            "martialtechnique",
            "program",
            "gear",
            "lifestyle",
            "lifestylequality",
            "armormod",
            "accessory",
        ]
        .map(|t| (t, vec![]))
        .into(),
        numbers: zero(&[
            "magenabled",
            "resenabled",
            "depenabled",
            "ess",
            "careerkarma",
            "initiategrade",
            "submersiongrade",
            "damageresistance",
        ]),
        attributes: [
            "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES", "DEP",
        ]
        .map(|a| (a.to_string(), (0.0, 0.0)))
        .into(),
        skills: Some(vec![]),
        knowledge_skills: Some(vec![]),
        ..Facts::default()
    };
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor");
    let mut unexpected = BTreeSet::new();
    let mut checked = 0;
    for (dir, filter) in [
        ("ChummerGenSR4/bin/data", Filter::Everything),
        ("chummer5a/Chummer/data", Filter::Everything),
        ("chummer6e/Chummer/data", Filter::SixthEditionOnly),
    ] {
        for item in load_dir(&vendor.join(dir), filter).unwrap().items {
            if item.data.get("required").is_none() && item.data.get("forbidden").is_none() {
                continue;
            }
            checked += 1;
            for tag in check(&item.data, "item", &facts).unknown {
                if !NOT_DECIDED.iter().any(|(t, _)| *t == tag) {
                    unexpected.insert(format!("{tag} ({} in {})", item.name, item.kind));
                }
            }
        }
    }
    assert!(checked > 1000, "only {checked}");
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}
