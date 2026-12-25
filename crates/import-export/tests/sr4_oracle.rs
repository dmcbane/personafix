//! Imports the characters that come with Chummer's SR4 version and checks our accounts of them.

use std::path::{Path, PathBuf};

use personafix_core::model::character::{CharacterBase, CharacterDraft};
use personafix_core::rules::{sr4::SR4Rules, sr4_bp, traits::CharacterRules};
use personafix_import_export::sr4;

fn as_draft(base: &CharacterBase) -> CharacterDraft {
    let mut json = serde_json::to_value(base).unwrap();
    json["creation_points_spent"] = 0.into();
    json["nuyen_spent"] = 0.into();
    serde_json::from_value(json).unwrap()
}

fn saves(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            saves(&path, out);
        } else if path.extension().is_some_and(|e| e == "chum") {
            out.push(path);
        }
    }
}

fn load(folder: &str) -> Vec<(String, serde_json::Value, CharacterBase)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/ChummerGenSR4/bin/saves");
    let mut paths = vec![];
    saves(&root.join(folder), &mut paths);
    let mut out = vec![];
    for path in paths {
        let name = path.strip_prefix(&root).unwrap().display().to_string();
        let raw = sr4::parse_file(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let base = sr4::import_sr4(&raw, "c", "id").unwrap_or_else(|e| panic!("{name}: {e}"));
        out.push((name, raw, base));
    }
    out
}

#[test]
#[ignore = "needs vendor/"]
fn archetypes_cost_exactly_400_bp_and_are_legal() {
    let all = load("examples");
    assert_eq!(all.len(), 16);
    let mut wrong = vec![];
    for (name, raw, base) in &all {
        let draft = as_draft(base);
        let limits = draft.racial_limits.clone().unwrap();
        let total = sr4_bp::total(&draft, &limits);
        // Saved before Chummer made Uncouth double social skills, and marked as such.
        let undoubled = match name.as_str() {
            "examples/Enforcer.chum" => 24,
            "examples/Hacker.chum" => 4,
            _ => 0,
        };
        if undoubled > 0 {
            assert_eq!(raw["uncouth"], "False");
            assert!(base.notes.contains("Uncouth"), "{}", base.notes);
            assert_eq!(total, 400 + undoubled, "{name}");
            continue;
        }
        if total != 400 {
            wrong.push(format!(
                "{name}: {total} {:?}",
                sr4_bp::costs(&draft, &limits)
            ));
        }
        for e in SR4Rules.validate_creation(&draft) {
            wrong.push(format!("{name}: {}", e.message));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "needs vendor/"]
fn every_sample_imports_and_has_chummers_free_knowledge_points() {
    let all = load("");
    assert_eq!(all.len(), 398);
    for (name, raw, base) in &all {
        let draft = as_draft(base);
        let saved: i32 = raw["knowpts"].as_str().unwrap().parse().unwrap();
        assert_eq!(sr4_bp::knowledge_pool(&draft), saved, "{name}");
    }
}

#[test]
#[ignore = "needs vendor/"]
fn skills_essence_and_magic_match_the_saves() {
    let mut wrong = vec![];
    let mut both_kinds = 0;
    for (name, raw, base) in &load("") {
        let saved = |list: &str, item: &str| match &raw[list][item] {
            serde_json::Value::Array(all) => all.clone(),
            serde_json::Value::Null => vec![],
            one => vec![one.clone()],
        };
        for s in saved("skills", "skill") {
            let rating: u8 = s["rating"].as_str().unwrap().parse().unwrap();
            if rating == 0 || s["knowledge"] == "True" {
                continue;
            }
            let own = base
                .skills
                .iter()
                .any(|x| s["name"] == *x.name && x.rating == rating);
            let group = base
                .skill_groups
                .iter()
                .any(|g| g.rating == rating && g.skills.iter().any(|x| s["name"] == **x));
            if !own && !group {
                wrong.push(format!("{name}: {} {rating} is missing", s["name"]));
            }
        }

        let computed = SR4Rules.apply_improvements(base, &[]).computed_attributes;
        let kinds = |k| base.augmentations.iter().any(|a| a.augmentation_type == k);
        use personafix_core::model::augmentations::AugmentationType;
        both_kinds +=
            i32::from(kinds(AugmentationType::Cyberware) && kinds(AugmentationType::Bioware));
        let essence: f64 = raw["totaless"].as_str().unwrap().parse().unwrap();
        if (f64::from(computed.essence) / 100.0 - essence).abs() > 0.011 {
            wrong.push(format!(
                "{name}: Essence {}, saved {essence}",
                computed.essence
            ));
            continue;
        }
        for (code, ours) in [("MAG", computed.magic), ("RES", computed.resonance)] {
            let attributes = saved("attributes", "attribute");
            let a = attributes.iter().find(|a| a["name"] == code).unwrap();
            let total: u8 = a["totalvalue"].as_str().unwrap().parse().unwrap();
            if ours.is_some_and(|v| v != total) {
                wrong.push(format!("{name}: {code} {ours:?}, saved {total}"));
            }
        }
    }
    assert_eq!(both_kinds, 59);
    // Their qualities or cyberware packages change Essence or Magic, which isn't applied yet.
    let known = [
        "Rainwalker",
        "The Iron Horse",
        "Troll Samurai",
        "Ork Street Samurai",
        "Human Street Samurai",
        "Teresa Castillo",
        "Vampire Adepts",
    ];
    for name in known {
        let found = wrong
            .iter()
            .position(|w| w.contains(&format!("/{name}.chum")));
        wrong.remove(found.unwrap_or_else(|| panic!("{name} matches now; drop it from the list")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
