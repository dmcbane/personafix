#[cfg(desktop)]
pub mod book_texts;
pub mod campaign;
pub mod character;
#[cfg(desktop)]
pub mod chummer_settings;
#[cfg(desktop)]
pub mod critters;
pub mod custom_data;
#[cfg(desktop)]
pub mod deletion;
pub mod details;
#[cfg(desktop)]
pub mod editor;
#[cfg(desktop)]
pub mod entries;
#[cfg(desktop)]
pub mod fight;
pub mod game_data;
pub mod house_rules;
#[cfg(desktop)]
pub mod import_export;
#[cfg(desktop)]
pub mod kits;
pub mod ledger;
#[cfg(desktop)]
pub mod life_modules;
#[cfg(desktop)]
pub mod magic;
pub mod metatypes;
#[cfg(desktop)]
pub mod own_data;
pub mod paths;
#[cfg(desktop)]
pub mod people;
#[cfg(desktop)]
pub mod plugin_data;
#[cfg(desktop)]
pub mod plugins;
#[cfg(desktop)]
pub mod sheets;
#[cfg(desktop)]
pub mod shop;
pub mod sr6;
#[cfg(desktop)]
pub mod surroundings;
#[cfg(desktop)]
pub mod tabletop;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(desktop)]
pub mod try_out;

use sqlx::SqlitePool;
use tauri::State;

use personafix_core::model::edition::{Edition, UnknownEdition};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, sr6::SR6Rules, traits::CharacterRules};

use crate::error::AppError;
use crate::state::{AppState, OpenCampaign};

// -- Helpers --

pub(crate) async fn get_pool(state: &State<'_, AppState>) -> Result<SqlitePool, AppError> {
    Ok(get_campaign(state).await?.pool)
}

/// With where its file is.
pub(crate) async fn get_campaign(state: &State<'_, AppState>) -> Result<OpenCampaign, AppError> {
    let guard = state.campaign.read().await;
    guard.clone().ok_or_else(|| AppError {
        said: None,
        kind: "no_campaign".to_string(),
        message: "No campaign is currently open".to_string(),
    })
}

fn rules_for_edition(edition: &Edition) -> Result<Box<dyn CharacterRules>, AppError> {
    match edition {
        Edition::SR4 => Ok(Box::new(SR4Rules)),
        Edition::SR5 => Ok(Box::new(SR5Rules)),
        Edition::SR6 => Ok(Box::new(SR6Rules)),
    }
}

/// Refuses what isn't there for SR6 yet. Without this it would get SR5's rules.
fn except_sr6(edition: Edition, what: &str) -> Result<(), AppError> {
    match edition {
        Edition::SR4 | Edition::SR5 => Ok(()),
        Edition::SR6 => Err(AppError::validation(format!(
            "{what}: not available for SR6 yet"
        ))),
    }
}

pub fn parse_edition(s: &str) -> Result<Edition, AppError> {
    s.parse()
        .map_err(|e: UnknownEdition| AppError::validation(e.to_string()))
}

fn no_game_data() -> AppError {
    AppError {
        said: None,
        kind: "no_game_data".to_string(),
        message: "Game data not loaded. Run the migration tool first.".to_string(),
    }
}

async fn get_game_pool(state: &State<'_, AppState>) -> Result<SqlitePool, AppError> {
    let guard = state.game_data_pool.read().await;
    guard.clone().ok_or_else(no_game_data)
}

/// For what isn't about one table's rules, such as files of other programs.
async fn original_data(state: &State<'_, AppState>) -> Result<SqlitePool, AppError> {
    state.original_data().await.ok_or_else(no_game_data)
}
#[cfg(test)]
mod sr6_walk;
