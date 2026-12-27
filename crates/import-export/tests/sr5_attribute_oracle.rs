//! Checks the effects engine against Chummer5a itself: for each of its sample characters, compute
//! every attribute from the owned items and compare with the total Chummer saved.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use personafix_core::engine::two_forms;
use personafix_core::model::{build::BuildSettings, edition::Edition};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};

/// Characters saved under house rules that count five limbs (no skull) instead of six. The files
/// don't record this: it is inferred, because five is the count that explains both limb
/// attributes of each.
const FIVE_LIMBS: [&str; 2] = ["Bastion", "Blindfire"];

#[tokio::test]
#[ignore = "requires vendor/chummer5a; run with: cargo test -- --ignored"]
async fn attributes_match_chummer() {
    let mut checked = 0;
    let mut wrong = BTreeMap::new();
    for (file, saved, mut base) in common::sr5_saves().await {
        let build = base
            .build
            .get_or_insert_with(|| BuildSettings::standard(Edition::SR5));
        if FIVE_LIMBS.contains(&file.as_str()) {
            build.limb_count = 5;
        }
        let sheet = SR5Rules.apply_improvements(&base, &[]);
        let mut attributes = sheet.computed_attributes.clone();
        // The file of a shapeshifter that isn't in play has the animal's.
        if let Some(animal) = &sheet.animal {
            two_forms::set_eight(&mut attributes, animal.attributes);
        }
        for (code, ours) in common::physical_and_mental(&attributes) {
            let theirs = common::saved_attribute(&saved, code, "totalvalue");
            checked += 1;
            let label = format!("{file} {code}");
            if ours != theirs {
                wrong.insert(label, format!("ours {ours}, Chummer {theirs}"));
            }
        }
    }
    assert!(checked > 250, "only {checked} checked");
    assert!(
        wrong.is_empty(),
        "{} of {checked} differ: {wrong:#?}",
        wrong.len()
    );
}

#[test]
#[ignore = "requires vendor/chummer5a; run with: cargo test -- --ignored"]
fn metavariants_are_read_from_every_sample() {
    use personafix_import_export::sr5::{map, parse_file};
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/chummer5a/Chummer.Tests/TestFiles");
    let mut variants = 0;
    for entry in std::fs::read_dir(dir).expect("vendor test files") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("chum5") {
            continue;
        }
        let chum = parse_file(&path).unwrap();
        let metatype = map::parse_metatype(&chum.metatype).unwrap();
        let limits = map::map_racial_limits(&chum, &metatype)
            .unwrap()
            .expect("samples record their limits");
        variants += usize::from(limits.metavariant.is_some());
    }
    assert_eq!(variants, 10);
}
