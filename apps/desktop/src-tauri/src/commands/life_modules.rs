use std::collections::BTreeMap;

use serde::Serialize;
use sqlx::SqlitePool;
use tauri::State;

use personafix_core::engine::requirements::Facts;
use personafix_core::model::{character::CharacterDraft, life_modules::LifeModule};
use personafix_core::rules::life_modules;
use personafix_data::life_modules::{ModuleOffer, Stage, list, offer};

use super::metatypes::get_racial_limits_for;
use super::{except_sr6, get_game_pool};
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
    except_sr6(draft.edition, "Life modules")?;
    let essence = draft.essence().essence;
    let facts = Facts::from_draft(draft, essence.as_f64());
    list(pool, &facts).await.map_err(AppError::from)
}

pub fn with_life_modules(
    mut draft: CharacterDraft,
    modules: Vec<LifeModule>,
) -> Result<WithModules, AppError> {
    except_sr6(draft.edition, "Life modules")?;
    let limits = match &draft.racial_limits {
        Some(limits) => limits.clone(),
        None => get_racial_limits_for(&draft.edition, &draft.metatype)?,
    };
    draft.purchases.life_modules = modules;
    let lost = life_modules::apply(&mut draft, &limits);
    let lost = lost.into_iter().map(String::from).collect();
    Ok(WithModules { draft, lost })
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
        .map_err(AppError::from)
}

/// The draft with these modules instead of those it has.
#[tauri::command]
pub fn set_life_modules(
    draft: CharacterDraft,
    modules: Vec<LifeModule>,
) -> Result<WithModules, AppError> {
    with_life_modules(draft, modules)
}
