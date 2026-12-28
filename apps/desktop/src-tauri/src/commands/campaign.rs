use std::path::{Path, PathBuf};

use personafix_core::say;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tauri::State;

use super::parse_edition;
use super::paths::{campaigns_dir, remember_campaign};
use crate::error::AppError;
use crate::state::{AppState, OpenCampaign};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Campaign {
    pub id: String,
    pub name: String,
    pub edition: String,
}

/// A campaign's file can come from anybody. Triggers and the like that somebody has put into it may
/// not use functions that reach beyond it.
fn options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .pragma("trusted_schema", "OFF")
}

// -- Open campaign (testable core) --

pub async fn open_campaign_db(pool: &SqlitePool) -> Result<Campaign, AppError> {
    // Files created by older versions need the newer tables and columns. Check that this is
    // a campaign first, so opening some other SQLite file never writes our schema into it.
    sqlx::query("SELECT id FROM campaigns LIMIT 1")
        .fetch_one(pool)
        .await?;
    personafix_data::MIGRATOR.run(pool).await?;

    let row: (String, String, String) =
        sqlx::query_as("SELECT id, name, edition FROM campaigns LIMIT 1")
            .fetch_one(pool)
            .await?;
    Ok(Campaign {
        id: row.0,
        name: row.1,
        edition: row.2,
    })
}

/// Create a new campaign database at the given path, run migrations, insert record.
pub async fn create_campaign_db(
    pool: &SqlitePool,
    id: &str,
    name: &str,
    edition: &str,
) -> Result<Campaign, AppError> {
    personafix_data::MIGRATOR.run(pool).await?;

    sqlx::query("INSERT INTO campaigns (id, name, edition) VALUES (?, ?, ?)")
        .bind(id)
        .bind(name)
        .bind(edition)
        .execute(pool)
        .await?;

    Ok(Campaign {
        id: id.to_string(),
        name: name.to_string(),
        edition: edition.to_string(),
    })
}

/// Returns true if any .srx file in `dir` has a campaign named `check`.
async fn campaign_name_exists(dir: &Path, check: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("srx") {
            continue;
        }
        if let Ok(pool) = SqlitePool::connect_with(options(&path).read_only(true)).await {
            let row: Option<(String,)> = sqlx::query_as("SELECT name FROM campaigns LIMIT 1")
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
            pool.close().await;
            if matches!(&row, Some((n,)) if n == check) {
                return true;
            }
        }
    }
    false
}

/// Returns `desired` if unique, else `desired (2)`, `desired (3)`, ...
async fn pick_unique_name(dir: &Path, desired: &str) -> String {
    if !campaign_name_exists(dir, desired).await {
        return desired.to_string();
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{desired} ({n})");
        if !campaign_name_exists(dir, &candidate).await {
            return candidate;
        }
        n += 1;
    }
}

#[tauri::command]
pub async fn create_campaign(
    name: String,
    edition: String,
    state: State<'_, AppState>,
) -> Result<Campaign, AppError> {
    parse_edition(&edition)?;

    let id = uuid::Uuid::new_v4().to_string();

    let db_dir = campaigns_dir();
    std::fs::create_dir_all(&db_dir).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;

    let unique_name = pick_unique_name(&db_dir, &name).await;

    let db_path = db_dir.join(format!("{id}.srx"));
    let pool = SqlitePool::connect_with(options(&db_path).create_if_missing(true)).await?;

    let campaign = create_campaign_db(&pool, &id, &unique_name, &edition).await?;

    remember_campaign(&state, &db_path.to_string_lossy(), &campaign.name).await;

    let path = db_path;
    *state.campaign.write().await = Some(OpenCampaign { pool, path });

    Ok(campaign)
}

#[tauri::command]
pub async fn open_campaign(path: String, state: State<'_, AppState>) -> Result<Campaign, AppError> {
    let db_path = PathBuf::from(&path);
    let pool = SqlitePool::connect_with(options(&db_path)).await?;

    let campaign = open_campaign_db(&pool).await?;
    remember_campaign(&state, &path, &campaign.name).await;

    let path = db_path;
    *state.campaign.write().await = Some(OpenCampaign { pool, path });

    Ok(campaign)
}

