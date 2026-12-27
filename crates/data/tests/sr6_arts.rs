//! What the user's own game data says about who may have which quality can all be read, and
//! nothing in it points at an entry that isn't there. Nothing from the book is here.

use std::collections::BTreeSet;

use personafix_core::{
    engine::{
        sr6_arts::{
            data, infected,
            paths::{self, StepTaken},
        },
        sr6_gear::{arms, data::effects},
        sr6_traits,
    },
    model::{
        character::{CharacterBase, CharacterDraft},
        items::OwnedItem,
        qualities::Quality,
    },
};
use personafix_data::{
    sr6::{metatypes, qualities, skills},
    sr6_arts::{GainOffer, brought, steps},
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    SqlitePool::connect(&url).await.expect("game_data.db")
}

async fn entries(pool: &SqlitePool, kind: &str) -> Vec<Value> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ?")
            .bind(kind)
            .fetch_all(pool)
            .await
            .unwrap();
    assert!(!rows.is_empty(), "{kind}");
    let read = |(json,): &(String,)| serde_json::from_str(json).unwrap();
    rows.iter().map(read).collect()
}

fn id(entry: &Value) -> String {
    entry["id"].as_str().unwrap().to_string()
}

fn as_quality(entry: &Value) -> Quality {
    Quality {
        id: id(entry),
        name: entry["name"].as_str().unwrap().to_string(),
        data: Some(entry.clone()),
        ..Default::default()
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_rules_of_all_qualities_can_be_read() {
    let pool = game().await;
    let mut all = vec![];
    for kind in [
        "qualities/qualities",
        "metatypes/infectedpowers",
        "metatypes/changelings",
        "critterpowers/powers",
    ] {
        all.extend(entries(&pool, kind).await);
    }
    let known: BTreeSet<String> = all.iter().map(id).collect();
    let mut ware: BTreeSet<String> = BTreeSet::new();
    for kind in ["cyberware/cyberwares", "bioware/biowares"] {
        for entry in entries(&pool, kind).await {
            ware.extend([id(&entry), kind.to_string()]);
            ware.extend(entry["category"].as_str().map(str::to_string));
        }
    }
    let learnable: Vec<String> = skills(&pool)
        .await
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    for entry in &all {
        let name = id(entry);
        let own = data::rules(&as_quality(entry)).unwrap();
        let infection = own.infection.clone().unwrap_or_default();
        let needs = own.needs.iter().map(|n| &n.id);
        let parts = own.parts.iter().flat_map(|p| &p.options);
        let ids = needs
            .chain(parts)
            .chain(&own.forbids)
            .chain(&infection.ends);
        for other in ids.chain(&infection.free).chain(&infection.optional) {
            assert!(known.contains(other), "{name}: {other}");
        }
        for other in own.forbids_ware.iter().chain(&own.allows_ware) {
            assert!(ware.contains(other), "{name}: {other}");
        }
        for skill in own.choice_needs.keys() {
            assert!(learnable.contains(skill), "{name}: {skill}");
        }
        for change in own.option_effects.values().chain(&own.effects) {
            let item = OwnedItem {
                rating: 1,
                data: json!({"effects": change}),
                ..Default::default()
            };
            assert!(!effects(&item).unwrap().is_empty(), "{name}");
        }
        for weapon in &own.weapons {
            let item = OwnedItem {
                data: weapon.clone(),
                ..Default::default()
            };
            assert!(arms::own_ratings(&item).unwrap()[0].is_some(), "{name}");
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_collective_and_infection_can_be_had() {
    let pool = game().await;
    let list = qualities(&pool).await.unwrap();
    let (mut collectives, mut infections) = (0, 0);
    for offer in &list.offers {
        let mut q = offer.quality.clone();
        let is_collective = q.data.as_ref().unwrap()["collective"] == true;
        if is_collective {
            let ask = offer.ask.as_ref();
            for choice in ask.map_or(vec![String::new()], |a| a.options.clone()) {
                q.choice = choice;
                assert!(brought(&pool, &q).await.unwrap().len() > 1, "{}", q.name);
            }
            collectives += 1;
        }
        if let Some(infected) = infected::read(&q) {
            assert!(infected.quality.data.as_ref().unwrap()["infectedMaximums"].is_object());
            for power in &offer.powers {
                q.data.as_mut().unwrap()["picks"] = json!({"power": power.id});
                assert_eq!(brought(&pool, &q).await.unwrap().len(), 1);
            }
            infections += 1;
        }
    }
    let printed = entries(&pool, "metatypes/changelings").await.len();
    assert_eq!(collectives, printed);
    let positive = |q: &&Value| q["infected"] == true && q["category"] == "Positive";
    let printed = entries(&pool, "qualities/qualities").await;
    assert_eq!(infections, printed.iter().filter(positive).count());
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_price_says_what_it_does_for_a_contact() {
    let list = qualities(&game().await).await.unwrap();
    let mut some = 0;
    for offer in &list.offers {
        let own = data::rules(&offer.quality).unwrap();
        let raises = &own.raises_connection;
        let person = own.contact.unwrap_or_default();
        for by in [raises, &person.connection_by_option] {
            if by.is_empty() {
                continue;
            }
            let labels: Vec<&String> = offer.prices.iter().map(|p| &p.label).collect();
            assert!(labels.iter().all(|l| by.contains_key(*l)), "{labels:?}");
            assert_eq!(labels.len(), by.len(), "{labels:?}");
            some += 1;
        }
    }
    assert!(some > 0);
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn all_metasapients_have_magic() {
    let all = metatypes(&game().await).await.unwrap();
    let mut some = 0;
    for option in &all {
        let sapient = option.limits.category == "Metasapient";
        assert_eq!(infected::innate_magic(&option.limits) > 0, sapient);
        some += usize::from(sapient);
    }
    assert!(some > 0);
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_step_of_a_path_leads_somewhere() {
    let pool = game().await;
    let known = entries(&pool, "qualities/qualities").await;
    let known: BTreeSet<String> = known.iter().map(id).collect();
    let mut steps = vec![];
    for entry in entries(&pool, "qualities/paths").await {
        steps.push(paths::step(&entry, &id(&entry)).unwrap());
    }
    let gained: BTreeSet<&String> = steps.iter().flat_map(|s| &s.gains).map(|g| &g.id).collect();
    for step in &steps {
        let ids = step
            .needs
            .iter()
            .chain(&step.needs_any)
            .chain(&step.forbids);
        let ids = ids.chain(&step.drops).chain(step.karma_with.keys());
        for other in ids.chain(step.gains.iter().map(|g| &g.id)) {
            assert!(known.contains(other), "{other}");
        }
    }
    // Each point on a path can be reached, or is over with its own step.
    let names = entries(&pool, "qualities/paths").await;
    let is_step = |entry: &Value| {
        let name = entry["name"].as_str().unwrap();
        names
            .iter()
            .any(|n| name.ends_with(n["name"].as_str().unwrap()))
    };
    for entry in entries(&pool, "qualities/qualities").await {
        let own = data::rules(&as_quality(&entry)).unwrap();
        if entry["qualityPath"].is_string() && !own.pays_later {
            assert!(
                gained.contains(&id(&entry)) || is_step(&entry),
                "{}",
                id(&entry)
            );
        }
    }
}

/// With an expertise, which some steps ask for.
fn someone() -> CharacterBase {
    let draft: CharacterDraft = serde_json::from_value(json!({
        "name": "", "edition": "SR6", "metatype": "Human", "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [{"id": "s", "name": "Close Combat", "linked_attribute": "AGI", "group": null,
            "rating": 5, "specializations": [{"name": "Stick", "bonus": 3}]}],
        "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap();
    draft.as_base()
}

/// Whoever has what a step asks for is offered it, can take it, and has nothing left to pick.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_step_of_a_path_can_be_taken() {
    let pool = game().await;
    let known = entries(&pool, "qualities/qualities").await;
    let mut wrong = vec![];
    for entry in entries(&pool, "qualities/paths").await {
        let step = paths::step(&entry, &id(&entry)).unwrap();
        let mut base = CharacterBase {
            items: vec![OwnedItem {
                kind: "weapons/weapons".to_string(),
                name: "Stick".to_string(),
                ..Default::default()
            }],
            ..someone()
        };
        let needed = step.needs.iter().chain(step.needs_any.first());
        base.qualities = needed
            .map(|n| Quality {
                choice: "before".to_string(),
                ..as_quality(known.iter().find(|q| id(q) == *n).unwrap())
            })
            .collect();
        // Some only come with a lot of Heat, and some only without any.
        let mut offers = vec![];
        for heat in [0, 20] {
            offers.extend(steps(&pool, &base, heat).await.unwrap());
        }
        let Some(offer) = offers.into_iter().find(|o| o.data["id"] == entry["id"]) else {
            wrong.push(format!("{}: not offered", id(&entry)));
            continue;
        };
        let choice = match offer.options.first() {
            Some(option) => option.clone(),
            None if offer.asks.is_empty() => String::new(),
            None => "Something".to_string(),
        };
        let named = |g: &GainOffer| Quality {
            choice: if g.gain.named {
                choice.clone()
            } else {
                String::new()
            },
            ..g.qualities[0].clone()
        };
        let taken = StepTaken {
            name: offer.name.clone(),
            gained: offer.gains.iter().map(named).collect(),
            data: offer.data.clone(),
            karma: if offer.open_karma { 1 } else { offer.karma },
            nuyen: offer.nuyen_at_least,
            choice: choice.clone(),
            ..Default::default()
        };
        if let Err(problem) = paths::price(&base, &taken) {
            wrong.push(problem.to_string());
        }
        paths::take(&mut base, &taken).unwrap();
        let again = |id: &&String| !step.gains.iter().any(|g| g.id == **id);
        for gone in step.drops.iter().filter(again) {
            assert!(
                !base
                    .qualities
                    .iter()
                    .any(|q| q.data.as_ref().unwrap()["id"] == **gone),
                "{gone}"
            );
        }
        wrong.extend(
            sr6_traits::picks(&base.qualities)
                .iter()
                .map(|p| p.to_string()),
        );
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
