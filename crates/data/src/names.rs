//! What the entries of the game data are called in other languages. Everything goes by the English
//! name; these are only shown.

use std::collections::{BTreeMap, HashMap};

use personafix_core::language::Names;
use personafix_core::model::edition::Edition;
use sqlx::SqlitePool;

use crate::DataResult;

/// The names for a language, by kind. Under the kind "" are those that are called the same in every
/// kind, for where it isn't known. Empty: the data was made before there were any.
pub async fn load(pool: &SqlitePool, edition: Edition, language: &str) -> DataResult<Names> {
    let table = "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'names'";
    let there: i64 = sqlx::query_scalar(table).fetch_one(pool).await?;
    if there == 0 {
        return Ok(Names::new());
    }
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind, english, shown FROM names WHERE language = ? AND edition = ? \
         ORDER BY kind, english",
    )
    .bind(language)
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let mut out = Names::new();
    let mut anywhere: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (kind, english, shown) in rows {
        anywhere
            .entry(english.clone())
            .and_modify(|known| {
                if known.as_ref() != Some(&shown) {
                    *known = None;
                }
            })
            .or_insert_with(|| Some(shown.clone()));
        out.entry(kind).or_default().insert(english, shown);
    }
    let anywhere = anywhere.into_iter();
    let anywhere: HashMap<_, _> = anywhere.filter_map(|(e, s)| Some((e, s?))).collect();
    if !anywhere.is_empty() {
        out.insert(String::new(), anywhere);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn names_are_found_by_kind_and_data_without_them_is_fine() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        assert!(load(&pool, Edition::SR5, "de").await.unwrap().is_empty());
        crate::MIGRATOR.run(&pool).await.unwrap();
        assert!(load(&pool, Edition::SR5, "de").await.unwrap().is_empty());
        for (language, edition, kind, english, shown) in [
            ("de", "SR5", "gear/gears", "Kettle", "Kessel"),
            ("de", "SR5", "gear/gears", "Bat", "Schläger"),
            ("de", "SR5", "critters/metatypes", "Bat", "Fledermaus"),
            ("fr", "SR5", "gear/gears", "Kettle", "Bouilloire"),
            ("de", "SR4", "gear/gears", "Kettle", "Topf"),
        ] {
            sqlx::query("INSERT INTO names VALUES (?, ?, ?, ?, ?)")
                .bind(language)
                .bind(edition)
                .bind(kind)
                .bind(english)
                .bind(shown)
                .execute(&pool)
                .await
                .unwrap();
        }
        let names = load(&pool, Edition::SR5, "de").await.unwrap();
        assert_eq!(names["gear/gears"]["Kettle"], "Kessel");
        assert_eq!(names["critters/metatypes"]["Bat"], "Fledermaus");
        assert_eq!(names[""].len(), 1);
    }
}
