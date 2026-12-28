//! Counts what the app only refers to the book for, over the user's own data. The numbers may only
//! go down.

use std::collections::BTreeMap;

use personafix_core::{
    engine::{
        pools::SkillFacts, sr6, sr6_gear::fit::goes_in, sr6_matrix, sr6_traits::weapon_notes,
    },
    model::{
        character::CharacterDraft,
        items::OwnedItem,
        magic::{AdeptPower, Spell},
        qualities::Quality,
    },
    rules::{sr6::SR6Rules, traits::CharacterRules},
};
use personafix_data::sr6::{qualities, skills};
use serde_json::{Value, json};
use sqlx::SqlitePool;

/// Kinds of things, and how many of each still aren't applied, or only partly.
const LEFT: [(&str, usize); 20] = [
    ("armor/armors", 0),
    ("armor/mods", 0),
    ("bioware/biowares", 0),
    ("cyberware/cyberwares", 0),
    ("drugs/drugs", 0),
    ("gear/gears", 0),
    ("mentors/mentors", 0),
    ("metamagic/metamagics", 0),
    ("powers/powers", 0),
    ("qualities/qualities", 0),
    ("echoes/echoes", 0),
    ("metatypes/changelings", 0),
    ("metatypes/infectedpowers", 0),
    ("vehicles/vehicles", 0),
    ("vehicles/mods", 0),
    ("weapons", 0),
    ("spells/spells", 0),
    ("critterpowers/powers", 0),
    ("lifestyles/qualities", 0),
    ("lifestyles/components", 0),
];

async fn entries(pool: &SqlitePool, kind: &str) -> Vec<Value> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ? ORDER BY rowid",
    )
    .bind(kind)
    .fetch_all(pool)
    .await
    .unwrap();
    let all = rows
        .iter()
        .map(|(json,)| serde_json::from_str(json).unwrap());
    let all = all.filter(|e: &Value| e["notInBook"] != true && e["isGroup"] != true);
    all.collect()
}

/// The first thing that can be picked for an entry.
fn choice(data: &Value, skills: &[SkillFacts]) -> String {
    let pick = &data["rules"]["pick"];
    let name = data["name"].as_str().unwrap_or_default();
    match pick["options"][0].as_str() {
        Some(first) => first.to_string(),
        None if pick["what"] == "skill" || name.contains("(Skill)") => skills[0].name.clone(),
        None if pick["what"] == "attribute" || name.contains("(Attribute)") => "Body".to_string(),
        None => "Anything".to_string(),
    }
}

/// What the sheet says that it doesn't do for someone who has one thing.
fn notes(draft: &CharacterDraft, skills: &[SkillFacts]) -> Vec<String> {
    let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
    c.pools = sr6::pools(&c, skills);
    sr6::arm(&mut c);
    sr6_matrix::connect(&mut c, skills, &Default::default());
    // Lines that say nothing about where in play they matter.
    let arts = c.sr6.map(|s| s.arts.notes).unwrap_or_default();
    let own = c.unapplied.into_iter().map(String::from);
    own.chain(arts.into_iter().flat_map(|n| n.lines)).collect()
}

