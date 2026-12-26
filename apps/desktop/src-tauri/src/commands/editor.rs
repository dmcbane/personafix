//! Looking through the catalogue with the player's folders of custom data on top.

use std::path::Path;

use personafix_core::model::edition::Edition;
use personafix_core::say;
use personafix_data::{
    custom,
    editor::{self, Brought, Explained, Found, Query},
};
use sqlx::SqlitePool;
use tauri::State;
use tokio::sync::Mutex;

use super::custom_data::{self, CustomData};
use super::house_rules::{own_file, read_list};
use super::parse_edition;
use crate::error::AppError;
use crate::state::AppState;

/// What a folder changes, by its content: reading a big one takes a while.
struct Read {
    folder: CustomData,
    brought: Brought,
}

static READ: Mutex<Vec<Read>> = Mutex::const_new(vec![]);

/// What each folder of the edition changes. One that can't be used is left out; the list of
/// custom data says why.
pub async fn brought(
    list: &Path,
    pool: &SqlitePool,
    edition: Edition,
) -> Result<Vec<Brought>, AppError> {
    let mut all: Vec<CustomData> = read_list(list)?;
    all.retain(|c| c.edition == edition && c.report.refused.is_none());
    let mut kept = READ.lock().await;
    kept.retain(|r| r.folder.edition != edition || all.contains(&r.folder));
    let mut out = vec![];
    for folder in all {
        if let Some(known) = kept.iter().find(|r| r.folder == folder) {
            out.push(known.brought.clone());
            continue;
        }
        // One whose files have changed since it was checked.
        let (read, _) = custom_data::folders(std::slice::from_ref(&folder));
        if read.is_empty() {
            continue;
        }
        let brought = Brought {
            id: folder.data.id.clone(),
            name: folder.data.name.clone(),
            changes: custom::changes(pool, edition, &read).await?.0,
        };
        out.push(brought.clone());
        kept.push(Read { folder, brought });
    }
    Ok(out)
}

pub(super) async fn original(state: &AppState) -> Result<SqlitePool, AppError> {
    let none = || AppError::validation(say!("No game data is loaded"));
    state.original_data().await.ok_or_else(none)
}

#[tauri::command]
pub async fn search_catalogue(
    edition: String,
    query: Query,
    state: State<'_, AppState>,
) -> Result<Found, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = original(&state).await?;
    let folders = brought(&own_file(custom_data::LIST)?, &pool, edition).await?;
    Ok(editor::search(&pool, edition, &query, &folders).await?)
}

/// `folder`: the entry as that folder has it. "": as the game data does.
#[tauri::command]
pub async fn explain_entry(
    edition: String,
    kind: String,
    id: String,
    folder: String,
    state: State<'_, AppState>,
) -> Result<Explained, AppError> {
    explained(&state, parse_edition(&edition)?, &kind, &id, &folder).await
}

/// `folder`: the id of the one it is from. "": it is of the game data.
pub(super) async fn explained(
    state: &AppState,
    edition: Edition,
    kind: &str,
    id: &str,
    folder: &str,
) -> Result<Explained, AppError> {
    let pool = original(state).await?;
    let folders = match folder.is_empty() {
        true => vec![],
        false => brought(&own_file(custom_data::LIST)?, &pool, edition).await?,
    };
    let from = folders.iter().find(|f| f.id == folder);
    if from.is_none() && !folder.is_empty() {
        return Err(AppError::validation(say!("This folder can't be used")));
    }
    Ok(editor::explain(&pool, edition, kind, id, from).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::game_file;

    #[tokio::test]
    async fn folders_are_read_again_once_they_change() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let (list, mine) = (dir.path().join("list.json"), dir.path().join("Mine"));
        std::fs::create_dir(&mine).unwrap();
        let write = |name: &str| {
            let text = format!(r#"{{"gears": [{{"name": "{name}"}}]}}"#);
            std::fs::write(mine.join("custom_gear.json"), text).unwrap();
        };
        let found = async || {
            let folders = brought(&list, &pool, Edition::SR5).await.unwrap();
            let query = Query {
                folder: "mine".to_string(),
                ..Default::default()
            };
            let found = editor::search(&pool, Edition::SR5, &query, &folders).await;
            let found = found.unwrap().entries.into_iter();
            found.map(|e| e.name).collect::<Vec<_>>()
        };
        assert_eq!(found().await, Vec::<String>::new());
        write("Rope");
        let check = async || custom_data::add(&list, &pool, Edition::SR5, &mine).await;
        check().await.unwrap();
        assert_eq!(found().await, ["Rope"]);
        write("Net");
        check().await.unwrap();
        assert_eq!(found().await, ["Net"]);
    }
}
