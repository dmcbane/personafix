//! What the user's own game data says about who may have which quality can all be read, and
//! nothing in it points at an entry that isn't there. Nothing from the book is here.

use std::collections::BTreeSet;

use personafix_core::{
    engine::{
        sr6_arts::{data, infected, paths},
        sr6_gear::{arms, data::effects},
    },
    model::{items::OwnedItem, qualities::Quality},
};
use personafix_data::{
    sr6::{metatypes, qualities, skills},
    sr6_arts::brought,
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
