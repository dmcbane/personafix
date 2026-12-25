//! What saved characters say about technomancers, against what we make of it. Seven of them are.
//! The files hold no total of a living persona, of fading or of the Matrix initiative.

mod common;

use std::collections::BTreeSet;

use common::{Save, saved_attribute, sr4_saves, sr5_saves};
use personafix_core::engine::{
    effects::EffectKind as K,
    magic::FETTER,
    pools,
    resonance::{self, ECHO, PARAGON, SPRITE, STREAM},
};
use personafix_core::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
    magic::MagicTradition,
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

fn compute(base: &CharacterBase) -> ComputedCharacter {
    let mut c = match base.edition {
        Edition::SR4 => SR4Rules.apply_improvements(base, &[]),
        _ => SR5Rules.apply_improvements(base, &[]),
    };
    c.pools = pools::of(&c, &[]);
    c.resonance = resonance::of(&c);
    c
}

async fn technomancers() -> Vec<Save> {
    let mut saves = sr4_saves("").await;
    saves.extend(sr5_saves().await);
    let technomancer = Some(MagicTradition::Technomancer);
    saves.retain(|s| s.2.magic_tradition == technomancer);
    assert_eq!(saves.len(), 7);
    saves
}

/// Bonuses to the living persona and in the Matrix, of every character.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn bonuses_match_the_saves() {
    let mut saves = sr4_saves("").await;
    saves.extend(sr5_saves().await);
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in &saves {
        let mut theirs = vec![];
        for i in list(raw, "improvements", "improvement") {
            let kind = text(i, "improvementttype");
            // Those of gear only count for who has no living persona.
            let gear = kind == "MatrixInitiative" && base.edition == Edition::SR4;
            let ours = ["LivingPersona", "MatrixInitiative", "Fading"];
            if ours.iter().any(|k| kind.starts_with(k)) && !gear {
                // One kind of file has the number in the name.
                let value = match text(i, "improvedname").strip_prefix('+') {
                    Some(value) => value,
                    None => text(i, "val"),
                };
                theirs.push(format!("{kind} {value}"));
            }
        }
        let mut ours = vec![];
        for e in &compute(base).effects {
            let kind = match e.kind {
                K::LivingPersona => {
                    let part = e.name.replace(" filter", "").replace(' ', "");
                    format!("LivingPersona{part}")
                }
                K::MatrixInitiative => "MatrixInitiative".to_string(),
                K::MatrixInitiativeDice | K::MatrixInitiativeDiceExtra
                    if base.edition == Edition::SR4 =>
                {
                    "MatrixInitiativePass".to_string()
                }
                K::MatrixInitiativeDice => "MatrixInitiativeDice".to_string(),
                K::FadingValue => "FadingValue".to_string(),
                _ => continue,
            };
            ours.push(format!("{kind} {}", e.value));
        }
        if name == "Serpent" {
            // The file's own copy of Resonant Stream: Machinist has an empty bonus. The game data
            // has one by now, for 13 complex forms.
            let before = ours.len();
            ours.retain(|b| b != "FadingValue -2");
            assert_eq!(before - ours.len(), 13);
        }
        theirs.sort();
        ours.sort();
        checked += theirs.len();
        if ours != theirs {
            wrong.push(format!("{name}:\n  ours {ours:?}\n  saved {theirs:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(checked, 30);
}

/// Forms, sprites, grades and echoes are all there, and nothing is reported as left out.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn everything_of_a_technomancer_is_read() {
    let mut counts = [0; 6];
    for (name, raw, base) in &technomancers().await {
        let c = compute(base);
        let sr4 = base.edition == Edition::SR4;
        let (many, one) = match sr4 {
            true => ("techprograms", "techprogram"),
            false => ("complexforms", "complexform"),
        };
        let saved: Vec<_> = list(raw, many, one)
            .into_iter()
            .map(|f| {
                let rating = text(f, "rating").parse().unwrap_or(0);
                (text(f, "name"), text(f, "extra"), text(f, "fv"), rating)
            })
            .collect();
        let ours = base.complex_forms.iter();
        let ours: Vec<_> = ours
            .map(|f| (&*f.name, &*f.choice, &*f.fading, f.rating))
            .collect();
        assert_eq!(ours, saved, "{name}");
        counts[0] += saved.len();

        let saved: Vec<_> = list(raw, "spirits", "spirit")
            .into_iter()
            .map(|s| {
                let number = |field: &str| text(s, field).parse::<i32>().unwrap();
                let bound = text(s, "bound") == "True";
                (text(s, "name"), number("force"), number("services"), bound)
            })
            .collect();
        let sprites = base.items.iter().filter(|i| i.kind == SPRITE);
        let sprites: Vec<_> = sprites
            .map(|i| (&*i.name, i.rating, i.quantity as i32, i.bonded))
            .collect();
        assert_eq!(sprites, saved, "{name}");
        counts[1] += saved.len();

        let echoes = list(raw, "metamagics", "metamagic");
        let echoes: Vec<_> = echoes.iter().map(|m| text(m, "name")).collect();
        let ours = base.items.iter().filter(|i| i.kind == ECHO);
        let ours: Vec<_> = ours.map(|i| &*i.name).collect();
        assert_eq!(ours, echoes, "{name}");
        counts[2] += echoes.len();

        // SR4 files have the number of grades; SR5 ones a line for each.
        let grades = match sr4 {
            true => text(raw, "submersiongrade").parse().unwrap(),
            false => list(raw, "initiationgrades", "initiationgrade").len(),
        };
        assert_eq!(c.submersion_grade as usize, grades, "{name}");
        counts[3] += grades;

        let ours = c.computed_attributes.resonance.map(i32::from);
        let saved = saved_attribute(raw, "RES", "totalvalue");
        assert_eq!(ours, Some(saved), "{name}");
        counts[4] += 1;

        // Old files say what resists fading beside the name of the stream.
        let fading = match text(raw, "streamdrain") {
            "" if text(&raw["tradition"], "traditiontype") == "RES" => {
                text(&raw["tradition"], "drain")
            }
            fading => fading,
        };
        if !fading.is_empty() {
            let saved: BTreeSet<_> = fading.split(" + ").map(str::to_string).collect();
            let ours = resonance::fading_attributes(base).into_iter().collect();
            assert_eq!(saved, ours, "{name}");
            counts[5] += 1;
        }

        for word in ["sprite", "submersion", "stream", "complex form"] {
            let notes = base.notes.to_lowercase();
            assert!(!notes.contains(word), "{name}: {notes}");
        }
        let old = base.purchases.other.iter().any(|o| o.kind == "Spirit");
        assert!(!old, "{name}: sprites count twice");
        let problems = resonance::problems(&c, false);
        assert!(problems.is_empty(), "{name}: {problems:?}");
    }
    // Forms, sprites, echoes, grades, Resonance totals and fading attributes.
    assert_eq!(counts, [39, 7, 3, 3, 7, 5]);
}

/// The karma Chummer noted down for a grade.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn a_grade_costs_what_the_save_says() {
    let saves = technomancers().await;
    let (_, raw, base) = saves.iter().find(|s| s.0 == "Serpent").unwrap();
    let paid: Vec<_> = list(raw, "expenses", "expense")
        .into_iter()
        .filter(|e| text(e, "reason").starts_with("Submersion"))
        .map(|e| text(e, "amount"))
        .collect();
    assert_eq!(paid, ["-13"]);
    assert_eq!(resonance::submersion_karma(base), 13);
}

/// All that is about technomancers survives an export and a new import.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn technomancers_survive_an_export() {
    use personafix_data::shop::describe;
    use personafix_import_export::{export::sr5::export_sr5, sr5};
    let pool = common::pool().await;
    let mut checked = 0;
    let saves = technomancers().await.into_iter();
    for (name, _, mut base) in saves.filter(|s| s.2.edition == Edition::SR5) {
        // What no save has: a grade with a discount, a free form and echo, a fettered sprite, a
        // paragon.
        if name == "Serpent" {
            let mut step = base.purchases.submersions[0];
            step.ordeal = true;
            base.purchases.submersions.push(step);
            base.complex_forms[0].free = true;
            let echo = base.items.iter().find(|i| i.kind == ECHO).unwrap();
            let echo = OwnedItem {
                id: "granted:q:1".to_string(),
                rating: 0,
                choice: "Edit".to_string(),
                ..echo.clone()
            };
            base.items.push(echo);
            let architect = "Architect (The Builder)";
            let found = describe(&pool, Edition::SR5, PARAGON, architect).await;
            base.items.push(OwnedItem {
                id: "paragon".to_string(),
                kind: PARAGON.to_string(),
                name: architect.to_string(),
                data: found.unwrap().data,
                ..Default::default()
            });
            let sprite = base.items.iter_mut().find(|i| i.kind == SPRITE).unwrap();
            sprite.children.push(OwnedItem {
                kind: FETTER.to_string(),
                ..Default::default()
            });
        }
        let xml = export_sr5(&base, &pool).await.unwrap();
        let chum = sr5::parse_str(&xml).unwrap();
        let again = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
        let of = |base: &CharacterBase| {
            let c = compute(base);
            let items = base.items.iter();
            let items = items.filter(|i| [ECHO, PARAGON, SPRITE, STREAM].contains(&&*i.kind));
            let mut items: Vec<_> = items
                .map(|i| {
                    let is = format!("{} {} {}", i.kind, i.name, i.choice);
                    (is, i.rating, i.quantity, i.bonded, i.children.len())
                })
                .collect();
            // Free echoes are written with the others.
            items.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
            let forms = base.complex_forms.iter();
            let forms: Vec<_> = forms.map(|f| (f.choice.clone(), f.free)).collect();
            // Belongings are exported without the attributes they raise, which the persona uses.
            let gifts = c
                .effects
                .iter()
                .filter(|e| e.source.starts_with("Architect"));
            let gifts: Vec<_> = gifts
                .map(|e| format!("{} {} {}", e.name, e.condition, e.value))
                .collect();
            assert_eq!(gifts.len(), if name == "Serpent" { 2 } else { 0 });
            let mut resonance = serde_json::to_value(&c.resonance).unwrap();
            let persona = resonance["persona"].take();
            let persona = persona["attributes"].as_array().unwrap().clone();
            let bonuses: Vec<_> = persona.into_iter().map(|a| a["bonus"].clone()).collect();
            (
                (resonance, bonuses),
                c.computed_attributes.resonance,
                base.purchases.submersions.clone(),
                items,
                forms,
                gifts,
            )
        };
        assert_eq!(of(&base), of(&again), "{name}");
        checked += 1;
    }
    assert_eq!(checked, 5);
}

