//! Chummer doesn't save a weapon's final numbers. It does save the bonuses that go into them, and
//! what armor costs its wearer, so those are compared.

mod common;

use std::collections::BTreeMap;

use common::{sr4_saves, sr5_saves};
use personafix_core::engine::{
    armor,
    effects::EffectKind::{self, *},
    sheet,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::Value;

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node[field].as_str().unwrap_or("").trim()
}

fn improvements(raw: &Value) -> Vec<&Value> {
    let on = |i: &&Value| text(i, "enabled") != "False" && text(i, "custom") != "True";
    match &raw["improvements"]["improvement"] {
        Value::Array(all) => all.iter().filter(on).collect(),
        Value::Null => vec![],
        one => Some(one).into_iter().filter(on).collect(),
    }
}

/// How Chummer names them, and whether only having one matters.
const KINDS: [(&str, EffectKind, bool); 16] = [
    ("Reach", Reach, false),
    ("UnarmedDV", UnarmedDamage, false),
    ("UnarmedDVPhysical", UnarmedPhysical, true),
    ("UnarmedAP", UnarmedPenetration, false),
    ("UnarmedReach", UnarmedReach, false),
    ("WeaponCategoryDV", WeaponDamage, false),
    ("WeaponCategoryDice", WeaponDice, false),
    ("WeaponSkillAccuracy", SkillAccuracy, false),
    ("WeaponAccuracy", WeaponAccuracy, false),
    ("Smartlink", Smartlink, true),
    ("ThrowSTR", ThrowStrength, false),
    ("ThrowRange", ThrowRange, false),
    ("Concealability", Concealability, false),
    ("FireArmor", SpecialArmor, false),
    ("ColdArmor", SpecialArmor, false),
    ("ElectricityArmor", SpecialArmor, false),
];

/// Where the file and the rules disagree, and why.
const DIFFERENT: [(&str, &str); 6] = [
    // Saved before Chummer knew what these coats and suits do for concealment, which the items in
    // the same files do list.
    ("Another Rainy Night/", "Concealability"),
    ("The Way of the Samurai/", "Concealability"),
    // Saved with an empty bonus for Critical Strike and Killing Hands; ours is the catalogue's.
    ("SR4 NPCs/Triad Posse Lieutenant", "UnarmedDamage"),
    ("SR4 NPCs/Triad Posse Lieutenant", "UnarmedPhysical"),
    // Two sets of claws, feet and hands, work as a pair. Bonuses for pairs aren't read yet.
    ("Ocelot2.0", "Reach"),
    // The liner is in armor that isn't worn, but its bonus was saved as active.
    ("Mittens Chargen", "SpecialArmor"),
];

type Sums = BTreeMap<(String, String), f64>;

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn bonuses_match_the_saves() {
    let (sr4, sr5) = (sr4_saves("").await, sr5_saves().await);
    let (mut compared, mut wrong) = (0, vec![]);
    for (file, raw, base) in sr4.into_iter().chain(sr5) {
        let mut saved = Sums::new();
        for i in improvements(&raw) {
            let ttype = text(i, "improvementttype");
            let Some((_, kind, flag)) = KINDS.iter().find(|k| k.0 == ttype) else {
                continue;
            };
            let value = match *kind {
                _ if *flag => 1.0,
                _ => text(i, "val").parse().unwrap(),
            };
            let about = match ttype.strip_suffix("Armor") {
                Some(against) => against,
                None => text(i, "improvedname"),
            };
            let sum = saved.entry((format!("{kind:?}"), about.to_string()));
            let sum = sum.or_default();
            *sum = if *flag { 1.0 } else { *sum + value };
            compared += 1;
        }
        let limits = base.racial_limits.clone();
        let limits = limits.or_else(|| match base.edition {
            personafix_core::model::edition::Edition::SR4 => SR4Rules.racial_limits(&base.metatype),
            _ => SR5Rules.racial_limits(&base.metatype),
        });
        let sheet = sheet::compute(&base, limits.as_ref());
        let mut ours = Sums::new();
        let mut add = |kind: EffectKind, name: &str, value: f64| {
            if let Some((_, _, flag)) = KINDS.iter().find(|k| k.1 == kind) {
                let sum = ours.entry((format!("{kind:?}"), name.to_string()));
                let sum = sum.or_default();
                *sum = if *flag { 1.0 } else { *sum + value };
            }
        };
        for e in &sheet.effects {
            add(e.kind, &e.name, e.value);
        }
        for (_, against, value) in armor::linings(&base) {
            add(SpecialArmor, &against, value.into());
        }
        saved.retain(|_, v| *v != 0.0);
        ours.retain(|_, v| *v != 0.0);
        for (key, value) in &saved {
            if ours.get(key) != Some(value) {
                wrong.push(format!(
                    "{file}: {key:?} saved {value}, ours {:?}",
                    ours.get(key)
                ));
            }
        }
        for (key, value) in &ours {
            if !saved.contains_key(key) {
                wrong.push(format!("{file}: {key:?} only ours, {value}"));
            }
        }
    }
    println!("{compared} bonuses");
    let all = wrong.len();
    wrong.retain(|w| {
        let known = |(file, kind): &(&str, &str)| w.starts_with(file) && w.contains(kind);
        !DIFFERENT.iter().any(known)
    });
    assert_eq!((compared, all - wrong.len()), (249, 18));
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn sr4_encumbrance_matches_the_saves() {
    let (mut compared, mut wrong) = (0, vec![]);
    for (file, raw, base) in sr4_saves("").await {
        let all = improvements(&raw).into_iter();
        let mine = all.filter(|i| text(i, "improvementsource") == "ArmorEncumbrance");
        let agility = mine.filter(|i| text(i, "improvedname") == "AGI");
        let saved: i32 = agility
            .map(|i| text(i, "aug").parse::<i32>().unwrap())
            .sum();
        let limits = base.racial_limits.clone();
        let limits = limits.or_else(|| SR4Rules.racial_limits(&base.metatype));
        let ours = sheet::compute(&base, limits.as_ref()).worn.penalty;
        if saved != 0 {
            compared += 1;
        }
        if saved != ours {
            wrong.push(format!("{file}: saved {saved}, ours {ours}"));
        }
    }
    println!("{compared} encumbered characters");
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}
