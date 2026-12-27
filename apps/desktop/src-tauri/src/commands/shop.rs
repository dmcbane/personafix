use personafix_core::engine::allies::{self, Ally};
use personafix_core::model::{character::CharacterDraft, edition::Edition};
use personafix_data::ai::{self, ProgramOffer};
use personafix_data::alter::{self, Alteration};
use personafix_data::critter::{self, PowerOffer};
use personafix_data::drugs::{self, Lab};
use personafix_data::martial_arts::{self, MartialArts};
use personafix_data::shop::{self, Listing, Offer, Order, Trait};
use personafix_data::suites;
use personafix_data::vehicles::{self, MountOption};
use tauri::State;

use super::{except_sr6, get_game_pool};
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
    except_sr6(draft.edition, "Items")?;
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
    if [suites::SUITE, suites::BIO_SUITE].contains(&order.kind.as_str()) {
        return suites::offer(&pool, &draft, &order, &mut new_id)
            .await
            .map_err(AppError::from);
    }
    shop::offer(&pool, &draft, &order, holder.as_deref(), &mut new_id)
        .await
        .map_err(AppError::from)
}

/// What can be changed about an owned item, and what another rating or grade would cost.
#[tauri::command]
pub async fn alter_item(
    draft: CharacterDraft,
    item: String,
    rating: Option<u8>,
    grade: Option<String>,
    career: bool,
    state: State<'_, AppState>,
) -> Result<Alteration, AppError> {
    let pool = get_game_pool(&state).await?;
    alter::alter(&pool, &draft, &item, rating, grade.as_deref(), career)
        .await
        .map_err(AppError::from)
}

/// Powers of critters the character could take, with their price.
#[tauri::command]
pub async fn list_critter_powers(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<Vec<PowerOffer>, AppError> {
    let pool = get_game_pool(&state).await?;
    critter::offers(&pool, &draft).await.map_err(AppError::from)
}

/// Every power that spirits with these names have or could have.
#[tauri::command]
pub async fn list_spirit_powers(
    edition: Edition,
    spirits: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<String>, AppError> {
    let pool = get_game_pool(&state).await?;
    let powers = critter::spirit_powers(&pool, edition, &spirits).await;
    powers.map_err(AppError::from)
}

/// Karma for an ally spirit, or for what a ritual adds to one.
#[tauri::command]
pub fn price_ally(edition: Edition, before: Option<Ally>, ally: Ally) -> Result<i32, AppError> {
    allies::price(edition, before.as_ref(), &ally).map_err(AppError::validation)
}

/// Programs an A.I. can learn, with their price.
#[tauri::command]
pub async fn list_ai_programs(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<Vec<ProgramOffer>, AppError> {
    let pool = get_game_pool(&state).await?;
    ai::programs(&pool, &draft).await.map_err(AppError::from)
}

/// What drugs can be made of.
#[tauri::command]
pub async fn drug_lab(edition: Edition, state: State<'_, AppState>) -> Result<Lab, AppError> {
    except_sr6(edition, "Drugs")?;
    let pool = get_game_pool(&state).await?;
    drugs::lab(&pool, edition).await.map_err(AppError::from)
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
    except_sr6(edition, "Bonuses of traits")?;
    let pool = get_game_pool(&state).await?;
    let source = source.unwrap_or_default();
    shop::describe_from(&pool, edition, &kind, &name, &source)
        .await
        .map_err(AppError::from)
}