/// No file stores the persona. These numbers are worked out by hand from the rules in SR4A for a
/// saved character with Willpower 5, Intuition 4, Logic 7, Charisma 4 and Resonance 8, whose echoes
/// add one to Firewall, to Response and to its passes.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn the_persona_of_a_saved_character_follows_the_rules() {
    let saves = technomancers().await;
    let of = |s: &&Save| s.0.ends_with("Nahimana Three-Fires.chum");
    let c = compute(&saves.iter().find(of).unwrap().2);
    let persona = c.resonance.persona.unwrap();
    let parts = persona.attributes.iter();
    let parts: Vec<_> = parts.map(|a| (a.name.as_str(), a.value)).collect();
    let expected = [
        ("Firewall", 6),
        ("Response", 5),
        ("Signal", 4),
        ("System", 7),
        ("Biofeedback filter", 4),
    ];
    assert_eq!(parts, expected);
    let hot = &persona.initiatives[0];
    assert_eq!((hot.score, hot.dice), (10, 4));
}

/// SR4 files have a paragon as the text of a quality. No saved character has one.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn a_paragon_is_read_from_its_quality() {
    let saves = technomancers().await;
    let of = |s: &&Save| s.0.ends_with("examples/Technomancer.chum");
    let mut raw = saves.iter().find(of).unwrap().1.clone();
    let qualities = raw["qualities"]["quality"].as_array_mut().unwrap();
    let mut paragon = qualities[0].clone();
    paragon["name"] = "Paragon".into();
    paragon["extra"] = "Alias".into();
    qualities.push(paragon);
    let pool = common::pool().await;
    let base = personafix_import_export::sr4::import_sr4(&raw, &pool, "c", "id").await;
    let base = base.unwrap();
    let found = base.items.iter().find(|i| i.kind == PARAGON).unwrap();
    assert_eq!(found.name, "Alias");
    // The file doesn't say which of its two bonuses was picked.
    assert!(base.notes.contains("paragon Alias"), "{}", base.notes);
}
