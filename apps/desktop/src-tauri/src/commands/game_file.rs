//! Which file the game data comes from. The app remembers the one the player chose last, and the one
//! that each campaign uses.

use std::path::{Path, PathBuf};

use personafix_core::model::said::Said;
use personafix_core::say;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tauri::State;

use super::house_rules::{own_file, read_list, write_list};
use super::paths::project_root;
use crate::error::AppError;
use crate::state::{AppState, Print, print_of};

/// A list of one path, or of none: the file chosen last.
const CHOSEN: &str = "game_data.json";
const CAMPAIGNS: &str = "campaign_game_data.json";
const NAME: &str = "game_data.db";

#[derive(Debug, Serialize)]
pub struct Loaded {
    pub told: Said,
    pub file: PathBuf,
    /// The campaign's own file, if it isn't there and another one is used.
    pub missing: Option<PathBuf>,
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

/// What a campaign uses on this computer. It isn't in the campaign's file, which can be sent to others.
#[derive(Debug, Serialize, Deserialize)]
struct Uses {
    /// The campaign's id.
    campaign: String,
    file: PathBuf,
}

/// Where files are looked for.
pub(super) struct Places {
    chosen: PathBuf,
    campaigns: PathBuf,
    /// The folder with the source.
    root: PathBuf,
}

impl Places {
    pub(super) fn here() -> Result<Self, AppError> {
        Ok(Places {
            chosen: own_file(CHOSEN)?,
            campaigns: own_file(CAMPAIGNS)?,
            root: project_root(),
        })
    }

    #[cfg(test)]
    pub(super) fn at(folder: &Path) -> Self {
        Places {
            chosen: folder.join("own").join(CHOSEN),
            campaigns: folder.join("own").join(CAMPAIGNS),
            root: folder.join("source"),
        }
    }

    fn of(&self, campaign: &str) -> Result<Option<PathBuf>, AppError> {
        let all: Vec<Uses> = read_list(&self.campaigns)?;
        Ok(all
            .into_iter()
            .find(|u| u.campaign == campaign)
            .map(|u| u.file))
    }

    /// The file for everything that has none of its own: the one chosen last, and while that is
    /// gone, e.g. with a drive, the one in the source folder.
    fn usual(&self) -> Result<Vec<PathBuf>, AppError> {
        let last = read_list::<PathBuf>(&self.chosen)?.into_iter().next();
        Ok(last.into_iter().chain([self.root.join(NAME)]).collect())
    }

    pub(super) fn has_usual(&self) -> Result<bool, AppError> {
        Ok(self.usual()?.iter().any(|p| p.exists()))
    }

    pub(super) fn choose(&self, file: &Path) -> Result<(), AppError> {
        write_list(&self.chosen, &[file])
    }

    pub(super) fn choose_for(&self, campaign: &str, file: &Path) -> Result<(), AppError> {
        let mut all: Vec<Uses> = read_list(&self.campaigns)?;
        all.retain(|u| u.campaign != campaign);
        all.push(Uses {
            campaign: campaign.to_string(),
            file: file.to_path_buf(),
        });
        write_list(&self.campaigns, &all)
    }
}

fn not_found(places: &[PathBuf]) -> AppError {
    let places: Vec<_> = places.iter().map(|p| p.display().to_string()).collect();
    let message = format!("Game data file not found at: {}", places.join("\nor at: "));
    problem("file_not_found", message)
}

/// Opens it if it is game data. It can come from anybody, so nothing in it may use functions that
/// reach beyond it.
pub(super) async fn open(file: &Path) -> Result<(SqlitePool, Print, i64), AppError> {
    let failed = |e: String| {
        let message = format!("Failed to open {}: {e}", file.display());
        problem("database", message)
    };
    let options = SqliteConnectOptions::new()
        .filename(file)
        .read_only(true)
        .pragma("trusted_schema", "OFF");
    let pool = SqlitePool::connect_with(options).await;
    let pool = pool.map_err(|e| failed(e.to_string()))?;
    let looked = async {
        let (skills,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM skills_data")
            .fetch_one(&pool)
            .await
            .map_err(|e| failed(format!("it doesn't look like game data: {e}")))?;
        let print = print_of(file).map_err(|e| failed(e.to_string()))?;
        Ok((print, skills))
    }
    .await;
    match looked {
        Ok((print, skills)) => Ok((pool, print, skills)),
        Err(e) => {
            // Windows doesn't delete a file that is open.
            pool.close().await;
            Err(e)
        }
    }
}

/// `path`: what the player chose, which is remembered once it has been loaded. None: the campaign's
/// own file, or else the usual one, which is the campaign's from then on. A path that isn't absolute
/// starts in the source folder.
async fn load(
    state: &AppState,
    places: &Places,
    campaign: Option<&str>,
    path: Option<&str>,
) -> Result<Loaded, AppError> {
    let mut missing = None;
    let mut first = false;
    // As it was given, even if it is a link: the texts from the books are beside it.
    let file = match path {
        Some(path) => places.root.join(path),
        None => {
            let own = campaign.map(|c| places.of(c)).transpose()?.flatten();
            first = own.is_none();
            let all: Vec<_> = own.iter().cloned().chain(places.usual()?).collect();
            let found = all.iter().find(|p| p.exists());
            let found = found.ok_or_else(|| not_found(&all))?;
            missing = own.filter(|own| own != found);
            found.clone()
        }
    };
    if !file.exists() {
        return Err(not_found(&[file]));
    }
    let (pool, print, skills) = open(&file).await?;
    state.set_game_data(pool, print).await;

    let remember = || {
        if path.is_some() {
            places.choose(&file)?;
        }
        match campaign {
            Some(campaign) if path.is_some() || first => places.choose_for(campaign, &file),
            _ => Ok(()),
        }
    };
    Ok(Loaded {
        told: say!(
            "Loaded game data from {path} ({n} skills)",
            path = file.display().to_string(),
            n = skills
        ),
        not_remembered: remember().err(),
        missing,
        file,
    })
}

/// `campaign`: the id of the one in view.
#[tauri::command]
pub async fn load_game_data(
    path: Option<String>,
    campaign: Option<String>,
    state: State<'_, AppState>,
) -> Result<Loaded, AppError> {
    let places = Places::here()?;
    load(&state, &places, campaign.as_deref(), path.as_deref()).await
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
            // By its parts, as Windows separates them with another sign.
            self.folder
                .path()
                .join(name.split('/').collect::<PathBuf>())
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
            self.load_in(None, path).await
        }

        async fn load_in(
            &self,
            campaign: Option<&str>,
            path: Option<&Path>,
        ) -> Result<Loaded, AppError> {
            let places = Places::at(self.folder.path());
            let path = path.map(|p| p.to_str().unwrap());
            load(&self.state, &places, campaign, path).await
        }

        /// What the app loads by itself when it is started again.
        async fn started(&mut self) -> Result<PathBuf, AppError> {
            self.state = AppState::new();
            Ok(self.load(None).await?.file)
        }
    }

