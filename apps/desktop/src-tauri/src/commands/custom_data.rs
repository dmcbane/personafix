//! The player's folders with custom data. The app remembers where they are; characters remember
//! which ones they use.

use std::path::{Path, PathBuf};

use personafix_core::model::{
    edition::Edition,
    house_rules::{CustomRef, HouseRules},
    said::Said,
};
use personafix_core::say;
use personafix_data::{
    custom::{self, Folder, Own, Report},
    layer::{self, Book, Change},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;
use tokio::sync::Mutex;

use super::house_rules::{own_file, read_list, write_list};
use super::parse_edition;
use crate::error::AppError;
use crate::state::AppState;

/// A folder as it was when it was checked last.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomData {
    pub edition: Edition,
    pub path: PathBuf,
    pub data: CustomRef,
    pub description: String,
    pub report: Report,
    /// The app made it, and can write in it.
    #[serde(default)]
    pub own: bool,
}

impl CustomData {
    /// A reference without a print is by a name somebody else wrote.
    fn is(&self, want: &CustomRef) -> bool {
        let folder = self.path.file_name().and_then(|n| n.to_str());
        let named = [Some(self.data.name.as_str()), folder].contains(&Some(want.name.as_str()));
        self.data.id == want.id || want.print.is_empty() && named
    }
}

/// The app's own folders, next to the list.
pub(super) fn own_folders(list: &Path) -> Own {
    Own::new(list.with_file_name("custom_data"))
}

/// Held while the list or an own folder changes.
pub(super) static CHANGING: Mutex<()> = Mutex::const_new(());

pub(crate) const LIST: &str = "custom_data.json";

/// Checks a folder, or those inside it, and adds them to the list or renews what it says of them.
pub async fn add(
    list: &Path,
    pool: &SqlitePool,
    edition: Edition,
    path: &Path,
) -> Result<Vec<CustomData>, AppError> {
    let mut all: Vec<CustomData> = read_list(list)?;
    let own = own_folders(list);
    let folders = custom::find(path)?;
    let reports = custom::check_all(pool, edition, &folders).await?;
    for (folder, report) in folders.into_iter().zip(reports) {
        let new = CustomData {
            edition,
            report,
            data: CustomRef {
                id: folder.id,
                name: folder.name,
                version: folder.version,
                print: folder.print,
            },
            own: own.contains(&folder.path),
            path: folder.path,
            description: folder.description,
        };
        if !new.own && own.has(&new.data.id) {
            return Err(AppError::validation(say!(
                "{name} is a copy of a folder that you keep in the app",
                name = &new.data.name
            )));
        }
        let is_it = |c: &&mut CustomData| c.edition == edition && c.data.id == new.data.id;
        match all.iter_mut().find(is_it) {
            Some(old) => *old = new,
            None => all.push(new),
        }
    }
    all.sort_by_cached_key(|c| c.data.name.to_lowercase());
    write_list(list, &all)?;
    all.retain(|c| c.edition == edition);
    Ok(all)
}

/// Those that a way of making a character names, as they are on this computer. It has only the name
/// of a folder, or its id. One that isn't here stays as it is.
pub fn found(
    list: &Path,
    edition: Edition,
    wanted: &[CustomRef],
) -> Result<Vec<CustomRef>, AppError> {
    if wanted.is_empty() {
        return Ok(vec![]);
    }
    let all: Vec<CustomData> = read_list(list)?;
    let here = |want: &CustomRef| match all.iter().find(|c| c.edition == edition && c.is(want)) {
        Some(c) => c.data.clone(),
        None => want.clone(),
    };
    Ok(wanted.iter().map(here).collect())
}

/// What a table's choice comes to on this computer.
#[derive(Debug, Default)]
pub struct Chosen {
    /// Those that can be used, in the order of the choice.
    pub usable: Vec<CustomData>,
    pub notes: Vec<Said>,
}

pub fn chosen(list: &Path, edition: Edition, wanted: &[CustomRef]) -> Result<Chosen, AppError> {
    let mut out = Chosen::default();
    if wanted.is_empty() {
        return Ok(out);
    }
    let all: Vec<CustomData> = read_list(list)?;
    for want in wanted {
        let is_it = |c: &&CustomData| c.edition == edition && c.is(want);
        let Some(found) = all.iter().find(is_it) else {
            out.notes.push(say!(
                "The custom data \"{name}\" isn't on this computer. What the character has of it \
                 stays; the lists are without it. Add its folder in the house rules, under Custom \
                 data.",
                name = &want.name
            ));
            continue;
        };
        if let Some(why) = &found.report.refused {
            out.notes.push(say!(
                "The custom data \"{name}\" can't be used: {why}",
                name = &want.name,
                why
            ));
            continue;
        }
        // Of an own folder the player knows.
        if !want.print.is_empty() && found.data.print != want.print && !found.own {
            out.notes.push(say!(
                "The custom data \"{name}\" isn't the same as when it was chosen.",
                name = &want.name
            ));
        }
        out.usable.push(found.clone());
    }
    Ok(out)
}

