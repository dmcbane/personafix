//! Kits for new characters: those of the game data, and the player's own.

use personafix_core::say;
use std::path::Path;

use personafix_core::model::{character::CharacterDraft, edition::Edition, items::OwnedItem};
use personafix_data::packs::{self, Pack, PackOffer};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::get_game_pool;
use super::house_rules::{own_file, read_list, write_list};
use crate::error::AppError;
use crate::state::AppState;

const KITS: &str = "kits.json";

/// Things a character had, to give to others.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kit {
    pub name: String,
    pub edition: Edition,
    pub items: Vec<OwnedItem>,
}

pub fn save(path: &Path, kit: Kit) -> Result<(), AppError> {
    let name = kit.name.trim().to_string();
    let items = packs::belongings(&kit.items);
    if name.is_empty() {
        return Err(AppError::validation(say!("Give the kit a name")));
    }
    if items.is_empty() {
        return Err(AppError::validation(say!("Choose what is in the kit")));
    }
    let mut all: Vec<Kit> = read_list(path)?;
    all.retain(|k| k.edition != kit.edition || k.name != name);
    all.push(Kit { name, items, ..kit });
    all.sort_by_cached_key(|k| k.name.to_lowercase());
    write_list(path, &all)
}

pub fn delete(path: &Path, edition: Edition, name: &str) -> Result<(), AppError> {
    let mut all: Vec<Kit> = read_list(path)?;
    all.retain(|k| k.edition != edition || k.name != name);
    write_list(path, &all)
}

fn find(path: &Path, edition: Edition, name: &str) -> Result<Kit, AppError> {
    let all: Vec<Kit> = read_list(path)?;
    let mut all = all.into_iter();
    all.find(|k| k.edition == edition && k.name == name)
        .ok_or_else(|| AppError::validation(say!("There is no kit called {name}", name)))
}

#[derive(Debug, Serialize)]
pub struct Kits {
    /// Names of the player's own.
    pub own: Vec<String>,
    pub packs: Vec<Pack>,
}

#[tauri::command]
pub async fn list_kits(edition: Edition, state: State<'_, AppState>) -> Result<Kits, AppError> {
    let all: Vec<Kit> = read_list(&own_file(KITS)?)?;
    let own = all.into_iter().filter(|k| k.edition == edition);
    Ok(Kits {
        own: own.map(|k| k.name).collect(),
        packs: packs::list(&get_game_pool(&state).await?, edition).await?,
    })
}

/// The character with a kit: one of the game data by its id, with the martial
/// art chosen for it, or one of the player's by its name.
#[tauri::command]
pub async fn offer_kit(
    draft: CharacterDraft,
    pack: Option<String>,
    art: String,
    own: Option<String>,
    career: bool,
    state: State<'_, AppState>,
) -> Result<PackOffer, AppError> {
    let pool = get_game_pool(&state).await?;
    let mut new_id = || uuid::Uuid::new_v4().to_string();
    match (pack, own) {
        (Some(id), None) => Ok(packs::offer(&pool, &draft, &id, &art, &mut new_id).await?),
        (None, Some(name)) => {
            let kit = find(&own_file(KITS)?, draft.edition, &name)?;
            Ok(packs::offer_items(
                &pool,
                &draft,
                &kit.items,
                career,
                &mut new_id,
            ))
        }
        _ => Err(AppError::validation(say!("Choose one kit"))),
    }
}

#[tauri::command]
pub async fn save_kit(kit: Kit) -> Result<(), AppError> {
    save(&own_file(KITS)?, kit)
}

#[tauri::command]
pub async fn delete_kit(edition: Edition, name: String) -> Result<(), AppError> {
    delete(&own_file(KITS)?, edition, &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kits_are_kept_by_edition_and_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kits.json");
        let rope = OwnedItem {
            id: "1".to_string(),
            kind: "gear/gears".to_string(),
            name: "Rope".to_string(),
            ..Default::default()
        };
        let kit = |edition, name: &str, items: &[&OwnedItem]| Kit {
            name: name.to_string(),
            edition,
            items: items.iter().map(|i| (*i).clone()).collect(),
        };
        let spirit = OwnedItem {
            kind: "traditions/spirits".to_string(),
            ..rope.clone()
        };
        assert!(save(&path, kit(Edition::SR5, " ", &[&rope])).is_err());
        assert!(save(&path, kit(Edition::SR5, "Mine", &[&spirit])).is_err());
        save(&path, kit(Edition::SR5, "Mine", &[&rope])).unwrap();
        save(&path, kit(Edition::SR5, " Mine ", &[&rope, &rope])).unwrap();
        save(&path, kit(Edition::SR6, "Mine", &[&rope])).unwrap();
        assert_eq!(find(&path, Edition::SR5, "Mine").unwrap().items.len(), 2);
        delete(&path, Edition::SR5, "Mine").unwrap();
        assert!(find(&path, Edition::SR5, "Mine").is_err());
        assert!(find(&path, Edition::SR6, "Mine").is_ok());
    }
}