    /// Windows moves no file that is open, and one is closed a moment after nobody uses it any more.
    async fn moved(from: &Path, to: &Path) {
        for _ in 0..100 {
            if std::fs::rename(from, to).is_ok() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        std::fs::rename(from, to).unwrap();
    }

    /// Or what is no game data couldn't be deleted on Windows.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_file_that_is_refused_is_closed() {
        let computer = Computer::new();
        let half = computer.game_data("half.db").await;
        let all = std::fs::read(&half).unwrap();
        std::fs::write(&half, &all[..all.len() / 2]).unwrap();
        let other = computer.at("other.db");
        let options = SqliteConnectOptions::new().filename(&other);
        let pool = SqlitePool::connect_with(options.create_if_missing(true)).await;
        let pool = pool.unwrap();
        sqlx::query("CREATE TABLE a (b)")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        for file in [half, other] {
            assert!(open(&file).await.is_err());
            let all = std::fs::read_dir("/proc/self/fd").unwrap();
            let mut all = all.filter_map(|f| std::fs::read_link(f.ok()?.path()).ok());
            assert!(!all.any(|f| f == file), "{} is open", file.display());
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
        let odd = match cfg!(windows) {
            true => "100% mine%3F#.db",
            false => "100% mine?#.db",
        };
        for name in ["a.db", odd] {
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
        computer.state = AppState::new();
        moved(&chosen, &away).await;
        let missing = computer.started().await.unwrap_err().message;
        assert!(missing.contains(chosen.to_str().unwrap()), "{missing}");
        let usual = computer.game_data("source/game_data.db").await;
        assert_eq!(computer.started().await.unwrap(), usual);
        moved(&away, &chosen).await;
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

    #[tokio::test]
    async fn each_campaign_has_its_own_file() {
        let computer = Computer::new();
        let (a, b) = (
            computer.game_data("a.db").await,
            computer.game_data("b.db").await,
        );
        let opened = async |campaign| computer.load_in(Some(campaign), None).await.unwrap();
        computer.load_in(Some("one"), Some(&a)).await.unwrap();
        // One that has none yet keeps what it gets first, whatever is chosen elsewhere later.
        assert_eq!(opened("two").await.file, a);
        computer.load_in(Some("three"), Some(&b)).await.unwrap();
        for (campaign, file) in [("one", &a), ("two", &a), ("three", &b), ("four", &b)] {
            let loaded = opened(campaign).await;
            assert_eq!((&loaded.file, loaded.missing), (file, None), "{campaign}");
        }
        assert_eq!(computer.load(None).await.unwrap().file, b);

        // While it is gone another one is used, and the player hears of it.
        let away = computer.at("away.db");
        moved(&a, &away).await;
        let loaded = opened("one").await;
        assert_eq!((loaded.file, loaded.missing), (b, Some(a.clone())));
        moved(&away, &a).await;
        assert_eq!(opened("one").await.file, a);
    }
}
