//! Characters that the players don't know of. The app refuses to send them to a hub, and to print
//! them together with those that the players know.

use std::collections::BTreeSet;
use std::path::Path;

use personafix_core::model::attributes::RacialLimits;
use personafix_core::say;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

use super::{deletion::is_there, get_pool};
use crate::error::AppError;
use crate::state::AppState;

/// The ids of those that are marked, and of their spirits, pets and the like.
pub(crate) async fn marked(pool: &SqlitePool) -> Result<BTreeSet<String>, AppError> {
    marked_in(&mut *pool.acquire().await?).await
}

/// What only is marked because of this character gets a mark of its own, as that is about to go.
pub(crate) async fn owner_goes(db: &mut SqliteConnection, id: &str) -> Result<(), AppError> {
    let marked = marked_in(db).await?;
    if marked.contains(id) {
        for one in &marked {
            set(db, one, true).await?;
        }
    }
    Ok(())
}

async fn marked_in(db: &mut SqliteConnection) -> Result<BTreeSet<String>, AppError> {
    let all: Vec<(String, bool, Option<String>)> = sqlx::query_as(
        "SELECT c.id, c.gm_only, b.racial_limits_json \
         FROM characters c JOIN character_base b ON b.character_id = c.id",
    )
    .fetch_all(db)
    .await?;
    let mut marked = BTreeSet::new();
    let mut owned = vec![];
    for (id, is_marked, limits) in all {
        if is_marked {
            marked.insert(id);
        } else if let Some(limits) = limits {
            let limits: RacialLimits = serde_json::from_str(&limits)?;
            if let Some(owner) = limits.critter.and_then(|c| c.owner) {
                owned.push((id, owner.character_id));
            }
        }
    }
    // What belongs to a spirit's spirit does so as well.
    loop {
        let before = marked.len();
        for (id, owner) in &owned {
            if marked.contains(owner) {
                marked.insert(id.clone());
            }
        }
        if marked.len() == before {
            return Ok(marked);
        }
    }
}

pub async fn set_db(pool: &SqlitePool, id: &str, only: bool) -> Result<(), AppError> {
    set(&mut *pool.acquire().await?, id, only).await
}

pub(crate) async fn set(db: &mut SqliteConnection, id: &str, only: bool) -> Result<(), AppError> {
    let done = sqlx::query("UPDATE characters SET gm_only = ? WHERE id = ?")
        .bind(only)
        .bind(id)
        .execute(db)
        .await?;
    match done.rows_affected() {
        0 => Err(AppError::not_found("character", id)),
        _ => Ok(()),
    }
}

/// For whatever sends a character to others.
pub(crate) async fn may_be_sent(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    match marked(pool).await?.contains(id) {
        true => Err(AppError::validation(say!(
            "This character is for the game master only, so it isn't sent to a hub. Take that mark \
             off in the campaign first"
        ))),
        false => Ok(()),
    }
}

/// The same for a character in a campaign that may not be open. `open`: the one that is. If the file
/// was moved, only that one can tell.
pub(crate) async fn may_be_shared(
    file: &Path,
    id: &str,
    open: Option<&SqlitePool>,
) -> Result<(), AppError> {
    let mut known = false;
    if let Some(open) = open {
        may_be_sent(open, id).await?;
        known = is_there(open, id).await.is_ok();
    }
    if !file.exists() {
        return match known {
            true => Ok(()),
            false => Err(AppError::validation(say!(
                "The campaign that this character is from isn't where it was, so the app can't tell \
                 whether it is for the game master only. Open that campaign first"
            ))),
        };
    }
    let options = SqliteConnectOptions::new()
        .filename(file)
        .read_only(true)
        .pragma("trusted_schema", "OFF");
    let pool = SqlitePool::connect_with(options).await?;
    let done = async {
        let columns = sqlx::query_scalar::<_, String>("SELECT name FROM pragma_table_info(?)")
            .bind("characters")
            .fetch_all(&pool)
            .await?;
        if columns.is_empty() {
            return Err(AppError::validation(say!(
                "The campaign that this character is from can't be read, so the app can't tell \
                 whether it is for the game master only"
            )));
        }
        // Campaigns of older versions have no such marks.
        match columns.iter().any(|c| c == "gm_only") {
            true => may_be_sent(&pool, id).await,
            false => Ok(()),
        }
    }
    .await;
    pool.close().await;
    done
}

