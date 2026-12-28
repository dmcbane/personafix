use personafix_core::engine::{arts, may_take::Gate};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    magic::{AdeptPower, ComplexForm, FormOption, Spell},
};
use personafix_data::{
    DataError,
    catalog::{self, CatalogItem},
    choices::Pick,
    form_options,
    magic::{self, MentorChoice},
    shop, sr6_magic,
};
use serde::Serialize;
use sqlx::SqlitePool;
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

/// A metamagic, ritual or enchantment that belongs to an art.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArtLesson {
    pub kind: String,
    pub name: String,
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

/// What can be learned with an art now, one of which comes along with it. `career`: in play.
pub async fn art_lessons_db(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    art: &str,
    career: bool,
) -> Result<Vec<ArtLesson>, AppError> {
    let spells = magic::spells_allowed(pool, draft).await?;
    let mut out = vec![];
    for kind in [arts::METAMAGIC, arts::SPELL] {
        let gate = Gate::new(draft, kind, None, career);
        for CatalogItem { name, data, .. } in catalog::listed(pool, draft.edition, kind).await? {
            let known = match kind {
                arts::SPELL => draft.spells.iter().any(|s| s.name == name),
                _ => draft.items.iter().any(|i| i.kind == kind && i.name == name),
            };
            let allowed = kind != arts::SPELL || spells.as_ref().is_none_or(|s| s.contains(&name));
            if !known
                && allowed
                && arts::arts_of(&data).contains(&art)
                && gate.check(&data).blocked.is_empty()
            {
                out.push(ArtLesson {
                    kind: kind.to_string(),
                    name,
                });
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn art_lessons(
    draft: CharacterDraft,
    art: String,
    career: bool,
    state: State<'_, AppState>,
) -> Result<Vec<ArtLesson>, AppError> {
    art_lessons_db(&get_game_pool(&state).await?, &draft, &art, career).await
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Each art of the game data has something that a new initiate can learn with it, but for
    /// those whose lessons build on others.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_art_brings_something() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        let all = catalog::listed(&pool, Edition::SR5, arts::ART)
            .await
            .unwrap();
        assert!(all.len() > 10);
        for CatalogItem { name, .. } in all {
            let draft: CharacterDraft = serde_json::from_value(json!({
                "name": "Test", "edition": "SR5", "metatype": "Human",
                "magic_tradition": "Magician",
                "attributes": {
                    "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 5,
                    "logic": 4, "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
                    "magic": 6, "resonance": null,
                },
                "skills": [], "skill_groups": [], "qualities": [], "augmentations": [],
                "spells": [], "adept_powers": [], "complex_forms": [], "contacts": [],
                "weapons": [], "armor": [], "gear": [], "vehicles": [],
                "creation_points_spent": 0, "nuyen_spent": 0,
                "purchases": {"initiations": [{}]},
                "items": [{"id": "a", "kind": arts::ART, "name": name, "rating": 1, "data": {}}],
            }))
            .unwrap();
            assert_eq!(arts::open(&draft.as_base()), [name.as_str()]);
            let found = art_lessons_db(&pool, &draft, &name, true).await.unwrap();
            assert!(!found.is_empty(), "{name}");
        }
    }
}
