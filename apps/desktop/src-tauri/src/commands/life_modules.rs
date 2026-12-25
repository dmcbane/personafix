use std::collections::BTreeMap;

use serde::Serialize;
use sqlx::SqlitePool;
use tauri::State;

use personafix_core::engine::requirements::Facts;
use personafix_core::model::{character::CharacterDraft, life_modules::LifeModule};
use personafix_core::rules::life_modules;
use personafix_data::life_modules::{ModuleOffer, Stage, list, offer};

use super::metatypes::get_racial_limits_for;
use super::{get_game_pool, rules_for_edition};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct WithModules {
    pub draft: CharacterDraft,
    /// What didn't fit, worded for display.
    pub lost: Vec<String>,
}

pub async fn list_life_modules_db(
    pool: &SqlitePool,
    draft: &CharacterDraft,
) -> Result<Vec<Stage>, AppError> {
    let rules = rules_for_edition(&draft.edition)?;
    let essence = rules.essence(&draft.all_augmentations(), &draft.qualities);
    let facts = Facts::from_draft(draft, essence.as_f64());
    list(pool, &facts).await.map_err(game_data)
}

pub fn with_life_modules(
    mut draft: CharacterDraft,
    modules: Vec<LifeModule>,
) -> Result<WithModules, AppError> {
    let limits = match &draft.racial_limits {
        Some(limits) => limits.clone(),
        None => get_racial_limits_for(&draft.edition, &draft.metatype)?,
    };
    draft.purchases.life_modules = modules;
    let lost = life_modules::apply(&mut draft, &limits);
    Ok(WithModules { draft, lost })
}

fn game_data(error: personafix_data::DataError) -> AppError {
    AppError {
        kind: "game_data".to_string(),
        message: error.to_string(),
    }
}

#[tauri::command]
pub async fn list_life_modules(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<Vec<Stage>, AppError> {
    let pool = get_game_pool(&state).await?;
    list_life_modules_db(&pool, &draft).await
}

/// What a module would give with these answers.
#[tauri::command]
pub async fn offer_life_module(
    module: String,
    version: String,
    answers: BTreeMap<String, String>,
    state: State<'_, AppState>,
) -> Result<ModuleOffer, AppError> {
    let pool = get_game_pool(&state).await?;
    let id = uuid::Uuid::new_v4().to_string();
    offer(&pool, &module, &version, &answers, &id)
        .await
        .map_err(game_data)
}

/// The draft with these modules instead of those it has.
#[tauri::command]
pub fn set_life_modules(
    draft: CharacterDraft,
    modules: Vec<LifeModule>,
) -> Result<WithModules, AppError> {
    with_life_modules(draft, modules)
}
