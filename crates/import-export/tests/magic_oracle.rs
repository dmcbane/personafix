//! What saved characters say about magic, against what we make of it. The files hold every bonus
//! Chummer applied, but not the pools for spells and drain, nor how many power points there are.

mod common;

use std::collections::BTreeSet;

use common::{Save, sr4_saves, sr5_saves};
use personafix_core::engine::{effects::EffectKind as K, magic};
use personafix_core::model::{
    character::ComputedCharacter, edition::Edition, items::OwnedItem, magic::power_key,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::Value;

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node[field].as_str().unwrap_or("")
}

fn list<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match &root[list][item] {
        Value::Array(all) => all.iter().collect(),
        Value::Null => vec![],
        one => vec![one],
    }
}

fn compute(save: &Save) -> ComputedCharacter {
    match save.2.edition {
        Edition::SR4 => SR4Rules.apply_improvements(&save.2, &[]),
        _ => SR5Rules.apply_improvements(&save.2, &[]),
    }
}

/// Bonuses as "source kind name value". Those of mentors and traditions are compared whatever they
/// do; of the rest, only what is about magic.
fn saved_bonuses(root: &Value) -> Vec<String> {
    let magical = [
        "SpellCategory",
        "DrainValue",
        "DrainResistance",
        "AdeptPowerPoints",
        "AdeptPowerFreeLevels",
        "AdeptPowerFreePoints",
    ];
    // SR4 files have a mentor's bonuses under the quality that gives the mentor.
    let sr4_mentor = list(root, "qualities", "quality");
    let sr4_mentor = sr4_mentor
        .iter()
        .find(|q| text(q, "name") == "Mentor Spirit");
    let sr4_mentor = sr4_mentor.map_or("", |q| text(q, "guid"));
    let mut out = vec![];
    for i in list(root, "improvements", "improvement") {
        let kind = text(i, "improvementttype");
        let source = text(i, "improvementsource");
        let mentor = source == "MentorSpirit"
            || (!sr4_mentor.is_empty() && text(i, "sourcename") == sr4_mentor);
        // The marks that there is a mentor or a tradition, and the qualities they bring, give
        // nothing themselves.
        let mark = ["SpecificQuality", "MentorSpirit", "Tradition"].contains(&kind);
        if mark || !(magical.contains(&kind) || mentor || source == "Tradition") {
            continue;
        }
        let name = power_key(text(i, "improvedname"), text(i, "unique"));
        let value = match kind {
            "AdeptPowerFreeLevels" | "AdeptPowerFreePoints" => text(i, "rating"),
            _ => text(i, "val"),
        };
        out.push(format!("{kind} {name} {value}"));
    }
    out.sort();
    out
}

fn our_bonuses(c: &ComputedCharacter) -> Vec<String> {
    let mut mentors: BTreeSet<&str> = BTreeSet::new();
    fn names<'a>(item: &'a OwnedItem, out: &mut BTreeSet<&'a str>) {
        out.insert(&item.name);
        for child in &item.children {
            names(child, out);
        }
    }
    for item in &c.base.items {
        if [magic::MENTOR, magic::TRADITION].contains(&item.kind.as_str()) {
            names(item, &mut mentors);
        }
    }
    let mut out = vec![];
    for e in &c.effects {
        let kind = match e.kind {
            K::SpellCategory => "SpellCategory",
            K::DrainValue => "DrainValue",
            K::DrainResistance => "DrainResistance",
            K::PowerPoints => "AdeptPowerPoints",
            K::PowerFreeLevels => "AdeptPowerFreeLevels",
            K::PowerFreePoints => "AdeptPowerFreePoints",
            _ if !mentors.contains(e.source.as_str()) => continue,
            K::Skill => "Skill",
            K::SkillGroup => "SkillGroup",
            K::SkillCategory => "SkillCategory",
            K::Composure => "Composure",
            // From the user's own books (see `crates/migrate/src/corrections.rs`); SR4's Chummer
            // only has these in words.
            K::Test | K::DamageResistance if c.base.edition == Edition::SR4 => continue,
            other => panic!("{other:?} from {}", e.source),
        };
        // The player picks what a power that came free is for.
        let mut powers = c.base.adept_powers.iter();
        let known = powers.find(|p| p.key() == e.name || (p.granted && p.name == e.name));
        let name = known.map_or(e.name.clone(), |p| p.key());
        let value = match e.kind {
            // Chummer counts quarter points, and one level for a power without levels.
            K::PowerFreePoints => e.value * 4.0,
            K::PowerFreeLevels if known.is_some_and(|p| !p.levels) => 1.0,
            _ => e.value,
        };
        out.push(format!("{kind} {name} {value}"));
    }
    out.sort();
    out
}

