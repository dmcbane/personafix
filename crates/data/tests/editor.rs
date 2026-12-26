//! The catalogue browser and the entry editor with the whole of the game data.

use std::collections::BTreeSet;

use personafix_core::engine::{
    bonus_guide,
    effects::{Support, support},
};
use personafix_core::model::edition::Edition;
use personafix_data::{
    catalog::everything,
    custom::{About, Own, Report},
    editor::{
        self,
        edit::{self, Work},
    },
};
use serde_json::Value;
use sqlx::SqlitePool;

const EDITIONS: [Edition; 3] = [Edition::SR4, Edition::SR5, Edition::SR6];

async fn game_data() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro")).await;
    pool.expect("run `make migrate` first")
}

/// Every bonus that the engine applies can be put together, or is known to need the raw view.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_applied_bonus_of_the_data_is_offered() {
    let pool = game_data().await;
    let kinds: Vec<(String, String)> =
        sqlx::query_as("SELECT DISTINCT edition, kind FROM catalog WHERE edition <> 'SR6'")
            .fetch_all(&pool)
            .await
            .unwrap();
    let mut missing = BTreeSet::new();
    for (edition, kind) in kinds.iter().filter(|(_, k)| !k.starts_with("lifemodules/")) {
        let edition: Edition = serde_json::from_value(edition.as_str().into()).unwrap();
        let known: BTreeSet<&str> = (bonus_guide::list(edition).into_iter().map(|b| b.tag))
            .chain(bonus_guide::raw_only(edition))
            .collect();
        for item in everything(&pool, edition, kind).await.unwrap() {
            for block in ["bonus", "wirelessbonus", "pairbonus", "firstlevelbonus"] {
                let tags = item.data[block].as_object().into_iter().flatten();
                let tags = tags.map(|(tag, _)| tag.as_str());
                let applied = tags.filter(|t| support(t, edition) == Support::Applied);
                let new = applied.filter(|t| !known.contains(t));
                missing.extend(new.map(|t| format!("{edition} {t}")));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

/// `SHOW=40` prints every fortieth, to be read.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_entry_can_be_explained() {
    let pool = game_data().await;
    let every: Option<usize> = std::env::var("SHOW").ok().and_then(|n| n.parse().ok());
    let mut seen = 0;
    for edition in EDITIONS {
        let all = editor::search(&pool, edition, &editor::Query::default(), &[]).await;
        for kind in all.unwrap().kinds {
            for item in everything(&pool, edition, &kind.kind).await.unwrap() {
                let meaning = editor::meaning(&kind.kind, edition, &item.data);
                seen += 1;
                let told = meaning.does.iter().chain(&meaning.not);
                assert!(told.clone().all(|t| !t.trim().is_empty()), "{}", item.name);
                if every.is_some_and(|n| seen % n == 0) && told.count() > 0 {
                    println!("{edition} {} {}: {meaning:#?}", kind.kind, item.name);
                }
            }
        }
    }
    assert!(seen > 9000, "{seen}");
}

/// A new entry of every kind that players take things from, and a changed one of each book.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_kind_takes_new_and_changed_entries() {
    const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";
    let pool = game_data().await;
    let place = tempfile::tempdir().unwrap();
    let mut wrong = vec![];
    for edition in EDITIONS {
        let own = Own::new(place.path().join(edition.to_string()));
        let about = About {
            name: "Ours".to_string(),
            ..Default::default()
        };
        own.make(ID, edition, &about).unwrap();
        let all = editor::search(&pool, edition, &editor::Query::default(), &[]).await;
        for kind in all.unwrap().kinds.into_iter().filter(|k| k.main) {
            let kind = kind.kind;
            let shape = edit::shape(&pool, edition, &kind).await.unwrap();
            let mut new = edit::blank(&pool, edition, &kind, "ours").await.unwrap();
            match shape.words {
                true => new = "Ours alone".into(),
                false => new["name"] = "Ours alone".into(),
            }
            let work = |changes: Option<&str>, data: Value| Work {
                folder: ID.to_string(),
                was: None,
                kind: kind.clone(),
                changes: changes.map(str::to_string),
                data,
            };
            let mut works = vec![("new", work(None, new))];
            let entries = everything(&pool, edition, &kind).await.unwrap();
            let last = entries.last().unwrap();
            for (what, item) in [("first", &entries[0]), ("last", last)] {
                let mut data = item.data.clone();
                if let Some(fields) = data.as_object_mut() {
                    fields.insert("ours".to_string(), "1".into());
                    works.push((what, work(Some(&item.id), data)));
                }
            }
            for (what, work) in works {
                let before = Report::default();
                let tried = edit::check(&pool, edition, &own, &before, &work).await;
                let checked = tried.unwrap().checked;
                if std::env::var_os("SHOW").is_some() {
                    println!(
                        "{edition} {kind} {what}: {:?} {:?}",
                        checked.price, checked.notes
                    );
                }
                wrong.extend(
                    checked
                        .stops
                        .iter()
                        .map(|s| format!("{edition} {kind} {what}: {s}")),
                );
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
