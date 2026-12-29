//! Which file the game data comes from. The app remembers the one the player chose.

use std::path::{Path, PathBuf};

use personafix_core::model::said::Said;
use personafix_core::say;
use serde::Serialize;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tauri::State;

use super::house_rules::{own_file, read_list, write_list};
use super::paths::project_root;
use crate::error::AppError;
use crate::state::{AppState, print_of};

/// A list of one path, or of none.
const CHOSEN: &str = "game_data.json";
const NAME: &str = "game_data.db";

#[derive(Debug, Serialize)]
pub struct Loaded {
    pub told: Said,
    pub file: PathBuf,
    /// Why the app won't find this file by itself the next time. It is in use all the same.
    pub not_remembered: Option<AppError>,
}

fn problem(kind: &str, message: String) -> AppError {
    AppError {
        said: None,
        kind: kind.to_string(),
        message,
    }
}

/// The file chosen last. While it is gone, e.g. with a drive, the one in `root` if there is one.
fn find(chosen: &Path, root: &Path) -> Result<PathBuf, AppError> {
    let usual = root.join(NAME);
    let last = read_list::<PathBuf>(chosen)?.into_iter().next();
    let places = last.into_iter().chain([usual]).collect::<Vec<_>>();
    match places.iter().find(|p| p.exists()) {
        Some(found) => Ok(found.clone()),
        None => Err(not_found(&places)),
    }
}

fn not_found(places: &[PathBuf]) -> AppError {
    let places: Vec<_> = places.iter().map(|p| p.display().to_string()).collect();
    let message = format!("Game data file not found at: {}", places.join("\nor at: "));
    problem("file_not_found", message)
}

/// `path`: what the player chose, which is remembered once it has been loaded. None: see [`find`].
/// `chosen`: where it is remembered. A path that isn't absolute starts in `root`.
async fn load(
    state: &AppState,
    chosen: &Path,
    root: &Path,
    path: Option<&str>,
) -> Result<Loaded, AppError> {
    // As it was given, even if it is a link: the texts from the books are beside it.
    let file = match path {
        Some(path) => root.join(path),
        None => find(chosen, root)?,
    };
    if !file.exists() {
        return Err(not_found(&[file]));
    }
    let failed = |e: String| {
        let message = format!("Failed to open {}: {e}", file.display());
        problem("database", message)
    };
    let options = SqliteConnectOptions::new().filename(&file).read_only(true);
    let pool = SqlitePool::connect_with(options).await;
    let pool = pool.map_err(|e| failed(e.to_string()))?;
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM skills_data")
        .fetch_one(&pool)
        .await
        .map_err(|e| failed(format!("it doesn't look like game data: {e}")))?;
    let print = print_of(&file).map_err(|e| failed(e.to_string()))?;
    state.set_game_data(pool, print).await;

    let not_remembered = match path {
        Some(_) => write_list(chosen, &[&file]).err(),
        None => None,
    };
    Ok(Loaded {
        told: say!(
            "Loaded game data from {path} ({n} skills)",
            path = file.display().to_string(),
            n = count.0
        ),
        file,
        not_remembered,
    })
}

