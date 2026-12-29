//! Deleting a character for good.

use personafix_core::model::said::Said;
use personafix_core::say;
use sqlx::{Connection, SqliteConnection, SqlitePool};

use super::game_master_only;
use crate::error::AppError;

/// Whatever has the id of its character.
const PARTS: [&str; 5] = [
    "plugin_data",
    "portraits",
    "character_details",
    "character_base",
    "ledger",
];
/// The same as in the first migration.
const GUARD: &str = "CREATE TRIGGER IF NOT EXISTS ledger_no_delete
    BEFORE DELETE ON ledger
BEGIN
    SELECT RAISE(ABORT, 'ledger table is append-only: DELETE is not permitted');
END";

pub async fn is_there(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let found: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM characters WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await?;
    match found {
        0 => Err(AppError::not_found("character", id)),
        _ => Ok(()),
    }
}

/// Everything about it is gone from the file afterwards, also what was changed or taken away
/// earlier. Critters whose owner it was stay, and say that their owner isn't there. Returns what
/// went wrong after it was deleted.
pub async fn delete_character_db(pool: &SqlitePool, id: &str) -> Result<Option<Said>, AppError> {
    let mut db = pool.acquire().await?;
    sqlx::query("PRAGMA secure_delete = ON")
        .fetch_all(&mut *db)
        .await?;
    delete_all(&mut db, id).await?;
    Ok(clean(&mut db).await.err().map(|e| {
        say!(
            "The character is deleted, but the campaign's file couldn't be cleaned up: {why}. \
             Traces of its earlier texts can still be in there until another character is deleted",
            why = e.told()
        )
    }))
}

/// All or nothing.
async fn delete_all(db: &mut SqliteConnection, id: &str) -> Result<(), AppError> {
    // Nobody else writes before the end, and nobody ever sees the file without the guard.
    let mut db = db.begin_with("BEGIN IMMEDIATE").await?;
    game_master_only::owner_goes(&mut db, id).await?;
    // The history can only be added to, except here, where all of one character's goes. What the
    // file says that the guard is doesn't matter: nothing from the file is ever run.
    sqlx::query("DROP TRIGGER IF EXISTS main.ledger_no_delete")
        .execute(&mut *db)
        .await?;
    for part in PARTS {
        sqlx::query(&format!("DELETE FROM {part} WHERE character_id = ?"))
            .bind(id)
            .execute(&mut *db)
            .await?;
    }
    let done = sqlx::query("DELETE FROM characters WHERE id = ?")
        .bind(id)
        .execute(&mut *db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found("character", id));
    }
    sqlx::query(GUARD).execute(&mut *db).await?;
    Ok(db.commit().await?)
}

/// Texts that were changed or taken away before were only marked as free. This writes the file
/// anew without them.
async fn clean(db: &mut SqliteConnection) -> Result<(), AppError> {
    sqlx::query("VACUUM").execute(&mut *db).await?;
    // Does nothing unless somebody has given the file a log of its own.
    let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(db)
        .await?;
    match busy {
        0 => Ok(()),
        _ => Err(AppError::validation("the file is in use")),
    }
}