/// Copies a campaign from elsewhere into the app's folder, once it is sure that it is one. The
/// original is only read.
pub async fn take_in(dir: &Path, source: &mut impl std::io::Read) -> Result<PathBuf, AppError> {
    let io = |e: std::io::Error| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    };
    std::fs::create_dir_all(dir).map_err(io)?;
    let mut copy = tempfile::Builder::new()
        .prefix("new-")
        .suffix(".part")
        .tempfile_in(dir)
        .map_err(io)?;
    std::io::copy(source, &mut copy).map_err(io)?;
    let pool = SqlitePool::connect_with(options(copy.path())).await?;
    let one = sqlx::query("SELECT id FROM campaigns LIMIT 1");
    let found = match one.fetch_one(&pool).await {
        Ok(_) => open_campaign_db(&pool).await,
        Err(sqlx::Error::Database(_) | sqlx::Error::RowNotFound) => Err(AppError::validation(
            say!("This file isn't a personafix campaign"),
        )),
        Err(e) => Err(e.into()),
    };
    pool.close().await;
    found?;
    let path = dir.join(format!("{}.srx", uuid::Uuid::new_v4()));
    copy.persist_noclobber(&path).map_err(|e| io(e.error))?;
    Ok(path)
}

/// Phones give an address where the desktop gives a path.
#[cfg(mobile)]
fn chosen(app: &tauri::AppHandle, file: &str) -> std::io::Result<std::fs::File> {
    use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
    let Ok(file) = file.parse::<FilePath>();
    let mut read = OpenOptions::new();
    read.read(true);
    app.fs().open(file, read)
}

/// Brings a file that the player has chosen to where the app can work with it, and says where.
#[cfg(mobile)]
#[tauri::command]
pub async fn take_in_campaign(file: String, app: tauri::AppHandle) -> Result<String, AppError> {
    let mut source = chosen(&app, &file).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    let path = take_in(&campaigns_dir(), &mut source).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(desktop)]
