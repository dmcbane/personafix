//! What the entries of the game data are called in other languages. Everything goes by the English
//! name; these are only shown.

use std::collections::{BTreeMap, HashMap};

use personafix_core::language::Names;
use personafix_core::model::edition::Edition;
use sqlx::SqlitePool;

use crate::DataResult;

const SKILL: &str = "skills/skills";

type Pairs = &'static [(&'static str, &'static str)];

/// Our own names for ways to build a character of SR6, and for skills that SR5 has under no such
/// name, by language and kind. Never the names of a book's entries: those don't belong here.
const SR6_NAMES: [(&str, &str, Pairs); 2] = [
    (
        "de",
        "settings/settings",
        &[
            ("Priority", "Priorität"),
            ("Life Path", "Lebensweg"),
            ("Point Buy", "Punktekauf"),
            ("Sum-to-Ten", "Zehn-Punkte-Option"),
        ],
    ),
    (
        "de",
        SKILL,
        &[
            ("Exotic Weapons", "Exotische Waffen"),
            ("Piloting", "Steuern"),
        ],
    ),
];

/// No game data has names for SR6 in other languages. Its skills and metatypes that SR5 has too, as
/// such or as a group of skills, are called the same.
const FROM_SR5: &str = "SELECT DISTINCT c.kind, c.name, n.shown FROM catalog c \
    JOIN names n ON n.english = c.name AND n.edition = 'SR5' AND n.language = ? \
    WHERE c.edition = 'SR6' AND ((c.kind = 'metatypes/metatypes' AND n.kind = c.kind) \
      OR (c.kind = 'skills/skills' AND n.kind IN ('skills/skills', 'skills/skillgroups'))) \
    ORDER BY n.kind DESC";

/// The names for a language, by kind. Under the kind "" are those that are called the same in every
/// kind, for where it isn't known. Empty: the data was made before there were any.
pub async fn load(pool: &SqlitePool, edition: Edition, language: &str) -> DataResult<Names> {
    let table = "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'names'";
    let there: i64 = sqlx::query_scalar(table).fetch_one(pool).await?;
    if there == 0 {
        return Ok(Names::new());
    }
    let mut rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT kind, english, shown FROM names WHERE language = ? AND edition = ? \
         ORDER BY kind, english",
    )
    .bind(language)
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    if edition == Edition::SR6 {
        let more = sqlx::query_as(FROM_SR5).bind(language);
        rows.splice(0..0, more.fetch_all(pool).await?);
    }
    let ours = SR6_NAMES.iter().filter(|_| edition == Edition::SR6);
    let ours = ours.filter(|(code, _, _)| *code == language);
    let ours = ours.flat_map(|(_, kind, all)| all.iter().map(move |(e, s)| (*kind, *e, *s)));
    let ours = ours.map(|(kind, e, s)| (kind.to_string(), e.to_string(), s.to_string()));
    let mut out = Names::new();
    let mut anywhere: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (kind, english, shown) in ours.chain(rows) {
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
        for (kind, english, shown) in [
            ("skills/skillgroups", "Kitchen", "Küche"),
            ("skills/skills", "Whistling", "Pfeifen"),
            ("gear/gears", "Juggling", "Bälle"),
        ] {
            sqlx::query("INSERT INTO names VALUES ('de', 'SR5', ?, ?, ?)")
                .bind(kind)
                .bind(english)
                .bind(shown)
                .execute(&pool)
                .await
                .unwrap();
        }
        for name in ["Kitchen", "Juggling"] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, data_json) \
                 VALUES ('SR6', 'skills/skills', ?1, ?1, '{}')",
            )
            .bind(name)
            .execute(&pool)
            .await
            .unwrap();
        }
        let names = load(&pool, Edition::SR6, "de").await.unwrap();
        assert_eq!(names[SKILL]["Kitchen"], "Küche");
        assert_eq!(names[SKILL]["Piloting"], "Steuern");
        assert!(
            !names[SKILL].contains_key("Whistling"),
            "SR6 has no such skill"
        );
        assert!(!names[SKILL].contains_key("Juggling"), "that is gear");
        assert!(load(&pool, Edition::SR6, "fr").await.unwrap().is_empty());
    }
}
