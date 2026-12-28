use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use personafix_core::model::{edition::Edition, house_rules::HouseRules};
use personafix_data::layer::Layer;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock};

#[cfg(desktop)]
use crate::commands::plugins::Waiting;
use crate::commands::{custom_data, house_rules::own_file};
use crate::error::AppError;

/// Layers kept ready, so that going back and forth between characters is quick.
const KEPT: usize = 3;

struct Kept {
    edition: Edition,
    house: HouseRules,
    /// The content of the custom data in it.
    prints: Vec<String>,
    layer: Layer,
    in_view: bool,
}

/// What tells one game data file from another: where it is, how long, and from when.
pub type Print = (PathBuf, u64, Option<SystemTime>);

pub fn print_of(file: &Path) -> std::io::Result<Print> {
    let about = std::fs::metadata(file)?;
    Ok((file.to_path_buf(), about.len(), about.modified().ok()))
}

/// The game data file, and copies of it for tables with rules of their own.
#[derive(Default)]
pub struct GameData {
    original: Option<SqlitePool>,
    print: Option<Print>,
    /// Those used last come last.
    layers: Vec<Kept>,
}

/// The campaign in view, one SQLite file for each. Both are always replaced and read together, so that
/// one never goes with another file.
#[derive(Debug, Clone)]
pub struct OpenCampaign {
    pub pool: SqlitePool,
    pub path: PathBuf,
}

