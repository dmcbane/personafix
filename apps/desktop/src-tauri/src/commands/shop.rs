use personafix_core::model::{character::CharacterDraft, edition::Edition};
use personafix_data::martial_arts::{self, MartialArts};
use personafix_data::shop::{self, Listing, Offer, Order, Trait};
use personafix_data::vehicles::{self, MountOption};
use tauri::State;

use super::get_game_pool;
use crate::error::AppError;
use crate::state::AppState;

/// Everything of a kind, such as "gear/gears", that can be bought.
#[tauri::command]
pub async fn list_items(
    edition: Edition,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Vec<Listing>, AppError> {
    let pool = get_game_pool(&state).await?;
    shop::list(&pool, edition, &kind)
        .await
        .map_err(AppError::from)
}

/// Everything of a kind that can go in the item with the id `holder`.
#[tauri::command]
pub async fn list_parts(
    draft: CharacterDraft,
    kind: String,
    holder: String,
    state: State<'_, AppState>,
) -> Result<Vec<Listing>, AppError> {
    let pool = get_game_pool(&state).await?;
    vehicles::list_parts(&pool, &draft, &kind, &holder)
        .await
        .map_err(AppError::from)
}

/// What a weapon mount of one size can be made of, in the vehicle with the id `holder`.
#[tauri::command]
pub async fn mount_options(
    draft: CharacterDraft,
    size: String,
    holder: String,
    state: State<'_, AppState>,
) -> Result<Vec<MountOption>, AppError> {
    let pool = get_game_pool(&state).await?;
    vehicles::mount_options(&pool, &draft, &size, Some(&holder))
        .await
        .map_err(AppError::from)
}

/// An item as ordered, and what it would add to this character's costs. `holder` is the id of the
/// item it would go in.
#[tauri::command]
pub async fn offer_item(
    draft: CharacterDraft,
    order: Order,
    holder: Option<String>,
    state: State<'_, AppState>,
) -> Result<Offer, AppError> {
    let pool = get_game_pool(&state).await?;
    let mut new_id = || uuid::Uuid::new_v4().to_string();
    shop::offer(&pool, &draft, &order, holder.as_deref(), &mut new_id)
        .await
        .map_err(AppError::from)
}

/// Every martial art with what it teaches, and SR4's maneuvers.
#[tauri::command]
pub async fn list_martial_arts(
    edition: Edition,
    state: State<'_, AppState>,
) -> Result<MartialArts, AppError> {
    let pool = get_game_pool(&state).await?;
    martial_arts::list(&pool, edition)
        .await
        .map_err(AppError::from)
}

/// A quality or power's game data, which its bonuses are read from.
#[tauri::command]
pub async fn describe_trait(
    edition: Edition,
    kind: String,
    name: String,
    source: Option<String>,
    state: State<'_, AppState>,
) -> Result<Trait, AppError> {
    let pool = get_game_pool(&state).await?;
    let source = source.unwrap_or_default();
    shop::describe_from(&pool, edition, &kind, &name, &source)
        .await
        .map_err(AppError::from)
}
