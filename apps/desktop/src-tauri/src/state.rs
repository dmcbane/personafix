use std::path::PathBuf;
use std::sync::Arc;

use personafix_core::model::{edition::Edition, house_rules::HouseRules};
use personafix_data::layer::Layer;
use sqlx::SqlitePool;
use tokio::sync::{Mutex, RwLock};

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
}

/// The game data file, and copies of it for tables with rules of their own.
#[derive(Default)]
pub struct GameData {
    original: Option<SqlitePool>,
    /// Those used last come last.
    layers: Vec<Kept>,
}

/// Application state managed by Tauri.
pub struct AppState {
    /// The currently open campaign database (one SQLite file per campaign).
    /// None when no campaign is open.
    pub campaign_pool: Arc<RwLock<Option<SqlitePool>>>,
    /// Path to the currently open campaign file.
    pub campaign_path: Arc<RwLock<Option<PathBuf>>>,
    /// The game data as the table in view uses it, see [`AppState::follow`].
    /// None until initialized via load_game_data.
    pub game_data_pool: Arc<RwLock<Option<SqlitePool>>>,
    game_data: Mutex<GameData>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            campaign_pool: Arc::new(RwLock::new(None)),
            campaign_path: Arc::new(RwLock::new(None)),
            game_data_pool: Arc::new(RwLock::new(None)),
            game_data: Mutex::new(GameData::default()),
        }
    }

    pub async fn set_game_data(&self, pool: SqlitePool) {
        let mut data = self.game_data.lock().await;
        *data = GameData {
            original: Some(pool.clone()),
            layers: vec![],
        };
        *self.game_data_pool.write().await = Some(pool);
    }

    /// The game data file as it is, whatever the table in view leaves out or adds.
    pub async fn original_data(&self) -> Option<SqlitePool> {
        self.game_data.lock().await.original.clone()
    }

    /// Uses the game data as these rules leave it from here on.
    pub async fn follow(
        &self,
        edition: Edition,
        house: &HouseRules,
    ) -> Result<Option<SqlitePool>, AppError> {
        let mut data = self.game_data.lock().await;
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
                    }
                }
            };
            let pool = layer.layer.pool.clone();
            data.layers.push(layer);
            if data.layers.len() > KEPT {
                let old = data.layers.remove(0).layer;
                // Windows can't delete a file that is open.
                tokio::spawn(async move { old.pool.close().await });
            }
            pool
        } else {
            original
        };
        *self.game_data_pool.write().await = Some(pool.clone());
        Ok(Some(pool))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_data::catalog;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn the_lists_follow_the_rules_in_use() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro")).await;
        let state = AppState::new();
        state.set_game_data(pool.unwrap()).await;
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
        let none = HouseRules::default();
        state.follow(Edition::SR5, &none).await.unwrap();
        assert_eq!(count().await, all);
    }
}
