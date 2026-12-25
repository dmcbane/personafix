pub mod campaign;
pub mod character;
pub mod game_data;
pub mod import_export;
pub mod ledger;
pub mod life_modules;
pub mod magic;
pub mod metatypes;
pub mod paths;
pub mod shop;
#[cfg(test)]
mod test_support;

use sqlx::SqlitePool;
use tauri::State;

use personafix_core::model::edition::{Edition, UnknownEdition};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};

use crate::error::AppError;
use crate::state::AppState;

// -- Helpers --

async fn get_pool(state: &State<'_, AppState>) -> Result<SqlitePool, AppError> {
    let guard = state.campaign_pool.read().await;
    guard.clone().ok_or_else(|| AppError {
        kind: "no_campaign".to_string(),
        message: "No campaign is currently open".to_string(),
    })
}

fn rules_for_edition(edition: &Edition) -> Result<Box<dyn CharacterRules>, AppError> {
    match edition {
        Edition::SR4 => Ok(Box::new(SR4Rules)),
        Edition::SR5 => Ok(Box::new(SR5Rules)),
        Edition::SR6 => Err(AppError::validation(
            "SR6 characters are not supported yet".to_string(),
        )),
    }
}

pub fn parse_edition(s: &str) -> Result<Edition, AppError> {
    s.parse()
        .map_err(|e: UnknownEdition| AppError::validation(e.to_string()))
}

async fn get_game_pool(state: &State<'_, AppState>) -> Result<SqlitePool, AppError> {
    let guard = state.game_data_pool.read().await;
    guard.clone().ok_or_else(|| AppError {
        kind: "no_game_data".to_string(),
        message: "Game data not loaded. Run the migration tool first.".to_string(),
    })
}