#[tauri::command]
pub async fn set_game_master_only(
    character_id: String,
    only: bool,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    set_db(&get_pool(&state).await?, &character_id, only).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{create_character_db, list_characters_db};
    use crate::commands::import_export::{export_character_json_db, import_character_json_db};
    use crate::commands::sheets::{Data, Format, file_db};
    use crate::commands::test_support::setup_test_db;
    use crate::hub::commands::{Target, look, upload};
    use crate::hub::keep::{Keep, Source};
    use crate::pages::Paper;
    use personafix_core::model::{attributes::Metatype, edition::Edition};
    use personafix_core::sheets::shared::Share;

    /// "a" is known to the players, "b" isn't, and "c" belongs to "b".
    async fn campaign() -> SqlitePool {
        fill(setup_test_db().await).await
    }

    async fn fill(pool: SqlitePool) -> SqlitePool {
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        for id in ["a", "b", "c"] {
            create_character_db(&pool, id, "c1", &Edition::SR5, id, &Metatype::Human, None)
                .await
                .unwrap();
        }
        let limits =
            crate::commands::metatypes::get_racial_limits_for(&Edition::SR5, &Metatype::Human);
        let mut limits = serde_json::to_value(limits.unwrap()).unwrap();
        limits["critter"] = serde_json::to_value(personafix_core::model::critter::Critter {
            owner: Some(personafix_core::model::critter::Owner {
                character_id: "b".to_string(),
                item_id: String::new(),
            }),
            ..Default::default()
        })
        .unwrap();
        sqlx::query("UPDATE character_base SET racial_limits_json = ? WHERE character_id = 'c'")
            .bind(limits.to_string())
            .execute(&pool)
            .await
            .unwrap();
        set_db(&pool, "b", true).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn what_belongs_to_a_marked_one_is_marked_too() {
        let pool = campaign().await;
        let all = list_characters_db(&pool, "c1").await.unwrap();
        let all: Vec<_> = all.iter().map(|c| (&*c.id, c.gm_only)).collect();
        assert_eq!(all, [("a", false), ("b", true), ("c", true)]);
        set_db(&pool, "b", false).await.unwrap();
        assert!(marked(&pool).await.unwrap().is_empty());
        assert!(set_db(&pool, "nobody", true).await.is_err());
    }

    #[tokio::test]
    async fn what_a_deleted_one_owned_stays_marked() {
        let pool = campaign().await;
        crate::commands::deletion::delete_character_db(&pool, "b")
            .await
            .unwrap();
        let all: Vec<_> = marked(&pool).await.unwrap().into_iter().collect();
        assert_eq!(all, ["c"]);
    }

    #[tokio::test]
    async fn a_marked_one_is_not_sent() {
        let pool = campaign().await;
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().join("hub"));
        let share = Share::default();
        for (id, sent) in [("a", true), ("b", false), ("c", false)] {
            let game = Data::Same(None);
            let seen = look(&pool, game, None, id, share, "en", Paper::A4).await;
            assert_eq!(seen.is_ok(), sent, "{id}");
            let to = Target {
                hub: "h".to_string(),
                id: None,
                shared: false,
            };
            let source = Source {
                campaign: "c1".to_string(),
                file: "f".to_string(),
                character: id.to_string(),
            };
            let done = upload(&keep, &pool, game, &to, &source, share, "").await;
            let why = done.unwrap_err().message;
            assert_eq!(why.contains("game master only"), !sent, "{id}: {why}");
        }
    }

    #[tokio::test]
    async fn a_copy_that_is_there_already_is_not_shared() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.srx");
        // It isn't there, so only the campaign in view can tell.
        let open = campaign().await;
        for (view, id, may) in [
            (None, "a", false),
            (Some(&open), "a", true),
            (Some(&open), "b", false),
            (Some(&open), "d", false),
        ] {
            let done = may_be_shared(&file, id, view).await;
            assert_eq!(done.is_ok(), may, "{id}");
        }
        let options = SqliteConnectOptions::new().filename(&file);
        let there = SqlitePool::connect_with(options.create_if_missing(true));
        let there = there.await.unwrap();
        personafix_data::MIGRATOR.run(&there).await.unwrap();
        let there = fill(there).await;
        may_be_shared(&file, "a", None).await.unwrap();
        let refused = may_be_shared(&file, "b", None).await.unwrap_err();
        assert!(refused.message.contains("game master only"), "{refused}");

        // An older one has no marks. One that can't be read may have some.
        let old = "ALTER TABLE characters DROP COLUMN gm_only";
        sqlx::query(old).execute(&there).await.unwrap();
        there.close().await;
        may_be_shared(&file, "b", None).await.unwrap();
        std::fs::write(&file, "").unwrap();
        assert!(may_be_shared(&file, "b", None).await.is_err());
    }

    #[tokio::test]
    async fn sheets_do_not_mix_them() {
        let pool = campaign().await;
        for (kind, who, made) in [
            ("full", &["a"][..], true),
            ("full", &["b", "c"], true),
            ("full", &["a", "b"], false),
            ("short", &["a", "c"], false),
            // This one is for the game master.
            ("game_master", &["a", "b"], true),
        ] {
            let wanted = serde_json::json!({"characters": who, "options": {"kind": kind}});
            let wanted = serde_json::from_value(wanted).unwrap();
            let file = file_db(&pool, Data::Same(None), wanted, Format::Text).await;
            assert_eq!(file.is_ok(), made, "{kind} {who:?}");
        }
    }

    #[tokio::test]
    async fn the_mark_goes_along_to_another_campaign() {
        let pool = campaign().await;
        let folder = tempfile::tempdir().unwrap();
        for (id, is_marked) in [("a", false), ("b", true)] {
            let file = folder.path().join(id);
            let file = file.to_str().unwrap();
            export_character_json_db(&pool, id, file).await.unwrap();
            let new = import_character_json_db(&pool, "c1", file).await.unwrap();
            assert_eq!(marked(&pool).await.unwrap().contains(&new), is_marked);
        }
    }
}
