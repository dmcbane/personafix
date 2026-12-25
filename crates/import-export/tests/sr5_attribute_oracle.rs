//! Checks the effects engine against Chummer5a itself: for each of its sample characters, compute
//! every attribute from the owned items and compare with the total Chummer saved.

use std::collections::BTreeMap;
use std::path::PathBuf;

use personafix_core::engine::effects::{
    Context, Effect, Limits, attribute_total, compile, effective_limits,
};
use personafix_core::engine::limbs::{self, LimbAttribute};
use personafix_core::model::edition::Edition;
use personafix_data::catalog::xml_to_json;
use serde_json::Value;

/// Values the owned items can't explain, with the reason. Anything else that differs is a bug.
const EXPLAINED: [(&str, &str); 1] = [(
    "Munin_Career INT",
    "the player added a custom -1 improvement by hand",
)];

/// Characters saved under house rules that count five limbs (no skull) instead of six. The files
/// don't record this: it is inferred, because five is the count that explains both limb
/// attributes of each.
const FIVE_LIMBS: [&str; 2] = ["Bastion", "Blindfire"];

fn list<'a>(v: &'a Value, container: &str, item: &str) -> Vec<&'a Value> {
    match v.get(container).and_then(|c| c.get(item)) {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(one) => vec![one],
        None => vec![],
    }
}

fn s<'a>(v: &'a Value, field: &str) -> &'a str {
    v.get(field).and_then(Value::as_str).unwrap_or("")
}

fn n(v: &Value, field: &str) -> f64 {
    s(v, field).parse().unwrap_or(0.0)
}

fn collect(item: &Value, attributes: &[(&str, f64)], out: &mut Vec<Effect>) {
    if s(item, "equipped") == "False" {
        return;
    }
    let unbonded_focus = s(item, "category").contains("Foci") && s(item, "bonded") != "True";
    if !unbonded_focus {
        let mut vars = attributes.to_vec();
        vars.insert(0, ("Rating", n(item, "rating").max(1.0)));
        let ctx = Context {
            edition: Edition::SR5,
            vars: vars.as_slice(),
            choice: Some(s(item, "extra")),
        };
        let wireless = s(item, "wirelesson") == "True";
        for (field, on) in [("bonus", true), ("wirelessbonus", wireless)] {
            if let (true, Some(b)) = (on, item.get(field)) {
                out.extend(compile(b, &ctx).effects);
            }
        }
    }
    for (container, child) in [
        ("children", "cyberware"),
        ("children", "gear"),
        ("gears", "gear"),
        ("armormods", "armormod"),
        ("martialarttechniques", "martialarttechnique"),
    ] {
        for c in list(item, container, child) {
            collect(c, attributes, out);
        }
    }
}

/// Full limbs, looking inside connectors for the limb attached to them.
fn limbs_of(ware: &Value, attribute: &str, out: &mut Vec<LimbAttribute>) {
    let children = list(ware, "children", "cyberware");
    if s(ware, "limbslot").is_empty() {
        return;
    }
    let slots = n(ware, "limbslotcount").max(1.0) as u32;
    let limb = if s(ware, "inheritattributes") == "True" {
        children
            .into_iter()
            .find(|c| s(c, "category") == "Cyberlimb")
            .unwrap_or(ware)
    } else {
        ware
    };
    let parts = list(limb, "children", "cyberware");
    let parts = parts.iter().map(|p| (s(p, "name"), n(p, "rating") as i32));
    out.push(limbs::from_parts(attribute, slots, parts));
}

#[test]
#[ignore = "requires vendor/chummer5a; run with: cargo test -- --ignored"]
fn attributes_match_chummer() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/chummer5a/Chummer.Tests/TestFiles");
    let mut checked = 0;
    let mut wrong = BTreeMap::new();
    for entry in std::fs::read_dir(dir).expect("vendor test files") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("chum5") {
            continue;
        }
        let file = path.file_stem().unwrap().to_string_lossy().to_string();
        let c = xml_to_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let attributes = list(&c, "attributes", "attribute");
        let totals: Vec<(&str, f64)> = attributes
            .iter()
            .map(|a| (s(a, "name"), n(a, "totalvalue")))
            .collect();
        let mut effects = Vec::new();
        for (container, item) in [
            ("qualities", "quality"),
            ("cyberwares", "cyberware"),
            ("powers", "power"),
            ("armors", "armor"),
            ("gears", "gear"),
            ("martialarts", "martialart"),
            ("metamagics", "metamagic"),
            ("critterpowers", "critterpower"),
            ("mentorspirits", "mentorspirit"),
        ] {
            for i in list(&c, container, item) {
                collect(i, &totals, &mut effects);
            }
        }
        let limb_count = if FIVE_LIMBS.contains(&file.as_str()) {
            5
        } else {
            6
        };
        let wares = list(&c, "cyberwares", "cyberware");
        let mut full_limbs = Vec::new();
        wares
            .iter()
            .for_each(|w| limbs_of(w, "Agility", &mut full_limbs));
        effects.extend(limbs::seeker_effects(&effects, full_limbs.len() as u32));

        for a in attributes {
            let code = s(a, "name");
            // Essence, and the Magic/Resonance it burns, are computed elsewhere.
            if matches!(code, "ESS" | "MAG" | "RES" | "MAGAdept" | "DEP") {
                continue;
            }
            let limits = Limits {
                min: n(a, "metatypemin"),
                max: n(a, "metatypemax"),
                aug: n(a, "metatypeaugmax"),
            };
            let mut points = n(a, "base") + n(a, "karma");
            if a.get("value").is_some() {
                points -= limits.min; // older files include the minimum in <base>
            }
            let mut ours = attribute_total(&effects, code, points, limits, Edition::SR5);
            let limb_attribute = match code {
                "AGI" => Some("Agility"),
                "STR" => Some("Strength"),
                _ => None,
            };
            if let Some(name) = limb_attribute {
                let mut installed = Vec::new();
                wares.iter().for_each(|w| limbs_of(w, name, &mut installed));
                let l = effective_limits(&effects, code, limits);
                let (max, aug) = (l.max as i32, l.aug as i32);
                ours = limbs::average(ours, &installed, limb_count, max, aug, Edition::SR5);
            }
            checked += 1;
            let label = format!("{file} {code}");
            let explained = EXPLAINED.iter().any(|(l, _)| *l == label);
            if f64::from(ours) != n(a, "totalvalue") && !explained {
                wrong.insert(
                    label,
                    format!(
                        "points {points}, ours {ours}, Chummer {}",
                        s(a, "totalvalue")
                    ),
                );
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
