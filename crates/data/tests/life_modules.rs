//! Reads every life module in the game data. Chummer has no sample characters built with them, so
//! this is what shows that nothing in them is passed over.

use std::collections::{BTreeMap, BTreeSet};

use personafix_core::engine::requirements::Facts;
use personafix_core::model::life_modules::ModuleGrant;
use personafix_data::life_modules::{ModuleOffer, list, offer};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};

async fn pool() -> SqlitePool {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let options = SqliteConnectOptions::new().filename(data).read_only(true);
    SqlitePool::connect_with(options).await.unwrap()
}

/// Takes the first option of every question, or writes something.
async fn answered(pool: &SqlitePool, module: &str, version: &str) -> ModuleOffer {
    let mut answers = BTreeMap::new();
    loop {
        let offer = offer(pool, module, version, &answers, "x").await.unwrap();
        let open = offer
            .questions
            .iter()
            .find(|q| !answers.contains_key(&q.key));
        let Some(q) = open else {
            return offer;
        };
        let first = q.options.first().cloned();
        answers.insert(q.key.clone(), first.unwrap_or("Something".to_string()));
    }
}

async fn offer_unanswered(
    pool: &SqlitePool,
    module: &str,
    version: &str,
    none: &BTreeMap<String, String>,
) -> ModuleOffer {
    offer(pool, module, version, none, "x").await.unwrap()
}

fn facts() -> Facts {
    Facts::default()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_module_can_be_taken() {
    let pool = pool().await;
    let stages = list(&pool, &facts()).await.unwrap();
    let names: Vec<&str> = stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Nationality",
            "Formative Years",
            "Teen Years",
            "Further Education",
            "Real Life"
        ]
    );
    let (mut count, mut notes, mut empty) = (0, BTreeSet::new(), BTreeSet::new());
    for module in stages.iter().flat_map(|s| &s.modules) {
        let versions: Vec<&str> = match module.versions.as_slice() {
            [] => vec![""],
            all => all.iter().map(|v| v.id.as_str()).collect(),
        };
        for version in versions {
            let offer = answered(&pool, &module.id, version).await;
            assert!(offer.complete, "{} {}", module.name, offer.module.version);
            let name = format!("{}/{}", module.name, offer.module.version);
            notes.extend(offer.module.notes.iter().map(|n| format!("{name}: {n}")));
            if offer.module.grants.is_empty() {
                empty.insert(name);
            }
            // Without answers it can be read too, but not taken if one is needed.
            let none = BTreeMap::new();
            let bare = offer_unanswered(&pool, &module.id, version, &none).await;
            let needed = bare.questions.iter().any(|q| q.otherwise.is_none());
            assert_eq!(bare.complete, !needed);
            count += 1;
        }
    }
    assert_eq!(count, 325);
    // Not in the game data.
    let missing = "Warm Body/: There is no quality 'Corporate Pariah'";
    assert_eq!(notes, BTreeSet::from([missing.to_string()]));
    assert_eq!(
        empty,
        BTreeSet::from(["Skipped Further Education/".to_string()])
    );
}

/// The data says how much karma to hand back for the qualities a module gives. If those numbers
/// agree with the qualities read here, none was missed.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn granted_qualities_match_the_karma_the_data_sets_aside() {
    let pool = pool().await;
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog \
         WHERE edition = 'SR5' AND kind = 'lifemodules/modules' ORDER BY rowid",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut differ = vec![];
    let (mut same, mut silent) = (0, 0);
    for (json,) in rows {
        let module: serde_json::Value = serde_json::from_str(&json).unwrap();
        let list = |v: &serde_json::Value| match v {
            serde_json::Value::Array(all) => all.clone(),
            serde_json::Value::Null => vec![],
            one => vec![one.clone()],
        };
        let mut versions = list(&module["versions"]["version"]);
        if versions.is_empty() {
            versions.push(serde_json::json!({"id": ""}));
        }
        for version in versions {
            let set_aside = |field: &str| -> i32 {
                [&module, &version]
                    .iter()
                    .filter_map(|p| p["bonus"][field].as_str())
                    .map(|n| n.parse::<i32>().unwrap())
                    .sum()
            };
            let id = module["id"].as_str().unwrap();
            let offer = answered(&pool, id, version["id"].as_str().unwrap()).await;
            let (mut positive, mut negative) = (0, 0);
            for grant in &offer.module.grants {
                let (cost, times) = match grant {
                    ModuleGrant::Quality { quality, times } => (quality.cost, i32::from(*times)),
                    ModuleGrant::Sinner { quality, .. } => (quality.cost, 1),
                    _ => continue,
                };
                if cost > 0 {
                    positive += cost * times;
                } else {
                    negative += cost * times;
                }
            }
            let data = (
                set_aside("freepositivequalities"),
                set_aside("freenegativequalities"),
            );
            let name = format!("{}/{}", offer.module.name, offer.module.version);
            if data == (0, 0) {
                // Nothing to compare with.
                silent += usize::from((positive, negative) != (0, 0));
            } else if data == (positive, negative) {
                same += 1;
            } else {
                differ.push(format!("{name} {data:?} {:?}", (positive, negative)));
            }
        }
    }
    // The first is set down as the net amount; the others leave out the positive quality.
    assert_eq!(
        differ,
        [
            "Farm Living/ (1, 0) (9, -8)",
            "Moroccan Citizen/ (0, -5) (7, -5)",
            "Former Royal Gendarmerie or National Police Force/ (0, -7) (18, -7)",
        ]
    );
    println!("{same} the same, {silent} give qualities the data sets nothing aside for");
    assert!(same > 40);
}
