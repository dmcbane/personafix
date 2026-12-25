use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::character::ComputedCharacter;

use super::character::show_character;
use super::get_pool;
use crate::error::AppError;
use crate::state::AppState;

pub async fn append_event(
    db: &mut SqliteConnection,
    character_id: &str,
    event: &LedgerEvent,
) -> Result<(), AppError> {
    let event_type = format!("{event:?}")
        .split('{')
        .next()
        .unwrap_or("Unknown")
        .trim()
        .to_string();
    let payload_json = serde_json::to_string(event)?;

    let run_id: Option<String> = match event {
        LedgerEvent::KarmaReceived { run_id, .. } => run_id.clone(),
        LedgerEvent::NuyenReceived { run_id, .. } => run_id.clone(),
        _ => None,
    };

    sqlx::query(
        "INSERT INTO ledger (character_id, event_type, payload_json, run_id) VALUES (?, ?, ?, ?)",
    )
    .bind(character_id)
    .bind(&event_type)
    .bind(&payload_json)
    .bind(&run_id)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn apply_event_db(
    pool: &SqlitePool,
    character_id: &str,
    event: &LedgerEvent,
) -> Result<(), AppError> {
    let mut db = pool.acquire().await?;
    append_event(&mut db, character_id, event).await
}

pub async fn get_ledger_db(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<Vec<LedgerEvent>, AppError> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT payload_json FROM ledger WHERE character_id = ? ORDER BY id")
            .bind(character_id)
            .fetch_all(pool)
            .await?;

    // Skipping an unreadable event would silently change karma, nuyen and ratings.
    rows.iter()
        .map(|(json,)| Ok(serde_json::from_str(json)?))
        .collect()
}

#[tauri::command]
pub async fn apply_event(
    character_id: String,
    event: LedgerEvent,
    state: State<'_, AppState>,
) -> Result<ComputedCharacter, AppError> {
    let pool = get_pool(&state).await?;
    apply_event_db(&pool, &character_id, &event).await?;
    show_character(&state, &character_id).await
}

#[tauri::command]
pub async fn get_ledger(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<LedgerEvent>, AppError> {
    let pool = get_pool(&state).await?;
    get_ledger_db(&pool, &character_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::create_character_db;
    use crate::commands::character::get_character_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::{attributes::Metatype, edition::Edition};

    #[tokio::test]
    async fn test_apply_event_and_get_character() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Runner",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        // Apply karma received event
        let event = LedgerEvent::KarmaReceived {
            amount: 10,
            reason: "Run reward".to_string(),
            run_id: Some("run1".to_string()),
        };
        apply_event_db(&pool, "ch1", &event).await.unwrap();

        // Apply karma spent event
        let event2 = LedgerEvent::KarmaSpent {
            amount: 6,
            description: "Skill improvement".to_string(),
        };
        apply_event_db(&pool, "ch1", &event2).await.unwrap();

        // Get character — should have projected karma totals
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.total_karma_earned, 10);
        assert_eq!(computed.total_karma_spent, 6);
    }

    #[tokio::test]
    async fn test_get_ledger_returns_events_in_order() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Runner",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        apply_event_db(
            &pool,
            "ch1",
            &LedgerEvent::KarmaReceived {
                amount: 5,
                reason: "Run 1".to_string(),
                run_id: None,
            },
        )
        .await
        .unwrap();

        apply_event_db(
            &pool,
            "ch1",
            &LedgerEvent::NuyenReceived {
                amount: 10_000,
                reason: "Payment".to_string(),
                run_id: None,
            },
        )
        .await
        .unwrap();

        let events = get_ledger_db(&pool, "ch1").await.unwrap();
        assert_eq!(events.len(), 2);
        assert!(matches!(
            &events[0],
            LedgerEvent::KarmaReceived { amount: 5, .. }
        ));
        assert!(matches!(
            &events[1],
            LedgerEvent::NuyenReceived { amount: 10_000, .. }
        ));
    }

    #[tokio::test]
    async fn test_apply_event_persists_and_projects() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Runner",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        // Apply attribute improvement
        apply_event_db(
            &pool,
            "ch1",
            &LedgerEvent::AttributeImproved {
                attribute: "body".to_string(),
                from: 1,
                to: 4,
                karma_cost: 50,
            },
        )
        .await
        .unwrap();

        let computed = get_character_db(&pool, "ch1").await.unwrap();
        // Body improved from 1 to 4 → physical CM = 8 + ceil(4/2) = 10
        assert_eq!(computed.computed_attributes.body, 4);
        assert_eq!(computed.physical_condition_monitor, 10);
        assert_eq!(computed.total_karma_spent, 50);
    }

    #[tokio::test]
    async fn test_full_career_round_trip() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Street Sam",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        // Run 1
        for event in [
            LedgerEvent::RunCompleted {
                run_id: "r1".to_string(),
                name: "Milk Run".to_string(),
                date: "2078-01-15".to_string(),
                notes: String::new(),
            },
            LedgerEvent::KarmaReceived {
                amount: 5,
                reason: "Run reward".to_string(),
                run_id: Some("r1".to_string()),
            },
            LedgerEvent::NuyenReceived {
                amount: 8_000,
                reason: "Payment".to_string(),
                run_id: Some("r1".to_string()),
            },
        ] {
            apply_event_db(&pool, "ch1", &event).await.unwrap();
        }

        // Run 2
        for event in [
            LedgerEvent::KarmaReceived {
                amount: 8,
                reason: "Run 2".to_string(),
                run_id: None,
            },
            LedgerEvent::NuyenReceived {
                amount: 15_000,
                reason: "Run 2".to_string(),
                run_id: None,
            },
            LedgerEvent::NuyenSpent {
                amount: 3_000,
                description: "Gear".to_string(),
            },
        ] {
            apply_event_db(&pool, "ch1", &event).await.unwrap();
        }

        // Run 3
        apply_event_db(
            &pool,
            "ch1",
            &LedgerEvent::KarmaReceived {
                amount: 10,
                reason: "Run 3".to_string(),
                run_id: None,
            },
        )
        .await
        .unwrap();

        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.total_karma_earned, 23); // 5+8+10
        assert_eq!(computed.nuyen, 20_000); // 8k+15k-3k

        let events = get_ledger_db(&pool, "ch1").await.unwrap();
        assert_eq!(events.len(), 7);
    }

    #[tokio::test]
    async fn unreadable_ledger_events_are_an_error() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "C", "SR4").await.unwrap();
        create_character_db(&pool, "ch1", "c1", &Edition::SR4, "X", &Metatype::Ork, None)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO ledger (character_id, event_type, payload_json) VALUES ('ch1', 'x', '{')",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(get_ledger_db(&pool, "ch1").await.is_err());
        assert!(get_character_db(&pool, "ch1").await.is_err());
    }
}