/// Application state managed by Tauri.
pub struct AppState {
    /// None when no campaign is open.
    pub campaign: RwLock<Option<OpenCampaign>>,
    /// The game data as the table in view uses it, see [`AppState::follow`].
    /// None until initialized via load_game_data.
    pub game_data_pool: Arc<RwLock<Option<SqlitePool>>>,
    game_data: Mutex<GameData>,
    /// What a plugin has proposed, until the player says yes or asks for something else.
    #[cfg(desktop)]
    pub proposed: Mutex<Option<Waiting>>,
    /// Why the last opened campaign isn't in the list of recent ones, until that is shown.
    pub recents_problem: Mutex<Option<AppError>>,
    /// What is being fetched from a hub.
    #[cfg(desktop)]
    pub reading: crate::hub::reading::Reading,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            campaign: RwLock::new(None),
            game_data_pool: Arc::new(RwLock::new(None)),
            game_data: Mutex::new(GameData::default()),
            #[cfg(desktop)]
            proposed: Mutex::new(None),
            recents_problem: Mutex::new(None),
            #[cfg(desktop)]
            reading: Default::default(),
        }
    }

    /// `print`: of the file, see [`print_of`]. The page asks for it whenever it is loaded. As long
    /// as it is the same file, what was made from it stays: others may be reading it just now.
    pub async fn set_game_data(&self, pool: SqlitePool, print: Print) {
        let mut data = self.game_data.lock().await;
        if let Some(original) = data.original.clone()
            && data.print.as_ref() == Some(&print)
        {
            for kept in &mut data.layers {
                kept.in_view = false;
            }
            *self.game_data_pool.write().await = Some(original);
            return;
        }
        let new = GameData {
            original: Some(pool.clone()),
            print: Some(print),
            layers: vec![],
        };
        for old in std::mem::replace(&mut *data, new).layers {
            old.layer.leave();
        }
        *self.game_data_pool.write().await = Some(pool);
    }

    /// The game data file as it is, whatever the table in view leaves out or adds.
    pub async fn original_data(&self) -> Option<SqlitePool> {
        self.game_data.lock().await.original.clone()
    }

    /// Where the game data was loaded from.
    pub async fn game_data_file(&self) -> Option<PathBuf> {
        let data = self.game_data.lock().await;
        data.print.as_ref().map(|(path, ..)| path.clone())
    }

    /// Uses the game data as these rules leave it from here on.
    pub async fn follow(
        &self,
        edition: Edition,
        house: &HouseRules,
    ) -> Result<Option<SqlitePool>, AppError> {
        let mut data = self.game_data.lock().await;
        let pool = Self::find(&mut data, edition, house).await?;
        if pool.is_some() {
            // The one just found is the last one.
            let last = data.layers.len().saturating_sub(1);
            for (i, kept) in data.layers.iter_mut().enumerate() {
                kept.in_view = i == last && house.changes_data();
            }
            *self.game_data_pool.write().await = pool.clone();
        }
        Ok(pool)
    }

    /// The game data as these rules leave it, for something that isn't the table in view.
    pub async fn data_for(
        &self,
        edition: Edition,
        house: &HouseRules,
    ) -> Result<Option<SqlitePool>, AppError> {
        Self::find(&mut *self.game_data.lock().await, edition, house).await
    }

    async fn find(
        data: &mut GameData,
        edition: Edition,
        house: &HouseRules,
    ) -> Result<Option<SqlitePool>, AppError> {
        let Some(original) = data.original.clone() else {
            return Ok(None);
        };
        let pool = if house.changes_data() {
            let usable =
                custom_data::chosen(&own_file(custom_data::LIST)?, edition, &house.data)?.usable;
            let prints: Vec<String> = usable.iter().map(|c| c.data.print.clone()).collect();
            let is =
                |k: &Kept| k.edition == edition && k.house.same_data(house) && k.prints == prints;
            let layer = match data.layers.iter().position(is) {
                Some(at) => data.layers.remove(at),
                None => {
                    let changes = custom_data::changes(&original, edition, &usable).await?;
                    Kept {
                        layer: Layer::new(&original, edition, &changes, house).await?,
                        house: house.clone(),
                        edition,
                        prints,
                        in_view: false,
                    }
                }
            };
            let pool = layer.layer.pool.clone();
            data.layers.push(layer);
            if data.layers.len() > KEPT {
                let oldest = data.layers.iter().position(|k| !k.in_view).unwrap_or(0);
                data.layers.remove(oldest).layer.leave();
            }
            pool
        } else {
            original
        };
        Ok(Some(pool))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_data::catalog;
    use std::time::Duration;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn the_lists_follow_the_rules_in_use() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro")).await;
        let state = AppState::new();
        let file = print_of(Path::new(path)).unwrap();
        state.set_game_data(pool.unwrap(), file.clone()).await;
        let count = async || {
            let pool = state.game_data_pool.read().await.clone().unwrap();
            let all = catalog::listed(&pool, Edition::SR5, "spells/spells").await;
            all.unwrap().len()
        };
        let all = count().await;
        let with = |books: &[&str]| HouseRules {
            books: Some(books.iter().map(|b| b.to_string()).collect()),
            ..Default::default()
        };
        state.follow(Edition::SR5, &with(&[])).await.unwrap();
        let core = count().await;
        assert!(core > 0 && core < all);
        for books in [&["SG"], &["RF"], &["CF"], &["R5"], &["SG"]] {
            state.follow(Edition::SR5, &with(books)).await.unwrap();
        }
        assert!(count().await > core);
        state.follow(Edition::SR5, &with(&[])).await.unwrap();
        assert_eq!(count().await, core);
        // Other tables' data can be asked for without changing the lists or closing them.
        for books in [&["RF"], &["CF"], &["R5"], &["SG"]] {
            let other = state.data_for(Edition::SR5, &with(books)).await.unwrap();
            assert!(!other.unwrap().is_closed());
        }
        assert_eq!(count().await, core);
        let none = HouseRules::default();
        state.follow(Edition::SR5, &none).await.unwrap();
        assert_eq!(count().await, all);

        // The page is loaded again while something still reads what these rules leave.
        let used = state.data_for(Edition::SR5, &with(&[])).await.unwrap();
        let used = used.unwrap();
        let url = format!("sqlite:{path}?mode=ro");
        let anew = || SqlitePool::connect(&url);
        let pool = anew().await.unwrap();
        state.set_game_data(pool, file.clone()).await;
        let mut readers = vec![];
        for _ in 0..4 {
            readers.push(used.acquire().await.unwrap());
        }
        drop(readers);
        // Another file is another matter.
        let other = (file.0, file.1 + 1, file.2);
        state.set_game_data(anew().await.unwrap(), other).await;
        let closed = tokio::time::timeout(Duration::from_secs(10), used.close_event());
        closed.await.unwrap();
    }
}
