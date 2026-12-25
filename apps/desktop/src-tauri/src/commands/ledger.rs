use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::ledger::projection::project;
use personafix_core::model::character::ComputedCharacter;
use personafix_data::grants::{New, brought_by};

use super::character::{get_character_base_db, show_character};
use super::{get_pool, rules_for_edition};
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

/// Writes an event, and one for each quality that comes with what it adds: all of them, or none.
/// Says which qualities the character can't have.
pub async fn apply_with_grants(
    pool: &SqlitePool,
    game: &SqlitePool,
    character_id: &str,
    event: &LedgerEvent,
) -> Result<Vec<String>, AppError> {
    let new = match event {
        LedgerEvent::ItemAcquired { item, .. } => New::Item(item),
        LedgerEvent::QualityAdded {
            quality: Some(quality),
            ..
        } => New::Quality(quality),
        _ => {
            apply_event_db(pool, character_id, event).await?;
            return Ok(vec![]);
        }
    };
    let base = get_character_base_db(pool, character_id).await?;
    let rules = rules_for_edition(&base.edition)?;
    let mut events = get_ledger_db(pool, character_id).await?;
    events.push(event.clone());
    let after = project(&base, &events, rules.as_ref());
    let essence = f64::from(after.computed_attributes.essence) / 100.0;
    let (brought, notes) = brought_by(game, &after.base.as_draft(), new, essence).await?;

    let mut db = pool.begin().await?;
    append_event(&mut db, character_id, event).await?;
    for quality in brought {
        let event = LedgerEvent::QualityAdded {
            quality_id: quality.id.clone(),
            quality_name: quality.name.clone(),
            karma_cost: 0,
            quality: Some(Box::new(quality)),
        };
        append_event(&mut db, character_id, &event).await?;
    }
    db.commit().await?;
    Ok(notes)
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
    let game = state.game_data_pool.read().await.clone();
    let notes = match game {
        Some(game) => apply_with_grants(&pool, &game, &character_id, &event).await?,
        None => {
            apply_event_db(&pool, &character_id, &event).await?;
            vec![]
        }
    };
    let mut computed = show_character(&state, &character_id).await?;
    computed.unapplied.extend(notes);
    Ok(computed)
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
    use personafix_data::shop;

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
    #[ignore = "needs game_data.db"]
    async fn implants_bring_and_take_qualities_in_play() {
        let pool = setup_test_db().await;
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = SqlitePool::connect(&format!("sqlite:{game}?mode=ro"))
            .await
            .unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let sr5 = Edition::SR5;
        create_character_db(&pool, "ch1", "c1", &sr5, "Runner", &Metatype::Human, None)
            .await
            .unwrap();
        let base = get_character_base_db(&pool, "ch1").await.unwrap();
        let order = serde_json::from_value(serde_json::json!({
            "kind": "bioware/biowares", "name": "Neuro Retention Amplification", "rating": 0,
        }));
        let mut id = || "nra".to_string();
        let (draft, order) = (base.as_draft(), order.unwrap());
        let offer = shop::offer(&game, &draft, &order, None, &mut id);
        let bought = LedgerEvent::ItemAcquired {
            item: Box::new(offer.await.unwrap().item),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        apply_with_grants(&pool, &game, "ch1", &bought)
            .await
            .unwrap();
        let has = get_character_db(&pool, "ch1").await.unwrap().base.qualities;
        assert_eq!(has.len(), 1);
        assert_eq!(has[0].name, "Photographic Memory");
        assert!(has[0].data.is_some());

        let removed = LedgerEvent::ItemRemoved {
            item_id: "nra".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        apply_with_grants(&pool, &game, "ch1", &removed)
            .await
            .unwrap();
        let after = get_character_db(&pool, "ch1").await.unwrap();
        assert!(after.base.qualities.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_quality_that_cant_be_had_doesnt_stop_the_purchase() {
        let pool = setup_test_db().await;
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = SqlitePool::connect(&format!("sqlite:{game}?mode=ro"))
            .await
            .unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let sr5 = Edition::SR5;
        create_character_db(&pool, "ch1", "c1", &sr5, "Runner", &Metatype::Human, None)
            .await
            .unwrap();
        // Ex-Con brings SINner (Criminal), which can't go with another SIN.
        for name in ["SINner (National)", "Ex-Con"] {
            let found = shop::describe(&game, sr5, "qualities/qualities", name).await;
            let quality = personafix_core::model::qualities::Quality {
                id: name.to_string(),
                name: name.to_string(),
                data: Some(found.unwrap().data),
                ..Default::default()
            };
            let event = LedgerEvent::QualityAdded {
                quality_id: quality.id.clone(),
                quality_name: quality.name.clone(),
                karma_cost: 0,
                quality: Some(Box::new(quality)),
            };
            let notes = apply_with_grants(&pool, &game, "ch1", &event)
                .await
                .unwrap();
            assert_eq!(notes.len(), usize::from(name == "Ex-Con"), "{notes:?}");
        }
        let has = get_character_db(&pool, "ch1").await.unwrap().base.qualities;
        let names: Vec<&str> = has.iter().map(|q| q.name.as_str()).collect();
        assert_eq!(names, ["SINner (National)", "Ex-Con"]);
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