#[tauri::command]
pub async fn load_game_data(
    path: Option<String>,
    state: State<'_, AppState>,
) -> Result<Loaded, AppError> {
    let chosen = own_file(CHOSEN)?;
    load(&state, &chosen, &project_root(), path.as_deref()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Computer {
        folder: tempfile::TempDir,
        state: AppState,
    }

    impl Computer {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            std::fs::create_dir(folder.path().join("source")).unwrap();
            let state = AppState::new();
            Computer { folder, state }
        }

        fn at(&self, name: &str) -> PathBuf {
            self.folder.path().join(name)
        }

        async fn game_data(&self, name: &str) -> PathBuf {
            let file = self.at(name);
            let options = SqliteConnectOptions::new().filename(&file);
            let pool = SqlitePool::connect_with(options.create_if_missing(true)).await;
            let pool = pool.unwrap();
            personafix_data::MIGRATOR.run(&pool).await.unwrap();
            pool.close().await;
            file
        }

        async fn load(&self, path: Option<&Path>) -> Result<Loaded, AppError> {
            let (chosen, root) = (self.at("own/game_data.json"), self.at("source"));
            load(
                &self.state,
                &chosen,
                &root,
                path.map(|p| p.to_str().unwrap()),
            )
            .await
        }

        /// What the app loads by itself when it is started again.
        async fn started(&mut self) -> Result<PathBuf, AppError> {
            self.state = AppState::new();
            Ok(self.load(None).await?.file)
        }
    }

    #[tokio::test]
    async fn the_file_chosen_last_is_found_again() {
        let mut computer = Computer::new();
        let usual = computer.at("source/game_data.db");
        let missing = computer.started().await.unwrap_err().message;
        assert!(missing.contains(usual.to_str().unwrap()), "{missing}");
        assert_eq!(computer.game_data("source/game_data.db").await, usual);
        assert_eq!(computer.started().await.unwrap(), usual);

        // A name can have signs that mean something in an address.
        for name in ["a.db", "100% mine?#.db"] {
            let chosen = computer.game_data(name).await;
            let loaded = computer.load(Some(&chosen)).await.unwrap();
            assert!(loaded.not_remembered.is_none());
            assert_eq!(computer.started().await.unwrap(), chosen);
        }
    }

    #[tokio::test]
    async fn a_file_that_does_not_load_is_not_remembered() {
        let mut computer = Computer::new();
        let good = computer.game_data("good.db").await;
        computer.load(Some(&good)).await.unwrap();
        let bad = computer.at("bad.db");
        std::fs::write(&bad, "Not a database, but long enough to be read as one").unwrap();
        for path in [bad, computer.at("gone.db")] {
            assert!(computer.load(Some(&path)).await.is_err());
            assert_eq!(computer.state.game_data_file().await.unwrap(), good);
        }
        assert_eq!(computer.started().await.unwrap(), good);
    }

    #[tokio::test]
    async fn a_file_that_is_gone_for_a_while_stays_remembered() {
        let mut computer = Computer::new();
        let chosen = computer.game_data("drive.db").await;
        computer.load(Some(&chosen)).await.unwrap();
        let away = computer.at("away.db");
        std::fs::rename(&chosen, &away).unwrap();
        let missing = computer.started().await.unwrap_err().message;
        assert!(missing.contains(chosen.to_str().unwrap()), "{missing}");
        let usual = computer.game_data("source/game_data.db").await;
        assert_eq!(computer.started().await.unwrap(), usual);
        std::fs::rename(&away, &chosen).unwrap();
        assert_eq!(computer.started().await.unwrap(), chosen);
    }

    #[tokio::test]
    async fn a_damaged_note_is_reported_until_a_file_is_chosen() {
        let mut computer = Computer::new();
        let chosen = computer.game_data("a.db").await;
        std::fs::create_dir(computer.at("own")).unwrap();
        std::fs::write(computer.at("own/game_data.json"), "[\"/a").unwrap();
        let told = computer.started().await.unwrap_err().message;
        assert!(told.contains("game_data.json"), "{told}");
        computer.load(Some(&chosen)).await.unwrap();
        assert_eq!(computer.started().await.unwrap(), chosen);
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_remembered_is_used_all_the_same() {
        let computer = Computer::new();
        let chosen = computer.game_data("a.db").await;
        // Where the folder of the app's files should be.
        std::fs::write(computer.at("own"), "").unwrap();
        let loaded = computer.load(Some(&chosen)).await.unwrap();
        assert!(loaded.not_remembered.is_some());
        assert_eq!(computer.state.game_data_file().await.unwrap(), chosen);
    }
}
