//! The fight that the game master runs in a campaign, see [`Fight`].

use personafix_core::model::fight::Fight;
use personafix_core::say;
use sqlx::SqlitePool;
use tauri::State;

use super::get_pool;
use crate::error::AppError;
use crate::state::AppState;

/// More would make every click slow.
const MOST: usize = 200;

/// None: there is none.
pub async fn get_fight_db(pool: &SqlitePool, campaign: &str) -> Result<Option<Fight>, AppError> {
    let json: Option<String> =
        sqlx::query_scalar("SELECT fight_json FROM fights WHERE campaign_id = ?")
            .bind(campaign)
            .fetch_optional(pool)
            .await?;
    let read = |json: String| {
        serde_json::from_str(&json).map_err(|e| AppError {
            said: None,
            kind: "fight".to_string(),
            message: format!("The fight of this campaign can't be read: {e}"),
        })
    };
    json.map(read).transpose()
}

/// None ends it.
pub async fn save_fight_db(
    pool: &SqlitePool,
    campaign: &str,
    fight: Option<&Fight>,
) -> Result<(), AppError> {
    let Some(fight) = fight else {
        sqlx::query("DELETE FROM fights WHERE campaign_id = ?")
            .bind(campaign)
            .execute(pool)
            .await?;
        return Ok(());
    };
    if fight.fighters.len() > MOST {
        return Err(AppError::validation(say!(
            "A fight has room for {n}",
            n = MOST
        )));
    }
    let json = serde_json::to_string(fight).map_err(|e| AppError {
        said: None,
        kind: "fight".to_string(),
        message: e.to_string(),
    })?;
    sqlx::query(
        "INSERT INTO fights (campaign_id, fight_json) VALUES (?, ?) \
         ON CONFLICT (campaign_id) DO UPDATE SET fight_json = excluded.fight_json",
    )
    .bind(campaign)
    .bind(json)
    .execute(pool)
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn get_fight(
    campaign_id: String,
    state: State<'_, AppState>,
) -> Result<Option<Fight>, AppError> {
    get_fight_db(&get_pool(&state).await?, &campaign_id).await
}

#[tauri::command]
pub async fn save_fight(
    campaign_id: String,
    fight: Option<Fight>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    save_fight_db(&get_pool(&state).await?, &campaign_id, fight.as_ref()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::fight::Fighter;

    fn one(id: &str) -> Fighter {
        Fighter {
            id: id.to_string(),
            name: "Rubber Duck".to_string(),
            rolled: Some(-2),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn a_fight_is_kept_with_its_campaign_until_it_ends() {
        let pool = setup_test_db().await;
        for id in ["a", "b"] {
            create_campaign_db(&pool, id, "Pond", "SR5").await.unwrap();
        }
        assert_eq!(get_fight_db(&pool, "a").await.unwrap(), None);
        let mut fight = Fight {
            round: 2,
            pass: 1,
            fighters: vec![one("x")],
        };
        save_fight_db(&pool, "a", Some(&fight)).await.unwrap();
        fight.fighters.push(one("y"));
        save_fight_db(&pool, "a", Some(&fight)).await.unwrap();
        assert_eq!(get_fight_db(&pool, "a").await.unwrap(), Some(fight.clone()));
        assert_eq!(get_fight_db(&pool, "b").await.unwrap(), None);
        // Nobody's campaign.
        assert!(save_fight_db(&pool, "c", Some(&fight)).await.is_err());
        save_fight_db(&pool, "a", None).await.unwrap();
        assert_eq!(get_fight_db(&pool, "a").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_fight_that_cannot_be_kept_says_so() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "a", "Pond", "SR5").await.unwrap();
        let crowd = Fight {
            fighters: vec![one("x"); MOST + 1],
            ..Default::default()
        };
        assert!(save_fight_db(&pool, "a", Some(&crowd)).await.is_err());
        sqlx::query("INSERT INTO fights VALUES ('a', '[')")
            .execute(&pool)
            .await
            .unwrap();
        let error = get_fight_db(&pool, "a").await.unwrap_err();
        assert!(error.message.contains("can't be read"), "{}", error.message);
    }
}
