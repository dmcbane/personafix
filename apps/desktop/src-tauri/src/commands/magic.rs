use personafix_core::model::{
    edition::Edition,
    magic::{AdeptPower, Spell},
};
use personafix_data::{
    DataError,
    choices::Pick,
    magic::{self, MentorChoice},
    shop,
};
use serde::Serialize;
use tauri::State;

use super::get_game_pool;
use crate::error::AppError;
use crate::state::AppState;

/// Something from the game data, ready for a character once the player has picked what it's for.
#[derive(Debug, Serialize)]
pub struct Learned<T> {
    pub learned: T,
    pub pick: Option<Pick>,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[tauri::command]
pub async fn new_spell(
    edition: Edition,
    name: String,
    state: State<'_, AppState>,
) -> Result<Learned<Spell>, AppError> {
    let pool = get_game_pool(&state).await?;
    let found = shop::describe(&pool, edition, "spells/spells", &name).await?;
    let learned = Spell::new(new_id(), found.data).map_err(DataError::Invalid)?;
    let pick = found.pick;
    Ok(Learned { learned, pick })
}

#[tauri::command]
pub async fn new_power(
    edition: Edition,
    name: String,
    state: State<'_, AppState>,
) -> Result<Learned<AdeptPower>, AppError> {
    let pool = get_game_pool(&state).await?;
    let found = shop::describe(&pool, edition, "powers/powers", &name).await?;
    let learned = AdeptPower::new(new_id(), found.data).map_err(DataError::Invalid)?;
    let pick = found.pick;
    Ok(Learned { learned, pick })
}

#[tauri::command]
pub async fn list_mentor_choices(
    edition: Edition,
    name: String,
    state: State<'_, AppState>,
) -> Result<Vec<MentorChoice>, AppError> {
    let pool = get_game_pool(&state).await?;
    let choices = magic::mentor_choices(&pool, edition, &name, &mut new_id).await?;
    Ok(choices)
}
