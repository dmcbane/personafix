//! Imports the characters that come with Chummer's SR4 version and checks our accounts of them.

mod common;

use common::{as_draft, sr4_saves};
use personafix_core::model::edition::Edition;
use personafix_core::rules::{sr4::SR4Rules, sr4_bp, traits::CharacterRules};

#[tokio::test]
#[ignore = "needs vendor/"]
async fn archetypes_cost_exactly_400_bp_and_are_legal() {
    let all = sr4_saves("examples").await;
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

#[tokio::test]
#[ignore = "needs vendor/"]
async fn every_sample_imports_and_has_chummers_free_knowledge_points() {
    let all = sr4_saves("").await;
    assert_eq!(all.len(), 398);
    for (name, raw, base) in &all {
        let draft = as_draft(base);
        let saved: i32 = raw["knowpts"].as_str().unwrap().parse().unwrap();
        assert_eq!(sr4_bp::knowledge_pool(&draft), saved, "{name}");
    }
}

#[tokio::test]
#[ignore = "needs vendor/"]
async fn skills_essence_and_magic_match_the_saves() {
    let mut wrong = vec![];
    let mut both_kinds = 0;
    for (name, raw, base) in &sr4_saves("").await {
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
        let kinds = |k| {
            base.all_augmentations()
                .iter()
                .any(|a| a.augmentation_type == k)
        };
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

#[tokio::test]
#[ignore = "needs vendor/"]
async fn attributes_match_the_saves() {
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in sr4_saves("").await {
        let sheet = SR4Rules.apply_improvements(&base, &[]);
        for (code, ours) in common::physical_and_mental(&sheet.computed_attributes) {
            let theirs = common::saved_attribute(&raw, code, "totalvalue");
            checked += 1;
            if ours != theirs {
                wrong.push(format!("{name} {code}: ours {ours}, saved {theirs}"));
            }
        }
    }
    assert!(checked > 3500, "only {checked} checked");
    assert!(
        wrong.is_empty(),
        "{} of {checked} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Finished characters rolled their starting money from what was left over: one die, assumed to be
/// left at 1, plus one for each 100 left, up to three; all times ten.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn what_is_left_over_explains_the_starting_nuyen() {
    let (mut checked, mut priced, mut wrong) = (0, 0, vec![]);
    for (name, raw, base) in sr4_saves("").await {
        let draft = as_draft(&base);
        let gear = draft.gear_account();
        wrong.extend(gear.problems.iter().map(|p| format!("{name}: {p}")));
        priced += i32::from(gear.cost > 0);
        let per_point = if raw["buildmethod"] == "Karma" {
            2_500
        } else {
            5_000
        };
        let points = i64::from(base.purchases.nuyen_points.unwrap());
        let left = points * per_point + gear.extra_nuyen - gear.cost;

        let expenses = match &raw["expenses"]["expense"] {
            serde_json::Value::Array(all) => all.clone(),
            serde_json::Value::Null => vec![],
            one => vec![one.clone()],
        };
        let start = expenses.iter().find(|e| e["reason"] == "Starting Nuyen");
        let Some(start) = start else { continue };
        let saved: f64 = start["amount"].as_str().unwrap().parse().unwrap();
        let ours = ((1 + left.div_euclid(100).min(3)) * 10).max(0);
        checked += 1;
        if ours != saved as i64 {
            wrong.push(format!("{name}: {left} left gives {ours}, saved {saved}"));
        }
    }
    assert_eq!(checked, 133);
    assert!(priced > 200, "only {priced} own something");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every save records Chummer's dice pool for every skill in the game, trained or not.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn dice_pools_match_the_saves() {
    use personafix_core::engine::pools;
    let facts = personafix_data::skills::facts(&common::pool().await, Edition::SR4).await;
    let facts = facts.unwrap();
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in sr4_saves("").await {
        let sheet = SR4Rules.apply_improvements(&base, &[]);
        let ours = pools::of(&sheet, &facts).skills;
        for s in raw["skills"]["skill"].as_array().unwrap() {
            let text = |field: &str| s[field].as_str().unwrap_or_default();
            let (skill, knowledge) = (text("name"), text("knowledge") == "True");
            if skill.is_empty() || (knowledge && text("rating") == "0") {
                continue; // native languages have no pool
            }
            let label = match text("exotic") {
                "True" if !text("spec").is_empty() => format!("{skill} ({})", text("spec")),
                _ => skill.to_string(),
            };
            let theirs: i32 = text("totalvalue").parse().unwrap();
            let found = ours
                .iter()
                .find(|p| p.name == label && p.knowledge == knowledge);
            checked += 1;
            // Chummer writes 0 for what can't be tried.
            let pool = found.map(|p| p.pool.unwrap_or(0));
            if pool != Some(theirs) {
                let detail = found.map(|p| (p.rating, p.bonus));
                wrong.push(format!(
                    "{name} {label}: ours {pool:?} {detail:?}, saved {theirs} (rating {})",
                    text("rating")
                ));
            }
        }
    }
    // What isn't applied yet, or is peculiar to the file, and how many skills it affects.
    let known = [
        ("Mystic Adept Combat Medic", 5), // Magic split between spells and powers
        ("Thomas McAllister", 1),         // mentor spirit
        ("Naga", 1),                      // mentor spirit
        ("Street Shaman", 1),             // mentor spirit
        ("Urban Anthropologist", 3),      // Resonance skills without Resonance
        ("Antiquities and Oddities", 1),  // the same
        ("Covert Ops Specialist", 1),     // saved before Incompetent did this
        ("examples/Street Samurai", 1),   // the same
        ("High Stakes Negotiator", 3),    // an old version capped other bonuses too
    ];
    for (name, count) in known {
        let before = wrong.len();
        wrong.retain(|w: &String| !w.contains(name));
        assert_eq!(before - wrong.len(), count, "{name}");
    }
    assert_eq!(checked, 31404);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