#[tauri::command]
pub async fn take_in_campaign(file: String) -> Result<String, AppError> {
    let mut source = std::fs::File::open(&file).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: format!("{file}: {e}"),
    })?;
    let path = take_in(&campaigns_dir(), &mut source).await?;
    Ok(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::character::list_characters_db;
    use crate::commands::details::load_extras_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::edition::Edition;

    /// 0.82 knew neither house rules nor pictures, and 0.83 had the later one of the two.
    #[tokio::test]
    async fn campaigns_from_before_there_were_pictures_open() {
        for (version, known) in [("0.82.0", &[][..]), ("0.83.0", &[13][..])] {
            let folder = tempfile::tempdir().unwrap();
            let file = folder.path().join("old.srx");
            let url = format!("sqlite:{}?mode=rwc", file.display());
            let pool = SqlitePool::connect(&url).await.unwrap();
            let then = sqlx::migrate::Migrator {
                migrations: personafix_data::MIGRATOR
                    .iter()
                    .filter(|m| m.version <= 11 || known.contains(&m.version))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into(),
                ..sqlx::migrate::Migrator::DEFAULT
            };
            then.run(&pool).await.unwrap();
            for sql in [
                "INSERT INTO campaigns (id, name, edition) VALUES ('c1', 'Old', 'SR5')",
                "INSERT INTO characters (id, campaign_id, edition, name) VALUES ('a', 'c1', 'SR5', 'Cerri')",
                "INSERT INTO character_base (character_id, metatype, attributes_json) VALUES ('a', 'Elf', '{}')",
            ] {
                sqlx::query(sql).execute(&pool).await.unwrap();
            }
            pool.close().await;

            // Twice, as the second time nothing is left to do.
            for _ in 0..2 {
                let pool = SqlitePool::connect(&url).await.unwrap();
                let campaign = open_campaign_db(&pool).await;
                assert_eq!(campaign.unwrap().name, "Old", "{version}");
                assert_eq!(list_characters_db(&pool, "c1").await.unwrap().len(), 1);
                let extras = load_extras_db(&pool, "a").await.unwrap();
                assert!(extras.portraits.is_empty());
                let house = sqlx::query("SELECT house_json FROM campaigns");
                house.fetch_one(&pool).await.unwrap();
                let ran = sqlx::query("SELECT version FROM _sqlx_migrations");
                let ran = ran.fetch_all(&pool).await.unwrap().len();
                assert_eq!(ran, personafix_data::MIGRATOR.iter().count());
                pool.close().await;
            }
        }
    }

    /// A campaign written by 0.50 (schema 6) must open with its characters and ledger intact.
    #[tokio::test]
    async fn opening_an_older_campaign_upgrades_it() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap(); // foreign keys are on by default
        let old = sqlx::migrate::Migrator {
            migrations: personafix_data::MIGRATOR
                .iter()
                .filter(|m| m.version <= 6)
                .cloned()
                .collect::<Vec<_>>()
                .into(),
            ..sqlx::migrate::Migrator::DEFAULT
        };
        old.run(&pool).await.unwrap();
        for sql in [
            "INSERT INTO campaigns (id, name, edition) VALUES ('c1', 'Old', 'SR5')",
            "INSERT INTO characters (id, campaign_id, edition, name) VALUES ('ch1', 'c1', 'SR5', 'Cerri')",
            "INSERT INTO character_base (character_id, metatype, attributes_json) VALUES ('ch1', 'Elf', '{}')",
            "INSERT INTO ledger (character_id, event_type, payload_json) VALUES ('ch1', 'KarmaReceived', '{}')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }

        let campaign = open_campaign_db(&pool).await.unwrap();
        assert_eq!(campaign.edition, "SR5");
        let chars = list_characters_db(&pool, "c1").await.unwrap();
        assert_eq!((chars.len(), chars[0].edition), (1, Edition::SR5));
        let (ledger,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ledger")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(ledger, 1);
        let broken = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(broken.is_empty());
        assert!(
            sqlx::query("DELETE FROM ledger")
                .execute(&pool)
                .await
                .is_err()
        );
        sqlx::query("INSERT INTO campaigns (id, name, edition) VALUES ('c2', 'New', 'SR6')")
            .execute(&pool)
            .await
            .expect("SR6 is allowed after the upgrade");
    }

    #[tokio::test]
    async fn opening_a_non_campaign_file_leaves_it_untouched() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        assert!(open_campaign_db(&pool).await.is_err());
        let (tables,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sqlite_master")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[tokio::test]
    async fn test_create_campaign_db() {
        let pool = setup_test_db().await;
        let campaign = create_campaign_db(&pool, "c1", "Test Campaign", "SR5")
            .await
            .unwrap();
        assert_eq!(campaign.id, "c1");
        assert_eq!(campaign.name, "Test Campaign");
        assert_eq!(campaign.edition, "SR5");

        // Verify it's in the database
        let (name,): (String,) = sqlx::query_as("SELECT name FROM campaigns WHERE id = 'c1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(name, "Test Campaign");
    }

    #[tokio::test]
    async fn a_campaign_is_copied_and_the_original_stays() {
        let folder = tempfile::tempdir().unwrap();
        let theirs = folder.path().join("sent.srx");
        let made = options(&theirs).create_if_missing(true);
        let pool = SqlitePool::connect_with(made).await.unwrap();
        create_campaign_db(&pool, "c1", "Sent", "SR6")
            .await
            .unwrap();
        pool.close().await;
        let before = std::fs::read(&theirs).unwrap();
        let own = folder.path().join("own");

        let mut source = std::fs::File::open(&theirs).unwrap();
        let path = take_in(&own, &mut source).await.unwrap();
        assert!(path.starts_with(&own) && path.extension().unwrap() == "srx");
        let pool = SqlitePool::connect_with(options(&path)).await.unwrap();
        assert_eq!(open_campaign_db(&pool).await.unwrap().name, "Sent");
        pool.close().await;
        assert_eq!(std::fs::read(&theirs).unwrap(), before);
    }

    #[tokio::test]
    async fn what_is_no_campaign_is_not_taken_in() {
        let folder = tempfile::tempdir().unwrap();
        let mut half = &b"SQLite format 3\0 and then nothing"[..];
        for source in [&mut &b"a holiday picture"[..], &mut &b""[..], &mut half] {
            let refused = take_in(folder.path(), source).await.unwrap_err();
            assert_eq!(refused.message, "This file isn't a personafix campaign");
        }
        // Nothing is left of it either.
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn a_campaign_file_is_not_trusted() {
        let folder = tempfile::tempdir().unwrap();
        // Odd names are names, and not options for the database.
        let file = folder.path().join("a?mode=memory&b.srx");
        let made = options(&file).create_if_missing(true);
        let pool = SqlitePool::connect_with(made).await.unwrap();
        create_campaign_db(&pool, "c1", "Mine", "SR5")
            .await
            .unwrap();
        pool.close().await;
        assert!(file.exists());
        for made in [options(&file), options(&file).read_only(true)] {
            let pool = SqlitePool::connect_with(made).await.unwrap();
            let trusted: i64 = sqlx::query_scalar("PRAGMA trusted_schema")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(trusted, 0);
            assert_eq!(open_campaign_db(&pool).await.unwrap().name, "Mine");
        }
    }

    #[tokio::test]
    async fn test_open_campaign_roundtrip() {
        let tmp_path = std::env::temp_dir().join(format!("pf_test_{}.srx", uuid::Uuid::new_v4()));
        let db_url = format!("sqlite:{}?mode=rwc", tmp_path.display());

        {
            let pool = SqlitePool::connect(&db_url).await.unwrap();
            create_campaign_db(&pool, "c1", "My Campaign", "SR4")
                .await
                .unwrap();
            pool.close().await;
        }

        let reopen_url = format!("sqlite:{}?mode=rw", tmp_path.display());
        let pool2 = SqlitePool::connect(&reopen_url).await.unwrap();
        let campaign = open_campaign_db(&pool2).await.unwrap();
        assert_eq!(campaign.name, "My Campaign");
        assert_eq!(campaign.id, "c1");
        pool2.close().await;
        let _ = std::fs::remove_file(&tmp_path);
    }
}
