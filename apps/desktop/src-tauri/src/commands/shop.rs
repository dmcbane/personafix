use personafix_core::model::{edition::Edition, items::OwnedItem};
use personafix_data::{
    DataError,
    shop::{self, Listing, Offer, Order, Trait},
};
use tauri::State;

use super::get_game_pool;
use crate::error::AppError;
use crate::state::AppState;

fn game_data(e: DataError) -> AppError {
    AppError {
        kind: "game_data".to_string(),
        message: e.to_string(),
    }
}

/// Everything of a kind, such as "gear/gears", that can be bought.
#[tauri::command]
pub async fn list_items(
    edition: Edition,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Vec<Listing>, AppError> {
    let pool = get_game_pool(&state).await?;
    shop::list(&pool, edition, &kind).await.map_err(game_data)
}

/// An item as ordered, with its price. `holder` is the owned item it would go in.
#[tauri::command]
pub async fn offer_item(
    edition: Edition,
    order: Order,
    holder: Option<OwnedItem>,
    state: State<'_, AppState>,
) -> Result<Offer, AppError> {
    let pool = get_game_pool(&state).await?;
    let mut new_id = || uuid::Uuid::new_v4().to_string();
    shop::offer(&pool, edition, &order, holder.as_ref(), &mut new_id)
        .await
        .map_err(game_data)
}

/// A quality or power's game data, which its bonuses are read from.
#[tauri::command]
pub async fn describe_trait(
    edition: Edition,
    kind: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Trait, AppError> {
    let pool = get_game_pool(&state).await?;
    shop::describe(&pool, edition, &kind, &name)
        .await
        .map_err(game_data)
}
