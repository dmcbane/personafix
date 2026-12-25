use personafix_core::model::{augmentations::AugmentationGrade, edition::Edition};
use personafix_data::shop::{self, Quote};
use tauri::State;

use super::get_game_pool;
use crate::error::AppError;
use crate::state::AppState;

/// What a catalogue item costs at this rating and grade.
#[tauri::command]
pub async fn quote_item(
    edition: Edition,
    kind: String,
    name: String,
    rating: u8,
    grade: Option<AugmentationGrade>,
    state: State<'_, AppState>,
) -> Result<Quote, AppError> {
    let pool = get_game_pool(&state).await?;
    shop::quote(&pool, edition, &kind, &name, rating, grade)
        .await
        .map_err(|e| AppError {
            kind: "game_data".to_string(),
            message: e.to_string(),
        })
}
