use tauri::State;

use personafix_core::engine::prices::worth::{self, Worth};
use personafix_core::model::{character::CharacterDraft, edition::Edition, items::OwnedItem};
use personafix_data::homes::{self, Home, Plan, Rent};
use personafix_data::people::{self, Band, Suggestions};

use super::get_game_pool;
use crate::{error::AppError, state::AppState};

/// Who to know, and what to say about them.
#[tauri::command]
pub async fn suggest_contacts(
    edition: Edition,
    state: State<'_, AppState>,
) -> Result<Suggestions, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(people::suggestions(&pool, edition).await?)
}

/// A lifestyle made of parts, worked out for this character.
#[tauri::command]
pub async fn plan_home(
    draft: CharacterDraft,
    plan: Plan,
    state: State<'_, AppState>,
) -> Result<Home, AppError> {
    let pool = get_game_pool(&state).await?;
    let mut home = homes::plan(&pool, &draft, plan).await?;
    let new_id = || uuid::Uuid::new_v4().to_string();
    if home.item.id.is_empty() {
        home.item.id = new_id();
    }
    for part in &mut home.item.children {
        part.id = new_id();
    }
    Ok(home)
}

/// The plan of a lifestyle the character has, to change it.
#[tauri::command]
pub async fn open_home(
    edition: Edition,
    item: OwnedItem,
    state: State<'_, AppState>,
) -> Result<Plan, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(homes::plan_of(&pool, edition, &item).await?)
}

/// What the character's lifestyles cost to keep.
#[tauri::command]
pub fn list_rents(draft: CharacterDraft) -> Result<Vec<Rent>, AppError> {
    Ok(homes::rents(&draft)?)
}

/// The list price of something owned, for whoever sells it.
#[tauri::command]
pub fn value_item(item: OwnedItem, edition: Edition) -> Result<Worth, AppError> {
    worth::of(&item, edition).map_err(AppError::validation)
}

/// What reputation and heat do at each height.
#[tauri::command]
pub async fn list_bands(
    edition: Edition,
    state: State<'_, AppState>,
) -> Result<Vec<Band>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(people::bands(&pool, edition).await?)
}