/// The folders themselves. One that has changed on the disk has to be checked again first.
pub fn folders(usable: &[CustomData]) -> (Vec<Folder>, Vec<Said>) {
    let (mut folders, mut notes) = (vec![], vec![]);
    for one in usable {
        let name = &one.data.name;
        match custom::read(&one.path) {
            Ok(folder) if folder.print == one.data.print => folders.push(folder),
            Ok(_) => notes.push(say!(
                "The files of the custom data \"{name}\" have changed. It isn't used until you \
                 check it again.",
                name
            )),
            Err(e) => notes.push(say!(
                "The custom data \"{name}\" can't be read: {why}",
                name,
                why = e.to_string()
            )),
        }
    }
    notes.extend(custom::clashes(&folders));
    (folders, notes)
}

/// What the choice changes in the game data.
pub async fn changes(
    pool: &SqlitePool,
    edition: Edition,
    usable: &[CustomData],
) -> Result<Vec<Change>, AppError> {
    let (folders, _) = folders(usable);
    Ok(custom::changes(pool, edition, &folders).await?.0)
}

fn no_data() -> AppError {
    AppError::validation(say!("No game data is loaded"))
}

#[tauri::command]
pub async fn list_custom_data(edition: String) -> Result<Vec<CustomData>, AppError> {
    let edition = parse_edition(&edition)?;
    let mut all: Vec<CustomData> = read_list(&own_file(LIST)?)?;
    all.retain(|c| c.edition == edition);
    Ok(all)
}

#[tauri::command]
pub async fn add_custom_data(
    edition: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<Vec<CustomData>, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = state.original_data().await.ok_or_else(no_data)?;
    let _changing = CHANGING.lock().await;
    add(&own_file(LIST)?, &pool, edition, Path::new(path.trim())).await
}

/// Only forgets where it is.
#[tauri::command]
pub async fn remove_custom_data(edition: String, id: String) -> Result<(), AppError> {
    let edition = parse_edition(&edition)?;
    let _changing = CHANGING.lock().await;
    forget(&own_file(LIST)?, edition, &id)
}

pub(super) fn forget(list: &Path, edition: Edition, id: &str) -> Result<(), AppError> {
    let mut all: Vec<CustomData> = read_list(list)?;
    all.retain(|c| c.edition != edition || c.data.id != id);
    write_list(list, &all)
}

/// What the player should know about the custom data of these rules.
#[tauri::command]
pub async fn custom_data_notes(edition: String, house: HouseRules) -> Result<Vec<Said>, AppError> {
    let mut chosen = chosen(&own_file(LIST)?, parse_edition(&edition)?, &house.data)?;
    chosen.notes.extend(folders(&chosen.usable).1);
    Ok(chosen.notes)
}

/// The books to choose from, with those that custom data brings.
#[tauri::command]
pub async fn list_books(
    edition: String,
    data: Vec<CustomRef>,
    state: State<'_, AppState>,
) -> Result<Vec<Book>, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = state.original_data().await.ok_or_else(no_data)?;
    let usable = chosen(&own_file(LIST)?, edition, &data)?.usable;
    if usable.is_empty() {
        return Ok(layer::books(&pool, edition).await?);
    }
    let changes = changes(&pool, edition, &usable).await?;
    Ok(layer::books_with(&pool, edition, &changes).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::game_file;

    const ONE: &str = "<c><gears><gear><name>Rope</name><source>MINE</source></gear></gears></c>";

    #[tokio::test]
    async fn folders_are_checked_when_added_and_when_changed() {
        let dir = tempfile::tempdir().unwrap();
        let pool = game_file(dir.path()).await;
        let list = dir.path().join("list.json");
        let mine = dir.path().join("Mine");
        std::fs::create_dir(&mine).unwrap();
        std::fs::write(mine.join("custom_gear.xml"), ONE).unwrap();

        assert!(
            add(&list, &pool, Edition::SR5, &dir.path().join("no"))
                .await
                .is_err()
        );
        let all = add(&list, &pool, Edition::SR5, &mine).await.unwrap();
        assert_eq!((all.len(), all[0].report.applied), (1, 1));
        assert!(all[0].report.problems[0].contains("no book is called MINE"));

        let wanted = [all[0].data.clone()];
        let found = chosen(&list, Edition::SR5, &wanted).unwrap();
        assert!(found.notes.is_empty());
        let made = changes(&pool, Edition::SR5, &found.usable).await.unwrap();
        assert_eq!(made.len(), 1);
        // Another edition, or another computer.
        let none = chosen(&list, Edition::SR4, &wanted).unwrap();
        assert!(none.usable.is_empty() && none.notes[0].contains("isn't on this computer"));

        // A changed folder isn't used before it is checked.
        std::fs::write(mine.join("custom_gear.xml"), ONE.replace("Rope", "Net")).unwrap();
        assert!(folders(&found.usable).1[0].contains("have changed"));
        assert!(
            changes(&pool, Edition::SR5, &found.usable)
                .await
                .unwrap()
                .is_empty()
        );
        let all = add(&list, &pool, Edition::SR5, &mine).await.unwrap();
        assert_eq!(all.len(), 1);
        let found = chosen(&list, Edition::SR5, &wanted).unwrap();
        assert!(found.notes[0].contains("isn't the same"));
        assert_eq!(found.usable.len(), 1);
        std::fs::remove_dir_all(&mine).unwrap();
        assert!(folders(&found.usable).1[0].contains("can't be read"));
    }
}