#[tokio::test]
#[ignore = "needs vendor/"]
async fn bonuses_match_the_saves() {
    let mut saves = sr4_saves("").await;
    saves.extend(sr5_saves().await);
    // Bonuses the file ought to have. Chummer's code gives a mentor's own bonus besides the picked
    // one, and Naga's file has both; these were made before that, or before the game data had it.
    // Harmony's version only noted the name of the tradition.
    let missing = [
        (
            "Thomas McAllister.chum",
            vec!["SpellCategory Combat -1", "SpellCategory Health 2"],
        ),
        ("Radical Eco-Shaman.chum", vec!["SpellCategory Combat 2"]),
        (
            "Harmony",
            vec!["SpellCategory Combat -2", "SpellCategory Health 2"],
        ),
    ];
    let (mut checked, mut wrong) = (0, vec![]);
    for save in &saves {
        let mut theirs = saved_bonuses(&save.1);
        let ours = our_bonuses(&compute(save));
        checked += theirs.len();
        let known = missing.iter().filter(|(name, _)| save.0.ends_with(name));
        theirs.extend(known.flat_map(|(_, all)| all.iter().map(|b| b.to_string())));
        theirs.sort();
        if ours != theirs {
            wrong.push(format!("{}:\n  ours {ours:?}\n  saved {theirs:?}", save.0));
        }
    }
    assert_eq!(checked, 63);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a mentor or tradition brings is in the file already, and mustn't come twice.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn nothing_comes_twice_after_an_import() {
    let pool = common::pool().await;
    let mut wrong = vec![];
    // Not about magic: qualities of Mittens' metavariant have a note in the file, and Glamour, of
    // both Munins, didn't bring Distinctive Style yet. Pañcama lists powers without any level,
    // which do nothing.
    let known = ["Mittens Chargen", "Munin", "Munin_Career", "Pañcama"];
    let saves = sr5_saves().await.into_iter();
    for save in saves.filter(|s| !known.contains(&s.0.as_str())) {
        let c = compute(&save);
        let mut draft = c.base.as_draft();
        let names = |d: &personafix_core::model::character::CharacterDraft| {
            let mut all: Vec<String> = d.qualities.iter().map(|q| q.name.clone()).collect();
            all.extend(d.adept_powers.iter().map(|p| p.key()));
            all.extend(d.spells.iter().map(|s| s.name.clone()));
            all.extend(d.items.iter().map(|i| i.name.clone()));
            all.sort();
            all
        };
        let before = names(&draft);
        let essence = f64::from(c.computed_attributes.essence) / 100.0;
        personafix_data::grants::settle(&pool, &mut draft, essence)
            .await
            .unwrap();
        let after = names(&draft);
        if before != after {
            let count = |all: &[String], name: &String| all.iter().filter(|n| *n == name).count();
            let more = |a: &[String], b: &[String]| -> BTreeSet<String> {
                let more = a.iter().filter(|n| count(a, n) > count(b, n));
                more.cloned().collect()
            };
            let (more, less) = (more(&after, &before), more(&before, &after));
            wrong.push(format!(
                "{} {}: more {more:?}, less {less:?}, {} -> {}",
                save.0,
                c.base.metatype,
                before.len(),
                after.len()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// All that is magic survives an export and a new import.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn magic_survives_an_export() {
    let pool = common::pool().await;
    let mut wrong = vec![];
    for save in sr5_saves().await {
        let xml = personafix_import_export::export::sr5::export_sr5(&save.2, &pool)
            .await
            .unwrap();
        let chum = personafix_import_export::sr5::parse_str(&xml).unwrap();
        let again = personafix_import_export::sr5::map::import_sr5(&chum, &pool, "c", "id")
            .await
            .unwrap();
        let of = |base: personafix_core::model::character::CharacterBase| {
            let c = SR5Rules.apply_improvements(&base, &[]);
            let mut m = magic::of(&c);
            // Gear gets new ids.
            for focus in &mut m.foci {
                focus.item_id.clear();
            }
            let grades = (c.initiation_grade, c.base.purchases.initiations.clone());
            (our_bonuses(&c), m, grades)
        };
        let (before, after) = (of(save.2), of(again));
        // Gear is exported without its bonuses, so a Qi focus gives nothing.
        if before != after && !["Gangerbean", "prime"].contains(&save.0.as_str()) {
            wrong.push(format!("{}:\n{before:?}\n{after:?}", save.0));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Older files name a tradition, and what resists drain beside it; ours is from the game data.
/// The finished characters also have to keep the rules on powers, foci, spirits and mentors.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn drain_matches_and_the_rules_are_kept() {
    let mut saves = sr4_saves("").await;
    saves.extend(sr5_saves().await);
    let (mut checked, mut wrong) = (0, vec![]);
    for save in &saves {
        let c = compute(save);
        let saved = text(&save.1, "traditiondrain");
        if !saved.is_empty() {
            checked += 1;
            let ours = magic::drain_attributes(&c.base).join(" + ");
            if ours != saved {
                wrong.push(format!("{}: drain {ours}, saved {saved}", save.0));
            }
        }
        let problems = magic::problems(&c).into_iter();
        wrong.extend(problems.map(|(_, p)| format!("{}: {p}", save.0)));
    }
    // Three files list more powers than their Magic pays for; Rifleman's come to 11.75, and one
    // that takes Agility above 6 costs double. Vampire Adepts has a Magic of 10 by a bonus the
    // player added, and bonuses to Magic aren't applied.
    let known = [
        "Rifleman.chum: Powers cost 12.50 power points; there are 12",
        "Colonel Zhang Mao.chum: Powers cost 7.00 power points; there are 6",
        "General Zhang Chin.chum: Powers cost 5.75 power points; there are 5",
        "Vampire Adepts.chum: Powers cost 10.00 power points; there are 9",
    ];
    for line in known {
        let found = wrong.iter().position(|w| w.ends_with(line));
        wrong.remove(found.unwrap_or_else(|| panic!("no longer so: {line}")));
    }
    assert_eq!(checked, 10);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Chummer lets a player discount any power; the books' lists and limit are ours. So the characters
/// that break them are named here.
#[tokio::test]
#[ignore = "requires vendor data and game_data.db"]
async fn discounted_powers_are_ones_the_way_favors() {
    let mut odd = vec![];
    for save in sr4_saves("").await {
        let c = compute(&save);
        for (_, problem) in magic::problems(&c) {
            if problem.to_string().contains("cheaper") {
                odd.push(format!("{}: {problem}", save.0));
            }
        }
    }
    assert_eq!(odd, [""; 0]);
}
