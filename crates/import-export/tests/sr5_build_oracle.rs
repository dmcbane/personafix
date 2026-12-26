//! Imports Chummer5a's sample characters and checks what their priorities give against the totals
//! Chummer saved in the same files.

mod common;

use common::as_draft;
use personafix_core::model::rule_table::Rule;
use personafix_core::model::{
    build::{Budget, BuildMethod},
    character::CharacterBase,
    edition::Edition,
};
use personafix_core::rules::{
    sr5::SR5Rules, sr5_priority::validate_priority_selection, traits::CharacterRules,
};
use personafix_import_export::{export::sr5::export_sr5, sr5};

/// Saved by 5.202, with specializations of skills learned with karma that were paid with skill
/// points. Chummer has a rule against that since October 2017.
const POINTS_FOR_SPECIALIZATION: [&str; 3] = ["Apex Predator", "Ghile Mear", "Mittens Chargen"];

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn priorities_give_what_chummer_saved() {
    let pool = common::pool().await;
    let (mut checked, mut sum_to_ten, mut in_creation, mut wrong) = (0, 0, 0, Vec::new());
    let mut specials = 0;
    for (name, raw, base) in common::sr5_saves().await {
        let draft = |base: &CharacterBase| {
            let mut draft = as_draft(base);
            if POINTS_FOR_SPECIALIZATION.contains(&name.as_str()) {
                let build = draft.build.as_mut().unwrap();
                build.house.rules = [(Rule::PointsForSpecialization, 1)].into();
            }
            draft
        };
        let build = base
            .build
            .clone()
            .unwrap_or_else(|| panic!("{name}: no build"));
        checked += 1;
        sum_to_ten += i32::from(build.method == BuildMethod::SumToTen);

        for error in validate_priority_selection(base.priority_selection.as_ref().unwrap(), &build)
        {
            wrong.push(format!("{name}: {error}"));
        }
        let created = raw["created"] == "True";
        let saved = |field: &str| raw[field].as_str().unwrap().parse::<i64>().unwrap();
        let budget = SR5Rules.budget(&draft(&base));
        let line = |key: &str| -> &Budget { budget.iter().find(|b| b.key == key).unwrap() };
        for (key, field) in [
            ("attributes", "totalattributes"),
            ("special", "totalspecial"),
        ] {
            let ours = line(key).available.unwrap();
            if ours != saved(field) {
                wrong.push(format!("{name}: {key} {ours}, Chummer {}", saved(field)));
            }
        }

        for key in ["attributes", "special"] {
            let used = line(key);
            // The points left over are saved too, but only as "special" and "attributes" of
            // characters in creation; those spend all they have, give or take one.
            if !created && used.is_over() {
                wrong.push(format!(
                    "{name}: {key} {} of {:?}",
                    used.spent, used.available
                ));
            }
        }
        let essence = SR5Rules
            .apply_improvements(&base, &[])
            .computed_attributes
            .essence;
        let saved_essence: f64 = raw["totaless"].as_str().unwrap().parse().unwrap();
        if (f64::from(essence) / 100.0 - saved_essence).abs() > 0.011 {
            wrong.push(format!(
                "{name}: Essence {essence}, Chummer {saved_essence}"
            ));
        }
        let ours = SR5Rules.apply_improvements(&base, &[]).computed_attributes;
        for (code, ours) in [("MAG", ours.magic), ("RES", ours.resonance)] {
            let all = raw["attributes"]["attribute"].as_array().unwrap();
            let saved = all.iter().find(|a| a["name"] == code);
            let saved = saved.and_then(|a| a["totalvalue"].as_str());
            if let (Some(ours), Some(saved)) = (ours, saved) {
                specials += 1;
                if ours.to_string() != saved {
                    wrong.push(format!("{name}: {code} {ours}, Chummer {saved}"));
                }
            }
        }
        if !created {
            in_creation += 1;
            let mut left = build.points - line("karma").spent as i32;
            // Their settings let them take more negative qualities, for no more karma.
            left -= (line("qualities.negative").spent as i32 - build.quality_limit).max(0);
            if i64::from(left) != saved("karma") {
                wrong.push(format!(
                    "{name}: {left} karma left, Chummer {}",
                    saved("karma")
                ));
            }
        }

        // The build survives an export and a new import.
        let xml = export_sr5(&base, &pool).await.unwrap();
        let again = sr5::map::import_sr5(&sr5::parse_str(&xml).unwrap(), &pool, "c", "id")
            .await
            .unwrap();
        assert_eq!(again.build, base.build, "{name}");
        let budget_again = SR5Rules.budget(&draft(&again));
        for b in budget.iter().filter(|b| b.key != "karma") {
            let other = budget_again.iter().find(|o| o.key == b.key).unwrap();
            if other.spent != b.spent {
                wrong.push(format!(
                    "{name}: {} {} after export, was {}",
                    b.key, other.spent, b.spent
                ));
            }
        }
        assert_eq!(base.edition, Edition::SR5);
    }
    assert_eq!((checked, sum_to_ten, in_creation), (34, 31, 27));
    assert_eq!(specials, 28);
    // Saved by a version that kept priority Magic in the minimum, which isn't read.
    let old = wrong
        .iter()
        .position(|w| w == "Davis Jones: MAG 1, Chummer 6");
    wrong.remove(old.expect("Davis Jones matches now; drop him from the list"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What is left to spend, against what the file says. The samples were saved in 2018, and Chummer
/// has since changed how it prices lifestyles. Those that differ have the amount today's rules
/// leave, worked out separately from the same files (`docs/parity/costs-sr5.md`, section 11).
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn what_is_left_to_spend_matches() {
    let repriced = [
        ("Apex Predator", 4.5),
        ("BLUE", -243.6667),
        ("Bastion", 15.0),
        ("Gangerbean", -460.0),
        ("Gentle Earthquake", 315.0),
        ("Mittens Chargen", 2290.0),
        ("Monomax (approved) 3", 8.0),
        ("Ocelot2.0", 119.0),
        ("Popstar", 1223.0),
        ("Rez0luti0n2.0", 499.2),
        ("Skink", 110.0),
        ("Yeti-#ffffff2", 1161.0),
    ];
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr5_saves().await {
        if raw["created"] == "True" {
            continue;
        }
        checked += 1;
        let gear = as_draft(&base).gear_account();
        wrong.extend(gear.problems.iter().map(|p| format!("{name}: {p}")));
        let saved = |field: &str| raw[field].as_str().unwrap().parse::<f64>().unwrap();
        let left = saved("startingnuyen") + saved("nuyenbp") * 2000.0 - gear.cost as f64;
        let known = repriced.iter().find(|(n, _)| *n == name);
        let expected = known.map_or(saved("nuyen"), |(_, left)| *left);
        // We charge for part of a nuyen as a whole one.
        if left != expected.floor() {
            wrong.push(format!("{name}: {left} left, expected {expected}"));
        }
    }
    assert_eq!(checked, 27);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
