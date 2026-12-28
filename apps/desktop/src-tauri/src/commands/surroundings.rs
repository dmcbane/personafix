//! What the game master says about the place where everybody is.

use personafix_core::model::{
    edition::Edition,
    house_rules::HouseRules,
    surroundings::{SightRow, Surroundings},
};
use personafix_data::surroundings;
use sqlx::SqlitePool;
use tauri::State;

use super::{get_pool, house_rules::game_for};
use crate::error::AppError;
use crate::state::AppState;

fn odd(error: serde_json::Error) -> AppError {
    AppError {
        said: None,
        kind: "surroundings".to_string(),
        message: error.to_string(),
    }
}

pub async fn get_surroundings_db(
    pool: &SqlitePool,
    campaign: &str,
) -> Result<Option<Surroundings>, AppError> {
    let kept: Option<String> =
        sqlx::query_scalar("SELECT surroundings_json FROM surroundings WHERE campaign_id = ?")
            .bind(campaign)
            .fetch_optional(pool)
            .await?;
    kept.map(|json| serde_json::from_str(&json).map_err(odd))
        .transpose()
}

/// None: nothing is special any more.
pub async fn save_surroundings_db(
    pool: &SqlitePool,
    campaign: &str,
    now: Option<&Surroundings>,
) -> Result<(), AppError> {
    let Some(now) = now else {
        sqlx::query("DELETE FROM surroundings WHERE campaign_id = ?")
            .bind(campaign)
            .execute(pool)
            .await?;
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO surroundings (campaign_id, surroundings_json) VALUES (?, ?) \
         ON CONFLICT (campaign_id) DO UPDATE SET surroundings_json = excluded.surroundings_json",
    )
    .bind(campaign)
    .bind(serde_json::to_string(now).map_err(odd)?)
    .execute(pool)
    .await?;
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Place {
    pub now: Option<Surroundings>,
    /// The table on sight. Empty: the game data has none.
    pub sight: Vec<SightRow>,
}

#[tauri::command]
pub async fn get_surroundings(
    campaign_id: String,
    edition: Edition,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<Place, AppError> {
    let now = get_surroundings_db(&get_pool(&state).await?, &campaign_id).await?;
    let sight = match game_for(&state, edition, &house).await? {
        Some(game) => surroundings::sight(&game, edition).await?,
        None => Vec::new(),
    };
    Ok(Place { now, sight })
}

#[tauri::command]
pub async fn save_surroundings(
    campaign_id: String,
    now: Option<Surroundings>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    save_surroundings_db(&get_pool(&state).await?, &campaign_id, now.as_ref()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::test_support::setup_test_db;

    #[tokio::test]
    async fn each_campaign_has_its_own_until_they_are_taken_away() {
        let pool = setup_test_db().await;
        for id in ["a", "b"] {
            create_campaign_db(&pool, id, "Pond", "SR5").await.unwrap();
        }
        let mut now = Surroundings {
            noise: 3,
            ..Default::default()
        };
        now.people.insert("x".to_string(), Default::default());
        for noise in [3, 4] {
            now.noise = noise;
            save_surroundings_db(&pool, "a", Some(&now)).await.unwrap();
        }
        assert_eq!(get_surroundings_db(&pool, "a").await.unwrap(), Some(now));
        assert_eq!(get_surroundings_db(&pool, "b").await.unwrap(), None);
        save_surroundings_db(&pool, "a", None).await.unwrap();
        assert_eq!(get_surroundings_db(&pool, "a").await.unwrap(), None);
    }
}
