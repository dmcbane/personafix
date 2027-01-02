pub mod book_pdfs;
pub mod book_texts;
pub mod campaign;
pub mod character;
pub mod chummer_settings;
pub mod critters;
pub mod custom_data;
pub mod deletion;
pub mod details;
pub mod editor;
pub mod entries;
pub mod fight;
pub mod fonts;
pub mod game_data;
pub mod game_file;
pub mod game_master_only;
pub mod house_rules;
pub mod import_export;
pub mod kits;
pub mod ledger;
pub mod life_modules;
pub mod magic;
pub mod metatypes;
pub mod own_data;
pub mod paths;
pub mod people;
pub mod player_package;
pub mod plugin_data;
pub mod plugins;
pub mod sheets;
pub mod shop;
pub mod sr6;
pub mod surroundings;
pub mod tabletop;
#[cfg(test)]
pub(crate) mod test_support;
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
