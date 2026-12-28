//! The fight that the game master runs in a campaign, see [`Fight`].

use personafix_core::model::{
    edition::Edition, fight::Fight, host::IcKind, house_rules::HouseRules, opponent::Opponent,
    tactics::Maneuver,
};
use personafix_core::say;
use personafix_data::{ic, opponents, tactics};
use sqlx::SqlitePool;
use tauri::State;

use super::{get_pool, house_rules::game_for};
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

/// Empty: the game data has none, and the game master makes up some.
#[tauri::command]
pub async fn list_ic(
    edition: Edition,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<Vec<IcKind>, AppError> {
    match game_for(&state, edition, &house).await? {
        Some(game) => Ok(ic::kinds(&game, edition).await?),
        None => Ok(Vec::new()),
    }
}

/// Empty: the game data has none.
#[tauri::command]
pub async fn list_maneuvers(
    edition: Edition,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<Vec<Maneuver>, AppError> {
    match game_for(&state, edition, &house).await? {
        Some(game) => Ok(tactics::maneuvers(&game, edition).await?),
        None => Ok(Vec::new()),
    }
}

fn odd(error: serde_json::Error) -> AppError {
    AppError {
        said: None,
        kind: "opponent".to_string(),
        message: error.to_string(),
    }
}

/// Those that the game master has saved, by name.
pub async fn own_opponents_db(
    pool: &SqlitePool,
    campaign: &str,
) -> Result<Vec<Opponent>, AppError> {
    let all: Vec<String> =
        sqlx::query_scalar("SELECT opponent_json FROM opponents WHERE campaign_id = ?")
            .bind(campaign)
            .fetch_all(pool)
            .await?;
    let read = |json: &String| serde_json::from_str(json).map_err(odd);
    let mut all: Vec<Opponent> = all.iter().map(read).collect::<Result<_, _>>()?;
    all.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(all)
}

/// Instead of the one with the same id.
pub async fn save_opponent_db(
    pool: &SqlitePool,
    campaign: &str,
    opponent: &Opponent,
) -> Result<(), AppError> {
    if opponent.name.trim().is_empty() || opponent.id.is_empty() {
        return Err(AppError::validation(say!("An opponent needs a name")));
    }
    sqlx::query(
        "INSERT INTO opponents (campaign_id, id, opponent_json) VALUES (?, ?, ?) \
         ON CONFLICT (campaign_id, id) DO UPDATE SET opponent_json = excluded.opponent_json",
    )
    .bind(campaign)
    .bind(&opponent.id)
    .bind(serde_json::to_string(opponent).map_err(odd)?)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_opponent_db(
    pool: &SqlitePool,
    campaign: &str,
    id: &str,
) -> Result<(), AppError> {
    let done = sqlx::query("DELETE FROM opponents WHERE campaign_id = ? AND id = ?")
        .bind(campaign)
        .bind(id)
        .execute(pool)
        .await?;
    match done.rows_affected() {
        0 => Err(AppError::validation(say!("This opponent is gone already"))),
        _ => Ok(()),
    }
}

#[derive(serde::Serialize)]
pub struct Opponents {
    /// From the books that the table uses. Empty: the game data has none.
    pub books: Vec<Opponent>,
    pub own: Vec<Opponent>,
}

#[tauri::command]
pub async fn list_opponents(
    campaign_id: String,
    edition: Edition,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<Opponents, AppError> {
    let own = own_opponents_db(&get_pool(&state).await?, &campaign_id).await?;
    let books = match game_for(&state, edition, &house).await? {
        Some(game) => opponents::list(&game, edition).await?,
        None => Vec::new(),
    };
    Ok(Opponents { books, own })
}

#[tauri::command]
pub async fn save_opponent(
    campaign_id: String,
    opponent: Opponent,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    save_opponent_db(&get_pool(&state).await?, &campaign_id, &opponent).await
}

#[tauri::command]
pub async fn delete_opponent(
    campaign_id: String,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    delete_opponent_db(&get_pool(&state).await?, &campaign_id, &id).await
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
            ..Default::default()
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
    async fn a_fight_of_an_older_version_can_be_read() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "a", "Pond", "SR5").await.unwrap();
        let old = r#"{"round":1,"pass":1,"fighters":[{"id":"x","name":"Duck","edge":3}]}"#;
        sqlx::query("INSERT INTO fights VALUES ('a', ?)")
            .bind(old)
            .execute(&pool)
            .await
            .unwrap();
        let fight = get_fight_db(&pool, "a").await.unwrap().unwrap();
        assert_eq!((fight.round, fight.fighters[0].edge), (1, 3));
        assert!(fight.squads.is_empty() && fight.fighters[0].block.is_none());
    }

    #[tokio::test]
    async fn own_opponents_stay_in_their_campaign_until_they_are_deleted() {
        let pool = setup_test_db().await;
        for id in ["a", "b"] {
            create_campaign_db(&pool, id, "Pond", "SR5").await.unwrap();
        }
        let named = |id: &str, name: &str| Opponent {
            id: id.to_string(),
            name: name.to_string(),
            ..Default::default()
        };
        for (id, name) in [("1", "Swan"), ("2", "Goose"), ("1", "Old Swan")] {
            let one = named(id, name);
            save_opponent_db(&pool, "a", &one).await.unwrap();
        }
        // The later one with the same id takes the place of the first.
        let own = own_opponents_db(&pool, "a").await.unwrap();
        assert_eq!(own, [named("2", "Goose"), named("1", "Old Swan")]);
        assert!(own_opponents_db(&pool, "b").await.unwrap().is_empty());
        let nameless = save_opponent_db(&pool, "a", &named("3", " ")).await;
        assert!(nameless.is_err());
        delete_opponent_db(&pool, "a", "2").await.unwrap();
        assert!(delete_opponent_db(&pool, "a", "2").await.is_err());
        assert_eq!(own_opponents_db(&pool, "a").await.unwrap().len(), 1);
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
