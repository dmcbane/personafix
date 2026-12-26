//! The folders with custom data that the player makes in the app.

use std::collections::BTreeMap;
use std::path::Path;

use personafix_core::model::{edition::Edition, said::Said};
use personafix_core::say;
use personafix_data::custom::{self, About, Bundle, Entry};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use super::custom_data::{CHANGING, CustomData, LIST, add, forget, own_folders};
use super::editor::original;
use super::entries::labels;
use super::house_rules::{own_file, read_list};
use super::parse_edition;
use crate::error::AppError;
use crate::state::AppState;

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Those of an edition. What a crash kept from the list is put on it.
pub async fn all(
    list: &Path,
    pool: &SqlitePool,
    edition: Edition,
) -> Result<Vec<CustomData>, AppError> {
    let own = own_folders(list);
    own.tidy()?;
    let known = || -> Result<Vec<CustomData>, AppError> {
        let mut all: Vec<CustomData> = read_list(list)?;
        all.retain(|c| c.edition == edition && c.own);
        Ok(all)
    };
    let listed = known()?;
    for id in own.all(edition)? {
        let place = own.place(&id)?;
        let print = custom::read(&place)?.print;
        if !listed
            .iter()
            .any(|c| c.data.id == id && c.data.print == print)
        {
            add(list, pool, edition, &place).await?;
        }
    }
    known()
}