fn blank() -> CharacterDraft {
    serde_json::from_value(json!({
        "name": "", "edition": "SR6", "metatype": "Human", "magic_tradition": "Adept",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": 6, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

fn number(value: &Value) -> i32 {
    let text = value.as_str().and_then(|t| t.parse().ok());
    value.as_i64().map(|n| n as i32).or(text).unwrap_or(1)
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn what_is_not_applied_only_gets_less() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap();
    let skills = skills(&pool).await.unwrap();
    let usual = notes(&blank(), &skills);
    let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let sprites = entries(&pool, "streams/spirits").await;
    let mut seen = 0;
    for (kind, _) in LEFT {
        let kinds = match kind {
            "weapons" => vec![
                "weapons/weapons",
                "weapons/accessories",
                "weapons/ammunition",
            ],
            kind => vec![kind],
        };
        for part in kinds {
            for data in entries(&pool, part).await {
                seen += 1;
                let of = |field: &str| data[field].as_str().unwrap_or_default().to_string();
                let picked = choice(&data, &skills);
                let mut draft = blank();
                let item = OwnedItem {
                    id: of("id"),
                    kind: part.to_string(),
                    catalog_id: of("id"),
                    name: of("name"),
                    rating: number(&data["minrating"]),
                    choice: picked.clone(),
                    wireless: true,
                    active: true,
                    bonded: true,
                    data: data.clone(),
                    ..Default::default()
                };
                let own = match part {
                    "weapons/accessories" | "weapons/ammunition" => {
                        // The other lines are about using it.
                        let mut lines = weapon_notes(&item).unwrap();
                        lines.retain(|l| l.contains("applied, see"));
                        lines.into_iter().map(String::from).collect()
                    }
                    "powers/powers" => {
                        draft.adept_powers = vec![AdeptPower {
                            id: of("id"),
                            name: of("name"),
                            rating: 1,
                            choice: picked,
                            data: Some(data.clone()),
                            ..Default::default()
                        }];
                        notes(&draft, &skills)
                    }
                    "spells/spells" => {
                        draft.spells = vec![Spell::new(of("name"), data.clone()).unwrap()];
                        notes(&draft, &skills)
                    }
                    "lifestyles/qualities" | "lifestyles/components" => {
                        let mut kinds = vec![item.clone()];
                        // As `homes.rs` saves them.
                        kinds.extend((1..=3).map(|rating| OwnedItem {
                            rating,
                            ..item.clone()
                        }));
                        for option in data["lpByOption"].as_object().into_iter().flatten() {
                            kinds.push(OwnedItem {
                                choice: option.0.clone(),
                                ..item.clone()
                            });
                        }
                        draft.items = vec![OwnedItem {
                            kind: "lifestyles/lifestyles".to_string(),
                            name: "Home".to_string(),
                            quantity: 1.0,
                            equipped: true,
                            children: kinds,
                            ..Default::default()
                        }];
                        notes(&draft, &skills)
                    }
                    // The sprites that have them say what they do.
                    "critterpowers/powers" if data["category"] == "Sprite Power" => {
                        let told = sprites.iter().flat_map(|s| s["powers"].as_array().unwrap());
                        let mut told = told.filter(|p| p["name"] == data["name"]);
                        match told.any(|p| p["summary"].as_str().is_some_and(|s| !s.is_empty())) {
                            true => vec![],
                            false => vec![format!("{}: no sprite says what it does", of("name"))],
                        }
                    }
                    "critterpowers/powers"
                    | "qualities/qualities"
                    | "metatypes/changelings"
                    | "metatypes/infectedpowers" => {
                        // Each level and kind of it can say something else.
                        let mut kinds: Vec<(u8, String)> = match data["perLevel"] == true {
                            true => (1..=6).map(|level| (level, String::new())).collect(),
                            false => vec![(0, String::new())],
                        };
                        let severities = data["severityKarmaModifier"].as_object();
                        kinds.extend(severities.into_iter().flatten().map(|s| (0, s.0.clone())));
                        let prices = data["prices"].as_array().into_iter().flatten();
                        kinds.extend(prices.map(|p| (0, p["label"].as_str().unwrap().into())));
                        // One of several kinds: the player had to choose.
                        if kinds.len() > 1 {
                            kinds.retain(|(level, kind)| *level > 0 || !kind.is_empty());
                        }
                        let mut all = vec![];
                        for (level, option) in kinds {
                            draft.qualities = vec![Quality {
                                id: of("id"),
                                name: of("name"),
                                level,
                                option,
                                choice: picked.clone(),
                                source: of("source"),
                                page: of("page"),
                                data: Some(data.clone()),
                                ..Default::default()
                            }];
                            all.extend(notes(&draft, &skills));
                        }
                        all.sort();
                        all.dedup();
                        all
                    }
                    _ => {
                        draft.items = vec![item];
                        notes(&draft, &skills)
                    }
                };
                let own = own.into_iter().filter(|n| !usual.contains(n));
                found.entry(kind).or_default().extend(own);
            }
        }
    }
    assert!(seen > 500, "{seen}");
    let mut wrong = vec![];
    for (kind, most) in LEFT {
        let left = found.remove(kind).unwrap_or_default();
        println!("{kind}: {}", left.len());
        if left.len() > most {
            wrong.push(format!("{kind}: {}\n{}", left.len(), left.join("\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Examples that the books work out, in `expected/qualities.json`.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_worked_examples_come_out() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let url = format!("sqlite:{root}/game_data.db?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let file = format!("{root}/vendor/sr6-book/expected/qualities.json");
    let expected: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let offers = qualities(&pool).await.unwrap().offers;
    let all = entries(&pool, "qualities/qualities").await;
    let entry = |id: &Value| all.iter().find(|e| e["id"] == *id).unwrap();
    let examples = expected["prices"].as_array().unwrap();
    assert!(!examples.is_empty());
    for e in examples {
        let label = e["label"].as_str().unwrap();
        let offer = offers.iter().find(|o| e["id"] == o.quality.id.as_str());
        let karma = match offer {
            Some(offer) => {
                offer
                    .prices
                    .iter()
                    .find(|p| p.label == label)
                    .unwrap()
                    .karma
            }
            // Not everybody can have it.
            None => {
                let mut prices = entry(&e["id"])["prices"].as_array().unwrap().iter();
                number(&prices.find(|p| p["label"] == label).unwrap()["karma"])
            }
        };
        assert_eq!(karma, number(&e["karma"]), "{label}");
    }
    let skills = skills(&pool).await.unwrap();
    for e in expected["debts"].as_array().unwrap() {
        let mut draft = blank();
        draft.purchases.nuyen_points = Some(number(&e["karma"]));
        draft.qualities = vec![Quality {
            data: Some(entry(&e["id"]).clone()),
            ..Default::default()
        }];
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        c.pools = sr6::pools(&c, &skills);
        sr6::arm(&mut c);
        let said = &c.sr6.unwrap().play.reminders[0].text;
        for number in e["says"].as_array().unwrap() {
            let words: Vec<&str> = said.split([' ', ';']).collect();
            assert!(words.contains(&number.as_str().unwrap()), "{said}");
        }
    }
}

/// Numbers of single items that the books give in their text, in `expected/gear.json`.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn items_have_the_numbers_of_their_text() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let url = format!("sqlite:{root}/game_data.db?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let file = format!("{root}/vendor/sr6-book/expected/gear.json");
    let expected: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let mut all = vec![];
    for kind in ["bioware/biowares", "weapons/weapons", "weapons/accessories"] {
        for data in entries(&pool, kind).await {
            all.push(OwnedItem {
                id: "item".to_string(),
                kind: kind.to_string(),
                name: data["name"].as_str().unwrap().to_string(),
                quantity: 1.0,
                equipped: true,
                data,
                ..Default::default()
            });
        }
    }
    let find = |id: &Value| all.iter().find(|i| i.data["id"] == *id).unwrap().clone();
    let examples = |of: &str| expected[of].as_array().unwrap().clone();
    for e in examples("percent") {
        let mut draft = blank();
        draft.items = vec![find(&e["id"])];
        let percent = draft.price_modifiers().buyer.lifestyle;
        assert_eq!(percent, number(&e["lifestyle"]), "{e}");
    }
    // In the hands of someone with this Strength.
    let held = |item: OwnedItem, strength: i32| {
        let mut draft = blank();
        draft.attributes.strength = strength as u8;
        draft.items = vec![item];
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        sr6::arm(&mut c);
        let weapons = c.sr6.unwrap().weapons;
        weapons.into_iter().find(|w| w.id == "item").unwrap()
    };
    for e in examples("weapons") {
        let weapon = held(find(&e["id"]), number(&e["strength"]));
        assert_eq!(weapon.damage, e["damage"].as_str().unwrap(), "{e}");
    }
    for e in examples("eased") {
        let (from, to) = (number(&e["from"]), number(&e["to"]));
        let mut heavy = all.clone();
        let text = from.to_string();
        heavy.retain(|i| i.data["rules"]["leastStrength"] == text);
        assert!(!heavy.is_empty(), "{e}");
        for weapon in heavy {
            let note = |weapon: OwnedItem, strength| {
                let notes = held(weapon, strength).notes;
                notes
                    .iter()
                    .any(|n| n.to_string().starts_with("It takes Strength"))
            };
            let with = OwnedItem {
                children: vec![find(&e["part"])],
                ..weapon.clone()
            };
            assert!(note(weapon, from - 1), "{e}");
            assert!(!note(with.clone(), to), "{e}");
            assert!(note(with, to - 1), "{e}");
        }
    }
}

/// Every app runs on every network, and nothing it does is left out.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn networks_run_their_apps() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let url = format!("sqlite:{root}/game_data.db?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let skills = skills(&pool).await.unwrap();
    let all = entries(&pool, "gear/gears").await;
    let of = |what: &str| -> Vec<OwnedItem> {
        let all = all.iter().filter(|d| d["matrix"][what] == true);
        all.map(|data| OwnedItem {
            id: data["id"].as_str().unwrap().to_string(),
            catalog_id: data["id"].as_str().unwrap().to_string(),
            kind: "gear/gears".to_string(),
            name: data["name"].as_str().unwrap().to_string(),
            quantity: 1.0,
            equipped: true,
            wireless: true,
            active: what == "app",
            data: data.clone(),
            ..Default::default()
        })
        .collect()
    };
    let (networks, apps) = (of("network"), of("app"));
    assert_eq!((networks.len(), apps.len()), (3, 9));
    for network in &networks {
        for app in &apps {
            assert_eq!(goes_in(app, network), Ok(true), "{}", app.name);
            let mut draft = blank();
            draft.items = vec![OwnedItem {
                children: vec![app.clone()],
                ..network.clone()
            }];
            assert_eq!(notes(&draft, &skills), Vec::<String>::new(), "{}", app.name);
            let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
            c.pools = sr6::pools(&c, &skills);
            sr6::arm(&mut c);
            sr6_matrix::connect(&mut c, &skills, &Default::default());
            let device = c.sr6.unwrap().matrix.devices.remove(0);
            assert!(device.linked && device.programs[0].running);
            assert_ne!(device.programs[0].summary, "", "{}", app.name);
        }
    }
}

/// Options that a book offers for one vehicle go in no other.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn options_of_one_vehicle_fit_only_that() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let url = format!("sqlite:{root}/game_data.db?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let made = |kind: &str, data: Value| OwnedItem {
        id: data["id"].as_str().unwrap().to_string(),
        catalog_id: data["id"].as_str().unwrap().to_string(),
        kind: kind.to_string(),
        name: data["name"].as_str().unwrap().to_string(),
        quantity: 1.0,
        equipped: true,
        data,
        ..Default::default()
    };
    const VEHICLES: &str = "vehicles/vehicles";
    let vehicles = entries(&pool, VEHICLES).await;
    let vehicles: Vec<_> = vehicles.into_iter().map(|v| made(VEHICLES, v)).collect();
    let mut seen = 0;
    for option in entries(&pool, "vehicles/mods").await {
        let fits = option["rules"]["fits"].as_array().cloned();
        let fits = fits.unwrap_or_default();
        let own = |v: &&OwnedItem| fits.contains(&json!(v.catalog_id));
        if !vehicles.iter().any(|v| own(&v)) {
            continue;
        }
        let option = made("vehicles/mods", option);
        for vehicle in &vehicles {
            let expected = Ok(own(&vehicle));
            assert_eq!(goes_in(&option, vehicle), expected, "{}", option.name);
        }
        seen += 1;
    }
    assert_eq!(seen, 3);
}
