use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tauri::State;

use super::house_rules::{Start, set_campaign_start_db};
use super::parse_edition;
use super::paths::{campaigns_dir, remember_campaign};
use personafix_core::model::edition::Edition;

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

/// Makes the file of a new campaign in a folder. If that fails, there is none.
pub(super) async fn create_in(
    folder: &Path,
    name: &str,
    edition: Edition,
    start: &Start,
) -> Result<(Campaign, OpenCampaign), AppError> {
    let id = uuid::Uuid::new_v4().to_string();
    std::fs::create_dir_all(folder).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    let name = pick_unique_name(folder, name).await;
    let path = folder.join(format!("{id}.srx"));
    let pool = SqlitePool::connect_with(options(&path).create_if_missing(true)).await?;
    let made = async {
        let campaign = create_campaign_db(&pool, &id, &name, &edition.to_string()).await?;
        set_campaign_start_db(&pool, start).await?;
        Ok(campaign)
    };
    match made.await {
        Ok(campaign) => Ok((campaign, OpenCampaign { pool, path })),
        Err(e) => {
            pool.close().await;
            std::fs::remove_file(&path)?;
            Err(e)
        }
    }
}

/// Puts a campaign in view.
pub(super) async fn enter(state: &AppState, campaign: &Campaign, open: OpenCampaign) {
    remember_campaign(state, &open.path.to_string_lossy(), &campaign.name).await;
    *state.campaign.write().await = Some(open);
}

#[tauri::command]
pub async fn create_campaign(
    name: String,
    edition: String,
    state: State<'_, AppState>,
) -> Result<Campaign, AppError> {
    let edition = parse_edition(&edition)?;
    let made = create_in(&campaigns_dir(), &name, edition, &Start::default()).await?;
    let (campaign, open) = made;
    enter(&state, &campaign, open).await;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::character::list_characters_db;
    use crate::commands::details::load_extras_db;
    use crate::commands::test_support::setup_test_db;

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
    async fn a_campaign_file_is_not_trusted() {
        let folder = tempfile::tempdir().unwrap();
        // Odd names are names, and not options for the database.
        let name = match cfg!(windows) {
            // It has no names with a question mark.
            true => "a%3Fmode=memory&b#.srx",
            false => "a?mode=memory&b.srx",
        };
        let file = folder.path().join(name);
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
