use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    magic::{AdeptPower, ComplexForm, FormOption, Spell},
};
use personafix_data::{
    DataError,
    choices::Pick,
    form_options,
    magic::{self, MentorChoice},
    shop, sr6_magic,
};
use serde::Serialize;
use tauri::State;

use super::{except_sr6, get_game_pool};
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
    if edition == Edition::SR6 {
        let learned = sr6_magic::spell(&pool, &name, new_id()).await?;
        return Ok(Learned {
            learned,
            pick: None,
        });
    }
    let found = shop::describe(&pool, edition, "spells/spells", &name).await?;
    let learned = Spell::new(new_id(), found.data).map_err(DataError::Invalid)?;
    let pick = found.pick;
    Ok(Learned { learned, pick })
}

/// Names of the spells the character can learn. None: every one.
#[tauri::command]
pub async fn list_spells_allowed(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<Option<Vec<String>>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(magic::spells_allowed(&pool, &draft).await?)
}

#[tauri::command]
pub async fn new_power(
    edition: Edition,
    name: String,
    state: State<'_, AppState>,
) -> Result<Learned<AdeptPower>, AppError> {
    let pool = get_game_pool(&state).await?;
    if edition == Edition::SR6 {
        let (learned, pick) = sr6_magic::power(&pool, &name, new_id()).await?;
        return Ok(Learned { learned, pick });
    }
    let found = shop::describe(&pool, edition, "powers/powers", &name).await?;
    let learned = AdeptPower::new(new_id(), found.data).map_err(DataError::Invalid)?;
    let pick = found.pick;
    Ok(Learned { learned, pick })
}

#[tauri::command]
pub async fn new_complex_form(
    edition: Edition,
    name: String,
    state: State<'_, AppState>,
) -> Result<Learned<ComplexForm>, AppError> {
    except_sr6(edition, "Magic and Resonance")?;
    let pool = get_game_pool(&state).await?;
    let kind = match edition {
        Edition::SR4 => "programs/programs",
        Edition::SR5 | Edition::SR6 => "complexforms/complexforms",
    };
    let found = shop::describe(&pool, edition, kind, &name).await?;
    let learned = ComplexForm::new(new_id(), found.data).map_err(DataError::Invalid)?;
    let pick = found.pick;
    Ok(Learned { learned, pick })
}

/// What can be built into an SR4 complex form of a category.
#[tauri::command]
pub async fn list_form_options(
    category: String,
    state: State<'_, AppState>,
) -> Result<Vec<FormOption>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(form_options::list(&pool, &category).await?)
}

/// `kind` is that of mentor spirits or of paragons.
#[tauri::command]
pub async fn list_mentor_choices(
    edition: Edition,
    kind: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<Vec<MentorChoice>, AppError> {
    except_sr6(edition, "Magic and Resonance")?;
    let pool = get_game_pool(&state).await?;
    let choices = magic::mentor_choices(&pool, edition, &kind, &name, &mut new_id).await?;
    Ok(choices)
}
