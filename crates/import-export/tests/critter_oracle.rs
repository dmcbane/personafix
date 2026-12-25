//! Powers of critters in the characters that come with Chummer.

mod common;

use common::{Save, pool};
use personafix_core::engine::critter::{POWER, karma_spent};
use personafix_core::model::items::OwnedItem;
use personafix_import_export::{export::sr5::export_sr5, sr5};
use serde_json::Value;

fn text<'a>(v: &'a Value, field: &str) -> &'a str {
    v[field].as_str().unwrap_or_default()
}

fn each<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match &root[list][item] {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn powers(items: &[OwnedItem]) -> Vec<(String, i32, String)> {
    let all = items.iter().filter(|i| i.kind == POWER);
    all.map(|i| (i.name.clone(), i.rating, i.choice.clone()))
        .collect()
}

/// Every power in the files, with its rating or what it is for. Returns how many there were.
fn compare(saves: &[Save]) -> usize {
    let mut count = 0;
    for (name, raw, base) in saves {
        let saved = each(raw, "critterpowers", "critterpower");
        let ours = powers(&base.items);
        assert_eq!(saved.len(), ours.len(), "{name}");
        for (theirs, (power, rating, choice)) in saved.iter().zip(&ours) {
            assert_eq!(text(theirs, "name"), power, "{name}");
            let extra = match rating {
                0 => choice.clone(),
                rating => rating.to_string(),
            };
            assert_eq!(text(theirs, "extra"), extra, "{name}: {power}");
        }
        count += ours.len();
    }
    count
}

#[tokio::test]
#[ignore = "needs game_data.db and Chummer's characters"]
async fn powers_are_read_from_the_files() {
    let sr4 = compare(&common::sr4_saves("").await);
    let sr5 = compare(&common::sr5_saves().await);
    println!("{sr4} SR4 and {sr5} SR5 powers");
    assert!(sr4 > 50 && sr5 > 0);
}

#[tokio::test]
#[ignore = "needs game_data.db and Chummer's characters"]
async fn powers_come_back_from_an_exported_file() {
    let pool = pool().await;
    for (name, _, base) in common::sr5_saves().await {
        let xml = export_sr5(&base, &pool).await.unwrap();
        let chum = sr5::parse_str(&xml).unwrap();
        let again = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
        assert_eq!(powers(&base.items), powers(&again.items), "{name}");
        assert_eq!(karma_spent(&base), karma_spent(&again), "{name}");
    }
}