#[cfg(test)]
mod tests {
    use personafix_core::ledger::events::LedgerEvent;
    use personafix_core::model::attributes::Metatype;
    use personafix_core::model::critter::{Critter, Owner};
    use personafix_core::model::edition::Edition;
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};

    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{create_character_db, get_character_db, list_characters_db};
    use crate::commands::ledger::{append_event, get_ledger_db};
    use crate::commands::metatypes::get_racial_limits_for;

    const LONG: usize = 3000;

    fn mark(name: &str) -> String {
        format!("SECRET{name} ").repeat(LONG)
    }

    async fn run(pool: &SqlitePool, sql: &str, text: &str) {
        sqlx::query(sql).bind(text).execute(pool).await.unwrap();
    }

    /// Characters "a" and "b" with something everywhere, and a critter of "a".
    async fn campaign(folder: &std::path::Path, mode: SqliteJournalMode) -> SqlitePool {
        let options = SqliteConnectOptions::new()
            .filename(folder.join("campaign.srx"))
            .create_if_missing(true)
            .journal_mode(mode);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        for (id, name) in [("a", "SECRETNAME"), ("b", "KEPTNAME")] {
            create_character_db(&pool, id, "c1", &Edition::SR5, name, &Metatype::Elf, None)
                .await
                .unwrap();
            let own = if id == "a" { "SECRET" } else { "KEPT" };
            let text = |name: &str| mark(name).replace("SECRET", own);
            // The first ones are replaced or taken away again.
            for turn in ["early", "late"] {
                for sql in [
                    "UPDATE character_base SET notes = ?1 WHERE character_id = ?2",
                    "INSERT OR REPLACE INTO character_details VALUES (?2, json_quote(?1), ?1)",
                    "DELETE FROM portraits WHERE character_id = ?2 AND ?1 <> ''",
                    "INSERT INTO portraits VALUES (?2 || '-p', ?2, '', 1, 'image/png', ?1)",
                    "INSERT OR REPLACE INTO plugin_data VALUES (?2, 'p', 'Plugin', json_quote(?1))",
                ] {
                    sqlx::query(sql)
                        .bind(text(turn))
                        .bind(id)
                        .execute(&pool)
                        .await
                        .unwrap();
                }
            }
            for reason in [text("event"), format!("{own}short")] {
                let event = LedgerEvent::KarmaReceived {
                    amount: 5,
                    reason,
                    run_id: None,
                };
                append_event(&mut pool.acquire().await.unwrap(), id, &event)
                    .await
                    .unwrap();
            }
        }
        let mut limits = get_racial_limits_for(&Edition::SR5, &Metatype::Human).unwrap();
        limits.critter = Some(Critter {
            owner: Some(Owner {
                character_id: "a".to_string(),
                item_id: "bound".to_string(),
            }),
            ..Default::default()
        });
        let (sr5, beast) = (Edition::SR5, Metatype::from("Beast"));
        create_character_db(&pool, "rex", "c1", &sr5, "Rex", &beast, Some(&limits))
            .await
            .unwrap();
        pool
    }

    fn on_disk(folder: &std::path::Path) -> Vec<u8> {
        let files = std::fs::read_dir(folder).unwrap();
        let files = files.map(|f| std::fs::read(f.unwrap().path()).unwrap());
        files.collect::<Vec<_>>().concat()
    }

    fn has(bytes: &[u8], text: &str) -> bool {
        bytes.windows(text.len()).any(|w| w == text.as_bytes())
    }

    async fn is_guarded(pool: &SqlitePool) {
        for sql in [
            "DELETE FROM ledger WHERE character_id = ?",
            "UPDATE ledger SET payload_json = '' WHERE character_id = ?",
        ] {
            let refused = sqlx::query(sql).bind("b").execute(pool).await;
            assert!(refused.unwrap_err().to_string().contains("append-only"));
        }
        assert_eq!(get_ledger_db(pool, "b").await.unwrap().len(), 2);
    }

    /// Every table with something of a character, also those that come with later versions.
    async fn tables(pool: &SqlitePool) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT t.name, c.name FROM sqlite_master t, pragma_table_info(t.name) c
             WHERE t.type = 'table' AND (c.name = 'character_id'
             OR (t.name = 'characters' AND c.name = 'id')
             OR EXISTS (SELECT 1 FROM pragma_foreign_key_list(t.name) f
                        WHERE f.\"table\" = 'characters' AND f.\"from\" = c.name))",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn rows(pool: &SqlitePool, id: &str) -> Vec<i64> {
        let mut counts = vec![];
        for (table, column) in tables(pool).await {
            let count = format!("SELECT COUNT(*) FROM {table} WHERE {column} = ?");
            let count = sqlx::query_scalar(&count).bind(id).fetch_one(pool).await;
            counts.push(count.unwrap());
        }
        counts
    }

    #[tokio::test]
    async fn a_deleted_character_is_gone_from_the_file() {
        for mode in [SqliteJournalMode::Delete, SqliteJournalMode::Wal] {
            let folder = tempfile::tempdir().unwrap();
            let pool = campaign(folder.path(), mode).await;
            let before = rows(&pool, "b").await;
            assert!(before.len() == 6 && before.iter().all(|n| *n > 0));
            assert_eq!(rows(&pool, "a").await, before);
            let disk = on_disk(folder.path());
            assert!(has(&disk, "SECRETearly") && has(&disk, "SECRETNAME"));

            assert_eq!(delete_character_db(&pool, "a").await.unwrap(), None);
            assert!(rows(&pool, "a").await.iter().all(|n| *n == 0));
            assert_eq!(rows(&pool, "b").await, before);
            let disk = on_disk(folder.path());
            assert!(!has(&disk, "SECRET"), "{mode:?}");
            assert!(has(&disk, "KEPTlate") && has(&disk, "KEPTshort"));
            is_guarded(&pool).await;

            // Its critter is still there.
            let left = list_characters_db(&pool, "c1").await.unwrap();
            assert_eq!(left.len(), 2);
            let rex = get_character_db(&pool, "rex").await.unwrap();
            assert_eq!(rex.base.name, "Rex");
            // What comes too late is refused, and doesn't make half a character.
            let late = LedgerEvent::KarmaReceived {
                amount: 1,
                reason: String::new(),
                run_id: None,
            };
            assert!(
                append_event(&mut pool.acquire().await.unwrap(), "a", &late)
                    .await
                    .is_err()
            );
            assert!(rows(&pool, "a").await.iter().all(|n| *n == 0));
            let again = delete_character_db(&pool, "a").await.unwrap_err();
            assert_eq!(again.kind, "not_found");
            is_guarded(&pool).await;
        }
    }

    #[test]
    fn the_guard_is_the_one_of_the_first_migration() {
        let first = personafix_data::MIGRATOR.iter().next().unwrap();
        assert!(first.version == 1 && first.sql.contains(&format!("{GUARD};")));
    }

    /// Somebody else made the file, with another trigger under that name, or with none.
    #[tokio::test]
    async fn nothing_that_a_file_says_is_run() {
        let folder = tempfile::tempdir().unwrap();
        let written = folder.path().join("written.db");
        for crafted in ["other", "missing", "odd"] {
            let place = folder.path().join(crafted);
            std::fs::create_dir(&place).unwrap();
            let pool = campaign(&place, SqliteJournalMode::Delete).await;
            let other = "CREATE TRIGGER ledger_no_delete BEFORE DELETE ON ledger
                         BEGIN UPDATE characters SET name = 'taken'; END";
            // SQLite only reads the first statement of it. Whoever runs the text runs all.
            let attach = format!(
                "UPDATE sqlite_master
                 SET sql = sql || '; ATTACH ''{}'' AS x; CREATE TABLE x.y (z)'
                 WHERE name = 'ledger_no_delete'",
                written.display()
            );
            let all: &[&str] = match crafted {
                "other" => &[other],
                "odd" => &[
                    other,
                    "PRAGMA writable_schema = ON",
                    &attach,
                    "PRAGMA writable_schema = OFF",
                ],
                _ => &[],
            };
            let mut db = pool.acquire().await.unwrap();
            for sql in ["DROP TRIGGER ledger_no_delete"].iter().chain(all) {
                sqlx::query(sql).execute(&mut *db).await.unwrap();
            }
            drop(db);
            pool.close().await;
            let file = SqliteConnectOptions::new().filename(place.join("campaign.srx"));
            let pool = SqlitePool::connect_with(file).await.unwrap();
            let done = delete_character_db(&pool, "a").await;
            assert!(!written.exists(), "{crafted}");
            done.unwrap();
            is_guarded(&pool).await;
            let names = list_characters_db(&pool, "c1").await.unwrap();
            assert!(names.iter().all(|c| c.name != "taken"), "{crafted}");
        }
    }

    #[tokio::test]
    async fn a_failure_in_the_middle_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let pool = campaign(folder.path(), SqliteJournalMode::Delete).await;
        let before = rows(&pool, "a").await;
        let history = format!("{:?}", get_ledger_db(&pool, "a").await.unwrap());
        // After the guard is down and all the rest is deleted.
        let stop = "CREATE TRIGGER stop BEFORE DELETE ON characters
                    BEGIN SELECT RAISE(ABORT, 'stopped'); END";
        run(&pool, stop, "").await;
        let failed = delete_character_db(&pool, "a").await.unwrap_err();
        assert!(failed.message.contains("stopped"));
        is_guarded(&pool).await;
        assert_eq!(rows(&pool, "a").await, before);
        let after = format!("{:?}", get_ledger_db(&pool, "a").await.unwrap());
        assert_eq!(after, history);
        run(&pool, "DROP TRIGGER stop", "").await;
        delete_character_db(&pool, "a").await.unwrap();
        is_guarded(&pool).await;
    }

    /// Somebody else reads the file, so that it can't be written anew.
    #[tokio::test]
    async fn what_could_not_be_cleaned_up_is_told() {
        let folder = tempfile::tempdir().unwrap();
        let pool = campaign(folder.path(), SqliteJournalMode::Wal).await;
        let mut reader = pool.begin().await.unwrap();
        let count = "SELECT COUNT(*) FROM characters";
        let _: i64 = sqlx::query_scalar(count)
            .fetch_one(&mut *reader)
            .await
            .unwrap();
        let told = delete_character_db(&pool, "a").await.unwrap().unwrap();
        assert!(told.to_string().contains("is deleted, but"), "{told}");
        assert!(rows(&pool, "a").await.iter().all(|n| *n == 0));
    }
}
