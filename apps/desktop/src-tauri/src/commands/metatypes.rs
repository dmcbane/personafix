use sqlx::SqlitePool;
use tauri::State;

use personafix_core::model::{
    attributes::{Metatype, RacialLimits},
    build::BuildSettings,
    edition::Edition,
    house_rules::HouseRules,
};
use personafix_data::{
    build::{self, BuildPreset},
    metatypes::{self, MetatypeOption},
};

use super::house_rules::own_file;
use super::{custom_data, parse_edition, rules_for_edition};
use crate::error::AppError;
use crate::state::AppState;

/// Get racial attribute limits for a metatype in a given edition.
pub fn get_racial_limits_for(
    edition: &Edition,
    metatype: &Metatype,
) -> Result<RacialLimits, AppError> {
    let rules = rules_for_edition(edition)?;
    rules
        .racial_limits(metatype)
        .ok_or_else(|| AppError::validation(format!("No attribute limits known for {metatype}")))
}

const SR6_BOOKS: &str = "SR6 characters need game data made from your own books. \
                         See docs/parity/sr6-data.md";

/// Metatypes for a new character: everything in the loaded game data, or the built-in core
/// metatypes when none is loaded.
pub async fn list_metatypes_db(
    game_data: Option<&SqlitePool>,
    edition: Edition,
) -> Result<Vec<MetatypeOption>, AppError> {
    if let Some(pool) = game_data {
        return metatypes::list(pool, edition).await.map_err(|e| AppError {
            said: None,
            kind: "game_data".to_string(),
            message: format!("Can't read metatypes; rebuild the game data file: {e}"),
        });
    }
    if edition == Edition::SR6 {
        return Err(AppError::validation(SR6_BOOKS));
    }
    Metatype::CORE
        .iter()
        .map(|m| {
            Ok(MetatypeOption {
                limits: get_racial_limits_for(&edition, m)?,
                source: String::new(),
                page: String::new(),
                qualities: vec![],
            })
        })
        .collect()
}

#[tauri::command]
pub async fn list_metatypes(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<MetatypeOption>, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = state.game_data_pool.read().await.clone();
    list_metatypes_db(pool.as_ref(), edition).await
}

/// Ways to build a new character: the presets in the loaded game data, or the edition's standard
/// method when none is loaded.
pub async fn list_build_presets_db(
    game_data: Option<&SqlitePool>,
    edition: Edition,
) -> Result<Vec<BuildPreset>, AppError> {
    let Some(pool) = game_data else {
        if edition == Edition::SR6 {
            return Err(AppError::validation(SR6_BOOKS));
        }
        return Ok(vec![BuildPreset {
            settings: BuildSettings::standard(edition),
            ignored: vec![],
        }]);
    };
    let presets = build::presets(pool, edition).await.map_err(|e| AppError {
        said: None,
        kind: "game_data".to_string(),
        message: format!("Can't read build methods; rebuild the game data file: {e}"),
    })?;
    if edition == Edition::SR6 && presets.is_empty() {
        return Err(AppError::validation(SR6_BOOKS));
    }
    Ok(presets)
}

/// `house`: the table's own rules, which the lists follow already. None: each preset brings its
/// books and custom data.
#[tauri::command]
pub async fn list_build_presets(
    edition: String,
    house: Option<HouseRules>,
    state: State<'_, AppState>,
) -> Result<Vec<BuildPreset>, AppError> {
    let edition = parse_edition(&edition)?;
    let pool = match house {
        Some(_) => state.game_data_pool.read().await.clone(),
        None => state.original_data().await,
    };
    let mut presets = list_build_presets_db(pool.as_ref(), edition).await?;
    let known = own_file(custom_data::LIST)?;
    for preset in &mut presets {
        let data = &mut preset.settings.house.data;
        *data = custom_data::found(&known, edition, data)?;
    }
    Ok(presets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_racial_limits_sr4_human() {
        let limits = get_racial_limits_for(&Edition::SR4, &Metatype::Human).unwrap();
        assert_eq!(limits.body, (1, 6));
        assert_eq!(limits.edge, (2, 7));
    }

    #[test]
    fn test_get_racial_limits_sr5_ork() {
        let limits = get_racial_limits_for(&Edition::SR5, &Metatype::Ork).unwrap();
        assert_eq!(limits.body, (4, 9));
        assert_eq!(limits.strength, (3, 8));
    }

    #[tokio::test]
    async fn sr6_says_that_it_needs_the_books() {
        let empty = crate::commands::test_support::setup_test_db().await;
        for game in [None, Some(&empty)] {
            let refused = list_build_presets_db(game, Edition::SR6).await;
            assert!(refused.unwrap_err().message.contains("your own books"));
        }
        for edition in [Edition::SR4, Edition::SR5] {
            assert!(list_build_presets_db(Some(&empty), edition).await.is_ok());
        }
    }

    #[tokio::test]
    async fn core_metatypes_are_offered_without_game_data() {
        let options = list_metatypes_db(None, Edition::SR4).await.unwrap();
        assert_eq!(options.len(), 5);
        assert_eq!(options[1].limits.cost, 30);
    }
}