#[tauri::command]
pub async fn list_own_folders(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<CustomData>, AppError> {
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    all(&own_file(LIST)?, &pool, parse_edition(&edition)?).await
}

/// Makes a folder, or renames one. Gives its id.
#[tauri::command]
pub async fn save_own_folder(
    edition: String,
    id: Option<String>,
    about: About,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    let list = own_file(LIST)?;
    let own = own_folders(&list);
    let id = match id {
        Some(id) => {
            own.describe(&id, &about)?;
            id
        }
        None => {
            let id = new_id();
            own.make(&id, edition, &about)?;
            id
        }
    };
    add(&list, &pool, edition, &own.place(&id)?).await?;
    Ok(id)
}

#[tauri::command]
pub async fn delete_own_folder(id: String) -> Result<(), AppError> {
    let _changing = CHANGING.lock().await;
    let list = own_file(LIST)?;
    let own = own_folders(&list);
    let edition = own.edition(&id)?;
    own.delete(&id)?;
    forget(&list, edition, &id)
}

#[derive(Debug, Serialize)]
pub struct Contents {
    pub entries: Vec<Entry>,
    /// Files that change parts of entries by rule. The app uses them, but can't edit them.
    pub rules: Vec<String>,
    /// What the kinds are called.
    pub kinds: BTreeMap<String, Said>,
}

#[tauri::command]
pub async fn list_own_entries(id: String) -> Result<Contents, AppError> {
    let (entries, rules) = own_folders(&own_file(LIST)?).entries(&id)?;
    Ok(Contents {
        kinds: labels(&entries),
        entries,
        rules,
    })
}

#[derive(Debug, Serialize)]
pub struct Copied {
    pub id: String,
    /// What couldn't be taken over.
    pub left: Vec<Said>,
}

/// Makes an own folder out of one of others, which stays as it is.
pub async fn copy(
    list: &Path,
    pool: &SqlitePool,
    edition: Edition,
    id: &str,
    name: &str,
) -> Result<Copied, AppError> {
    let all: Vec<CustomData> = read_list(list)?;
    let from = all.iter().find(|c| c.edition == edition && c.data.id == id);
    let from = from.ok_or_else(|| AppError::validation(say!("This folder isn't on the list")))?;
    let folder = custom::read(&from.path)?;
    let about = About {
        name: name.to_string(),
        version: folder.version.clone(),
        description: folder.description.clone(),
    };
    let new = new_id();
    let (path, left) = own_folders(list).copy(&folder, &new, edition, &about)?;
    add(list, pool, edition, &path).await?;
    Ok(Copied { id: new, left })
}

#[tauri::command]
pub async fn copy_custom_data(
    edition: String,
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Copied, AppError> {
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    let edition = parse_edition(&edition)?;
    copy(&own_file(LIST)?, &pool, edition, &id, &name).await
}

#[tauri::command]
pub async fn export_own_folder(id: String, path: String) -> Result<(), AppError> {
    let own = own_folders(&own_file(LIST)?);
    Ok(own.export_to(&id, Path::new(path.trim()))?)
}

/// What to do when the folder is there already.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Again {
    Ask,
    Replace,
    /// As one more folder, with an id of its own.
    Both,
}

#[derive(Debug, Serialize)]
pub struct Imported {
    pub edition: Edition,
    pub name: String,
    /// None: it is there already, and nothing was done.
    pub id: Option<String>,
}

pub async fn import(
    list: &Path,
    pool: &SqlitePool,
    file: &Path,
    again: Again,
) -> Result<Imported, AppError> {
    let mut bundle = Bundle::read(file)?;
    let own = own_folders(list);
    let all: Vec<CustomData> = read_list(list)?;
    let listed = all.iter().any(|c| c.data.id == bundle.id);
    let mut out = Imported {
        edition: bundle.edition,
        name: bundle.about.name.clone(),
        id: None,
    };
    let there = own.has(&bundle.id);
    match again {
        Again::Ask if listed || there => return Ok(out),
        Again::Replace if there && own.edition(&bundle.id)? != bundle.edition => {
            return Err(AppError::validation(say!("Yours is for another edition")));
        }
        Again::Both => bundle.id = new_id(),
        _ => {}
    }
    let path = own.import(&bundle, again == Again::Replace)?;
    add(list, pool, bundle.edition, &path).await?;
    out.id = Some(bundle.id);
    Ok(out)
}

#[tauri::command]
pub async fn import_custom_data(
    path: String,
    again: Again,
    state: State<'_, AppState>,
) -> Result<Imported, AppError> {
    let pool = original(&state).await?;
    let _changing = CHANGING.lock().await;
    import(&own_file(LIST)?, &pool, Path::new(path.trim()), again).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{custom_data::chosen, test_support::game_file};

    fn about(name: &str) -> About {
        About {
            name: name.to_string(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn own_folders_are_on_the_list_and_travel() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let list = dir.path().join("list.json");
        let own = own_folders(&list);
        let edition = Edition::SR5;
        let id = new_id();
        // As after a crash before it was on the list.
        own.make(&id, edition, &about("Ours")).unwrap();
        let mine = all(&list, &pool, edition).await.unwrap();
        assert_eq!((mine.len(), mine[0].own), (1, true));
        assert!(all(&list, &pool, Edition::SR4).await.unwrap().is_empty());

        // The player knows what changes in it, so nothing is said of that.
        let wanted = [mine[0].data.clone()];
        let new = Entry {
            file: String::new(),
            kind: "gear/gears".to_string(),
            adds: true,
            data: serde_json::json!({"id": "x", "name": "Rope"}),
        };
        own.draft(&id, None, Some(&new)).unwrap().keep().unwrap();
        add(&list, &pool, edition, &own.place(&id).unwrap())
            .await
            .unwrap();
        let found = chosen(&list, edition, &wanted).unwrap();
        assert!(found.notes.is_empty() && found.usable[0].data != wanted[0]);

        let file = dir.path().join("ours.json");
        own.export_to(&id, &file).unwrap();
        let bring = async |again| import(&list, &pool, &file, again).await.unwrap().id;
        assert_eq!(bring(Again::Ask).await, None);
        assert_eq!(bring(Again::Replace).await, Some(id.clone()));
        assert_ne!(bring(Again::Both).await, Some(id.clone()));
        assert_eq!(all(&list, &pool, edition).await.unwrap().len(), 2);

        // A copy of the files somewhere else isn't the same folder.
        let copy = dir.path().join("Elsewhere");
        std::fs::create_dir(&copy).unwrap();
        for entry in std::fs::read_dir(own.place(&id).unwrap()).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
        assert!(add(&list, &pool, edition, &copy).await.is_err());
        own.delete(&id).unwrap();
        forget(&list, edition, &id).unwrap();
        let theirs = add(&list, &pool, edition, &copy).await.unwrap();
        assert_eq!(theirs.iter().filter(|c| !c.own).count(), 1);
        let copied = super::copy(&list, &pool, edition, &id, "Mine again").await;
        let copied = copied.unwrap();
        assert!(copied.left.is_empty() && own.has(&copied.id));
        assert_eq!(own.entries(&copied.id).unwrap().0[0].data, new.data);
    }
}
