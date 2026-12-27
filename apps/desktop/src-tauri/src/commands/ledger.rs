use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

use personafix_core::engine::{learning, may_take, people};
use personafix_core::ledger::accounts::{self, Accounts};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::ledger::projection::project;
use personafix_core::model::said::Said;
use personafix_core::model::{
    character::{CharacterBase, CharacterDraft, ComputedCharacter},
    condition::Condition,
    edition::Edition,
    items::MADE_UP,
    qualities::GRANTED,
};
use personafix_data::{
    grants::{self, New, brought_by},
    magic, sr6_arts,
};

use super::character::{get_character_base_db, get_character_db, show_character, with_pools};
use super::house_rules::game_of;
use super::{get_pool, rules_for_edition};
use crate::error::AppError;
use crate::state::AppState;

pub async fn append_event(
    db: &mut SqliteConnection,
    character_id: &str,
    event: &LedgerEvent,
) -> Result<(), AppError> {
    append_event_at(db, character_id, event, None).await
}

/// `written`: when it was first written down, for a character brought from elsewhere.
pub async fn append_event_at(
    db: &mut SqliteConnection,
    character_id: &str,
    event: &LedgerEvent,
    written: Option<&String>,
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
        "INSERT INTO ledger (character_id, event_type, payload_json, run_id, occurred_at)
         VALUES (?, ?, ?, ?, COALESCE(?, datetime('now')))",
    )
    .bind(character_id)
    .bind(&event_type)
    .bind(&payload_json)
    .bind(&run_id)
    .bind(written)
    .execute(db)
    .await?;

    Ok(())
}

#[cfg(test)]
pub async fn apply_event_db(
    pool: &SqlitePool,
    character_id: &str,
    event: &LedgerEvent,
) -> Result<(), AppError> {
    let mut db = pool.acquire().await?;
    append_event(&mut db, character_id, event).await
}

/// Writes events, and one for each thing that comes with what they add: all of them, or none.
/// Says which qualities the character can't have.
pub async fn apply_with_grants(
    pool: &SqlitePool,
    game: &SqlitePool,
    character_id: &str,
    new: &[LedgerEvent],
) -> Result<Vec<Said>, AppError> {
    let base = get_character_base_db(pool, character_id).await?;
    let mut events = get_ledger_db(pool, character_id).await?;
    let known = events.len();
    let notes = add_with_grants(game, &base, &mut events, new).await?;
    let mut db = pool.begin().await?;
    for event in &events[known..] {
        append_event(&mut db, character_id, event).await?;
    }
    db.commit().await?;
    Ok(notes)
}

/// The same without writing anything down.
pub async fn add_with_grants(
    game: &SqlitePool,
    base: &CharacterBase,
    events: &mut Vec<LedgerEvent>,
    new: &[LedgerEvent],
) -> Result<Vec<Said>, AppError> {
    let rules = rules_for_edition(&base.edition)?;
    let mut notes = vec![];
    if base.edition == Edition::SR6 {
        for event in new {
            events.push(event.clone());
            let LedgerEvent::QualityAdded {
                quality: Some(quality),
                ..
            } = event
            else {
                continue;
            };
            for part in sr6_arts::brought(game, quality).await? {
                events.push(LedgerEvent::QualityAdded {
                    quality_id: part.id.clone(),
                    quality_name: part.label(),
                    karma_cost: 0,
                    quality: Some(Box::new(part)),
                });
            }
        }
        return Ok(notes);
    }
    for event in new {
        let by_hand = match event {
            LedgerEvent::ItemAcquired { item, .. } if item.kind == MADE_UP => Some(&item.id),
            LedgerEvent::ItemChanged { item_id, .. } => Some(item_id),
            LedgerEvent::ItemRemoved { item_id, .. } => Some(item_id),
            _ => None,
        };
        if let Some(id) = by_hand {
            let before = project(base, events, rules.as_ref()).base.as_draft();
            events.push(event.clone());
            // Boxed, as it is large and all that writes events has it on its stack.
            let done = Box::pin(rewrite(game, base, events, &before, id)).await?;
            notes.extend(done);
            continue;
        }
        events.push(event.clone());
        let new = match event {
            LedgerEvent::ItemAcquired { item, .. } => New::Item(item),
            LedgerEvent::QualityAdded {
                quality: Some(quality),
                ..
            } => New::Quality(quality),
            _ => continue,
        };
        let after = project(base, events, rules.as_ref());
        let essence = f64::from(after.computed_attributes.essence) / 100.0;
        let (brought, refused) = brought_by(game, &after.base.as_draft(), new, essence).await?;
        notes.extend(refused);
        events.extend(
            brought
                .into_iter()
                .map(|quality| LedgerEvent::QualityAdded {
                    quality_id: quality.id.clone(),
                    quality_name: quality.name.clone(),
                    karma_cost: grants::karma_in_play(&quality, after.base.rules()),
                    quality: Some(Box::new(quality)),
                }),
        );
    }
    let after = project(base, events, rules.as_ref());
    let mut contacts = after.base.contacts.clone();
    people::contacts::settle(&mut contacts, &after.base.qualities);
    let new = contacts.into_iter();
    let new = new.filter(|c| !after.base.contacts.iter().any(|old| old == c));
    events.extend(new.map(|contact| LedgerEvent::ContactSaved {
        reason: "Comes with a quality".to_string(),
        contact: Box::new(contact),
        karma: 0,
        nuyen: 0,
    }));
    let gifts = magic::missing(game, &after.base.as_draft()).await?;
    notes.extend(gifts.notes);
    // A critter got the powers of its kind when it was made. One it lost since stays lost.
    let limits = after.base.racial_limits.as_ref();
    let critter = limits.is_some_and(|l| l.critter.is_some());
    let of_kind = format!("{GRANTED}metatype:");
    let items = gifts.items.into_iter();
    let items = items.filter(|i| !(critter && i.id.starts_with(&of_kind)));
    let items = items.map(Box::new);
    events.extend(items.map(|item| LedgerEvent::ItemAcquired {
        item,
        parent_id: None,
        nuyen: 0,
        karma: 0,
    }));
    let spells = gifts.spells.into_iter().map(Box::new);
    events.extend(spells.map(|spell| LedgerEvent::SpellLearned {
        spell,
        karma_cost: 0,
    }));
    let powers = gifts.powers.into_iter().map(Box::new);
    events.extend(powers.map(|power| LedgerEvent::PowerChanged { power }));

    Ok(notes)
}

/// Adds the events for what comes and goes with a bonus that the player wrote on the thing `id`.
async fn rewrite(
    game: &SqlitePool,
    base: &CharacterBase,
    events: &mut Vec<LedgerEvent>,
    before: &CharacterDraft,
    id: &str,
) -> Result<Vec<Said>, AppError> {
    let rules = rules_for_edition(&base.edition)?;
    let after = project(base, events, rules.as_ref());
    let essence = f64::from(after.computed_attributes.essence) / 100.0;
    let after = after.base.as_draft();
    // What other things bring stays when they are put away, as the player has picked some of it.
    if ![before, &after].iter().any(|c| grants::has_by_hand(c, id)) {
        return Ok(vec![]);
    }
    let changed = grants::rewritten(game, before, &after, id, essence).await?;
    events.extend(
        changed
            .lost
            .into_iter()
            .map(|q| LedgerEvent::QualityRemoved {
                quality_id: q.id,
                quality_name: q.name,
                karma_cost: 0,
            }),
    );
    events.extend(
        changed
            .gained
            .into_iter()
            .map(|q| LedgerEvent::QualityAdded {
                quality_id: q.id.clone(),
                quality_name: q.name.clone(),
                karma_cost: grants::karma_in_play(&q, after.rules()),
                quality: Some(Box::new(q)),
            }),
    );
    let gone = magic::outdated(game, before, &after).await?;
    let items = gone.items.into_iter().map(|i| (i.id, i.name));
    let spells = gone.spells.into_iter().map(|s| (s.id, s.name));
    events.extend(
        items
            .chain(spells)
            .map(|(item_id, item_name)| LedgerEvent::ItemRemoved {
                item_id,
                item_name,
                nuyen: 0,
                reason: "Left with what brought it".to_string(),
            }),
    );
    events.extend(gone.powers.into_iter().map(|p| LedgerEvent::PowerRemoved {
        power_id: p.id,
        power_name: p.name,
    }));
    Ok(changed.notes)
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

/// When each event was written down, in the same order.
pub async fn written_db(pool: &SqlitePool, character_id: &str) -> Result<Vec<String>, AppError> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT occurred_at FROM ledger WHERE character_id = ? ORDER BY id")
            .bind(character_id)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(at,)| at).collect())
}

pub async fn get_accounts_db(pool: &SqlitePool, character_id: &str) -> Result<Accounts, AppError> {
    let events = get_ledger_db(pool, character_id).await?;
    Ok(accounts::of(
        &events,
        &written_db(pool, character_id).await?,
    ))
}

/// Refuses what the rules don't allow, or at another price. Each event counts for the next.
pub async fn check_events_db(
    pool: &SqlitePool,
    game: Option<&SqlitePool>,
    character_id: &str,
    new: &[LedgerEvent],
) -> Result<(), AppError> {
    let base = get_character_base_db(pool, character_id).await?;
    let rules = rules_for_edition(&base.edition)?;
    let mut events = get_ledger_db(pool, character_id).await?;
    for event in new {
        let now = with_pools(project(&base, &events, rules.as_ref()), game).await?;
        learning::check(&now, event).map_err(AppError::validation)?;
        may_take::check(&now.base, event).map_err(AppError::validation)?;
        accounts::check(&events, event).map_err(AppError::validation)?;
        events.push(event.clone());
    }
    Ok(())
}

#[tauri::command]
pub async fn apply_event(
    character_id: String,
    event: LedgerEvent,
    state: State<'_, AppState>,
) -> Result<ComputedCharacter, AppError> {
    apply_events(character_id, vec![event], state).await
}

/// Several changes that belong together, such as a grade of initiation and what it teaches.
#[tauri::command]
pub async fn apply_events(
    character_id: String,
    events: Vec<LedgerEvent>,
    state: State<'_, AppState>,
) -> Result<ComputedCharacter, AppError> {
    let pool = get_pool(&state).await?;
    write_events(&state, &pool, &character_id, &events).await
}

/// Checks events, writes them and what comes with them, and shows the character after them.
pub async fn write_events(
    state: &State<'_, AppState>,
    pool: &SqlitePool,
    character_id: &str,
    events: &[LedgerEvent],
) -> Result<ComputedCharacter, AppError> {
    let base = get_character_db(pool, character_id).await?.base;
    let game = game_of(state, base.edition, base.build.as_ref()).await?;
    check_events_db(pool, game.as_ref(), character_id, events).await?;
    let notes = match game {
        Some(game) => apply_with_grants(pool, &game, character_id, events).await?,
        None => {
            let mut db = pool.begin().await?;
            for event in events {
                append_event(&mut db, character_id, event).await?;
            }
            db.commit().await?;
            vec![]
        }
    };
    let mut computed = show_character(state, character_id).await?;
    computed.unapplied.extend(notes);
    Ok(computed)
}

/// Writes down damage and spent Edge, if they changed.
pub async fn record_condition_db(
    pool: &SqlitePool,
    character_id: &str,
    now: &Condition,
) -> Result<(), AppError> {
    let events = get_ledger_db(pool, character_id).await?;
    let last = events.iter().rev().find_map(|e| match e {
        LedgerEvent::ConditionChanged { now } => Some(&**now),
        _ => None,
    });
    if last.unwrap_or(&Condition::default()) == now {
        return Ok(());
    }
    let mut db = pool.acquire().await?;
    let event = LedgerEvent::ConditionChanged {
        now: Box::new(now.clone()),
    };
    append_event(&mut db, character_id, &event).await
}

#[tauri::command]
pub async fn record_condition(
    character_id: String,
    condition: Condition,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    record_condition_db(&get_pool(&state).await?, &character_id, &condition).await
}

#[tauri::command]
pub async fn get_ledger(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<LedgerEvent>, AppError> {
    let pool = get_pool(&state).await?;
    get_ledger_db(&pool, &character_id).await
}

/// Every karma and nuyen that came and went.
#[tauri::command]
pub async fn get_accounts(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Accounts, AppError> {
    let pool = get_pool(&state).await?;
    get_accounts_db(&pool, &character_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{create_character_db, get_character_db};
    use crate::commands::test_support::setup_test_db;
    use personafix_core::ledger::events::ItemChange;
    use personafix_core::model::{
        attributes::Metatype,
        items::{ByHand, OwnedItem},
        qualities::Quality,
    };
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
    async fn only_the_last_entry_is_taken_back_and_nothing_is_deleted() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, human) = (&Edition::SR5, &Metatype::Human);
        create_character_db(&pool, "ch1", "c1", edition, "Runner", human, None)
            .await
            .unwrap();
        for amount in [500, 70] {
            let earned = LedgerEvent::NuyenReceived {
                amount,
                reason: "Job".to_string(),
                run_id: None,
            };
            apply_event_db(&pool, "ch1", &earned).await.unwrap();
        }
        let undo = |position| LedgerEvent::Undone {
            position,
            what: "Job".to_string(),
        };
        let check = async |position| check_events_db(&pool, None, "ch1", &[undo(position)]).await;
        assert!(check(0).await.is_err());
        check(1).await.unwrap();
        apply_event_db(&pool, "ch1", &undo(1)).await.unwrap();
        let accounts = get_accounts_db(&pool, "ch1").await.unwrap();
        assert_eq!(accounts.lines.len(), 1);
        assert!(!accounts.lines[0].date.is_empty());
        assert_eq!(get_ledger_db(&pool, "ch1").await.unwrap().len(), 3);
        assert_eq!(get_character_db(&pool, "ch1").await.unwrap().nuyen, 500);
    }

    #[tokio::test]
    async fn damage_is_kept_and_written_only_when_it_changes() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, human) = (&Edition::SR5, &Metatype::Human);
        create_character_db(&pool, "ch1", "c1", edition, "Runner", human, None)
            .await
            .unwrap();
        let hurt = Condition {
            stun: 2,
            vehicles: [("van".to_string(), 4)].into(),
            ..Default::default()
        };
        for now in [&Condition::default(), &hurt, &hurt] {
            record_condition_db(&pool, "ch1", now).await.unwrap();
        }
        assert_eq!(get_ledger_db(&pool, "ch1").await.unwrap().len(), 1);
        let now = get_character_db(&pool, "ch1").await.unwrap().condition;
        assert_eq!(now, hurt);
        // Healed again.
        record_condition_db(&pool, "ch1", &Condition::default())
            .await
            .unwrap();
        let now = get_character_db(&pool, "ch1").await.unwrap().condition;
        assert_eq!(now, Condition::default());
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
        apply_with_grants(&pool, &game, "ch1", &[bought])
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
        apply_with_grants(&pool, &game, "ch1", &[removed])
            .await
            .unwrap();
        let after = get_character_db(&pool, "ch1").await.unwrap();
        assert!(after.base.qualities.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn bonuses_by_hand_bring_things_while_they_count() {
        let pool = setup_test_db().await;
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = format!("sqlite:{game}?mode=ro");
        let game = SqlitePool::connect(&game).await.unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let sr5 = Edition::SR5;
        create_character_db(&pool, "ch1", "c1", &sr5, "Runner", &Metatype::Human, None)
            .await
            .unwrap();
        let does = async |event: LedgerEvent| {
            let notes = apply_with_grants(&pool, &game, "ch1", &[event]).await;
            assert_eq!(notes.unwrap(), Vec::<Said>::new());
            let now = get_character_db(&pool, "ch1").await.unwrap();
            assert_eq!(now.validation_errors.len(), 0);
            let mut names: Vec<String> =
                now.base.qualities.iter().map(|q| q.name.clone()).collect();
            let powers = now.base.items.iter();
            let powers = powers.filter(|i| i.kind == "critterpowers/powers");
            names.extend(powers.map(|i| i.name.clone()));
            names.extend(now.base.spells.iter().map(|s| s.name.clone()));
            let lessons = now.base.items.iter();
            let lessons = lessons.filter(|i| i.kind == "metamagic/metamagics");
            names.extend(lessons.map(|i| i.name.clone()));
            names.join(", ")
        };
        let made = |id: &str, kind: &str, bonus: serde_json::Value| LedgerEvent::ItemAcquired {
            item: Box::new(OwnedItem {
                id: id.to_string(),
                kind: kind.to_string(),
                name: "Blessing".to_string(),
                equipped: true,
                data: serde_json::json!({"name": "Blessing", "bonus": bonus}),
                ..Default::default()
            }),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        let changed = |id: &str, change: ItemChange| LedgerEvent::ItemChanged {
            item_id: id.to_string(),
            item_name: "Blessing".to_string(),
            change: Box::new(change),
            nuyen: 0,
            karma: 0,
        };
        let on = |equipped| ItemChange {
            equipped: Some(equipped),
            ..Default::default()
        };
        let both = serde_json::json!({
            "addqualities": {"addquality": ["Guts", "Toughness"]},
            "critterpowers": {"power": "Fear"},
        });
        let bonus = does(made("b", MADE_UP, both)).await;
        assert_eq!(bonus, "Guts, Toughness, Fear");
        assert_eq!(does(changed("b", on(false))).await, "");
        assert_eq!(does(changed("b", on(true))).await, "Guts, Toughness, Fear");
        // Written anew: one stays, one goes, one comes.
        let other = serde_json::json!({
            "addqualities": {"addquality": ["Toughness", "Ambidextrous"]},
            "critterpowers": {"power": "Confusion"},
            "addspell": "Stunbolt",
            "addmetamagic": "Centering",
        });
        let bonus = does(made("b", MADE_UP, other)).await;
        assert_eq!(
            bonus,
            "Toughness, Ambidextrous, Confusion, Stunbolt, Centering"
        );
        // One that is bought off stays away as long as the bonus is the same.
        let has = get_character_db(&pool, "ch1").await.unwrap().base.qualities;
        let off = LedgerEvent::QualityRemoved {
            quality_id: has[0].id.clone(),
            quality_name: has[0].name.clone(),
            karma_cost: 0,
        };
        assert_eq!(
            does(off).await,
            "Ambidextrous, Confusion, Stunbolt, Centering"
        );

        // Such a change has several entries, so none of them can be taken back by itself.
        let last = async || accounts::last(&get_ledger_db(&pool, "ch1").await.unwrap()).unwrap();
        assert!(!last().await.blocked.is_empty());

        // On a thing, beside what its entry does.
        let coat = made("coat", "gear/gears", serde_json::json!(null));
        assert_eq!(
            does(coat).await,
            "Ambidextrous, Confusion, Stunbolt, Centering"
        );
        let own = |bonus| ItemChange {
            by_hand: Some(ByHand {
                bonus,
                ..Default::default()
            }),
            ..Default::default()
        };
        let guts = serde_json::json!({"addqualities": {"addquality": "Guts"},
            "critterpowers": {"power": "Fear"}});
        let bonus = does(changed("coat", own(guts))).await;
        assert_eq!(
            bonus,
            "Ambidextrous, Guts, Confusion, Fear, Stunbolt, Centering"
        );
        let bonus = does(changed("coat", own(serde_json::json!(null)))).await;
        assert_eq!(bonus, "Ambidextrous, Confusion, Stunbolt, Centering");

        // On a part: it goes when the whole is put away.
        let mut pocket = OwnedItem {
            id: "pocket".to_string(),
            kind: "gear/gears".to_string(),
            name: "Blessing".to_string(),
            equipped: true,
            ..Default::default()
        };
        pocket.by_hand.bonus = serde_json::json!({"addqualities": {"addquality": "Guts"}});
        let put_in = LedgerEvent::ItemAcquired {
            item: Box::new(pocket),
            parent_id: Some("coat".to_string()),
            nuyen: 0,
            karma: 0,
        };
        let without = "Ambidextrous, Confusion, Stunbolt, Centering";
        let with = "Ambidextrous, Guts, Confusion, Stunbolt, Centering";
        assert_eq!(does(put_in).await, with);
        assert_eq!(does(changed("coat", on(false))).await, without);
        assert_eq!(does(changed("coat", on(true))).await, with);
        // Selling it is one entry. Taken back, all of it is there again.
        let sold = LedgerEvent::ItemRemoved {
            item_id: "coat".to_string(),
            item_name: String::new(),
            nuyen: 10,
            reason: "Sold".to_string(),
        };
        assert_eq!(does(sold).await, without);
        let entry = last().await;
        assert!(entry.blocked.is_empty());
        let undone = LedgerEvent::Undone {
            position: entry.position,
            what: String::new(),
        };
        assert_eq!(does(undone).await, with);

        // Things without such a bonus are put away as before: only that is written down.
        let plain = made("plain", "gear/gears", serde_json::json!(null));
        assert_eq!(does(plain).await, with);
        let known = get_ledger_db(&pool, "ch1").await.unwrap().len();
        assert_eq!(does(changed("plain", on(false))).await, with);
        assert_eq!(get_ledger_db(&pool, "ch1").await.unwrap().len(), known + 1);

        let removed = LedgerEvent::ItemRemoved {
            item_id: "b".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        assert_eq!(does(removed).await, "Guts");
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
            let notes = apply_with_grants(&pool, &game, "ch1", &[event])
                .await
                .unwrap();
            assert_eq!(notes.len(), usize::from(name == "Ex-Con"), "{notes:?}");
        }
        let has = get_character_db(&pool, "ch1").await.unwrap().base.qualities;
        let names: Vec<&str> = has.iter().map(|q| q.name.as_str()).collect();
        assert_eq!(names, ["SINner (National)", "Ex-Con"]);
    }

    /// The second is only possible with the first.
    #[tokio::test]
    async fn each_event_counts_for_what_the_next_one_needs() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let sr5 = Edition::SR5;
        create_character_db(&pool, "ch1", "c1", &sr5, "Runner", &Metatype::Human, None)
            .await
            .unwrap();
        let get = |name: &str, data: serde_json::Value| LedgerEvent::ItemAcquired {
            item: Box::new(OwnedItem {
                id: name.to_string(),
                kind: "bioware/biowares".to_string(),
                name: name.to_string(),
                data,
                ..Default::default()
            }),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        let pump = get("Pump", serde_json::json!({"name": "Pump"}));
        let needs = serde_json::json!({"name": "Better Pump",
            "required": {"oneof": {"bioware": "Pump"}}});
        let better = get("Better Pump", needs);
        let check = async |events: &[LedgerEvent]| {
            let checked = check_events_db(&pool, None, "ch1", events).await;
            checked.map_err(|e| e.message)
        };
        let alone = check(std::slice::from_ref(&better)).await.unwrap_err();
        assert!(alone.contains("Needs Pump"), "{alone}");
        check(&[pump.clone(), better]).await.unwrap();
        let twice = check(&[pump.clone(), pump]).await.unwrap_err();
        assert!(twice.contains("Already taken"), "{twice}");
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn learning_costs_what_the_rules_say() {
        let pool = setup_test_db().await;
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = SqlitePool::connect(&format!("sqlite:{game}?mode=ro"))
            .await
            .unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        let sr4 = Edition::SR4;
        create_character_db(&pool, "ch1", "c1", &sr4, "Runner", &Metatype::Human, None)
            .await
            .unwrap();
        let reward = LedgerEvent::KarmaReceived {
            amount: 14,
            reason: String::new(),
            run_id: None,
        };
        append_event(&mut pool.acquire().await.unwrap(), "ch1", &reward)
            .await
            .unwrap();
        let learn = |karma_cost| LedgerEvent::SkillGroupImproved {
            group_name: "Firearms".to_string(),
            members: ["Automatics", "Longarms", "Pistols"]
                .map(String::from)
                .to_vec(),
            from: 0,
            to: 1,
            karma_cost,
        };
        let check = async |event: &LedgerEvent| {
            let checked =
                check_events_db(&pool, Some(&game), "ch1", std::slice::from_ref(event)).await;
            checked.map_err(|e| e.message)
        };
        assert!(check(&learn(5)).await.unwrap_err().contains("10 karma"));
        check(&learn(10)).await.unwrap();
        apply_with_grants(&pool, &game, "ch1", &[learn(10)])
            .await
            .unwrap();
        let again = check(&learn(10)).await.unwrap_err();
        assert!(again.contains("from 1 to 2 for 10 karma"), "{again}");
        // Specializing breaks an SR4 group up.
        let special = LedgerEvent::SpecializationLearned {
            skill_name: "Pistols".to_string(),
            knowledge: false,
            specialization: "Hold-Outs".to_string(),
            karma_cost: 2,
        };
        check(&special).await.unwrap();
        apply_with_grants(&pool, &game, "ch1", &[special])
            .await
            .unwrap();
        let base = get_character_db(&pool, "ch1").await.unwrap().base;
        assert!(base.skill_groups.is_empty());
        assert_eq!(base.skills.len(), 3);
        // 2 karma is left.
        let raise = LedgerEvent::SkillImproved {
            skill_name: "Longarms".to_string(),
            subject: String::new(),
            from: 1,
            to: 2,
            karma_cost: 4,
            linked_attribute: None,
        };
        let refused = check(&raise).await.unwrap_err();
        assert!(refused.contains("2 is left"), "{refused}");
        // Changes made together are paid for together.
        let known = |to| LedgerEvent::KarmaReceived {
            amount: to,
            reason: String::new(),
            run_id: None,
        };
        let step = |from: u8| LedgerEvent::SkillImproved {
            skill_name: "Longarms".to_string(),
            subject: String::new(),
            from,
            to: from + 1,
            karma_cost: 2 * (i32::from(from) + 1),
            linked_attribute: None,
        };
        for (karma, fits) in [(8, true), (7, false)] {
            let all = [known(karma), step(1), step(2)];
            let checked = check_events_db(&pool, Some(&game), "ch1", &all).await;
            assert_eq!(checked.is_ok(), fits, "{karma}: {checked:?}");
        }
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_quality_brings_its_contact_in_play_and_takes_it_along() {
        let pool = setup_test_db().await;
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = SqlitePool::connect(&format!("sqlite:{game}?mode=ro"))
            .await
            .unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, human) = (&Edition::SR5, &Metatype::Human);
        create_character_db(&pool, "ch1", "c1", edition, "Runner", human, None)
            .await
            .unwrap();
        let kind = "qualities/qualities";
        let made = shop::describe(&game, Edition::SR5, kind, "Made Man").await;
        let quality = Quality {
            id: "made".to_string(),
            name: "Made Man".to_string(),
            data: Some(made.unwrap().data),
            ..Default::default()
        };
        let added = LedgerEvent::QualityAdded {
            quality_id: "made".to_string(),
            quality_name: "Made Man".to_string(),
            karma_cost: 0,
            quality: Some(Box::new(quality)),
        };
        apply_with_grants(&pool, &game, "ch1", &[added])
            .await
            .unwrap();
        let contacts = async || get_character_db(&pool, "ch1").await.unwrap().base.contacts;
        let brought = contacts().await;
        assert_eq!((brought.len(), brought[0].loyalty), (1, 3));
        assert!(brought[0].group && brought[0].free);
        let check = async |event| check_events_db(&pool, Some(&game), "ch1", &[event]).await;
        let lost = LedgerEvent::ContactLost {
            contact_id: brought[0].id.clone(),
            reason: String::new(),
        };
        assert!(check(lost).await.is_err());
        let removed = LedgerEvent::QualityRemoved {
            quality_id: "made".to_string(),
            quality_name: "Made Man".to_string(),
            karma_cost: 0,
        };
        apply_event_db(&pool, "ch1", &removed).await.unwrap();
        assert!(contacts().await.is_empty());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn a_mentor_brings_powers_in_play_and_initiation_is_one_entry_each() {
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
        sqlx::query("UPDATE character_base SET magic_tradition = '\"Adept\"'")
            .execute(&pool)
            .await
            .unwrap();
        let mentor = shop::describe(&game, sr5, "mentors/mentors", "Dragonslayer").await;
        let choices = &mentor.unwrap().data["choices"]["choice"];
        let mut choices = choices.as_array().unwrap().iter();
        let choice = choices.find(|c| c["bonus"].get("specificpower").is_some());
        let choice = choice.unwrap();
        let mentor = OwnedItem {
            id: "dragonslayer".to_string(),
            kind: "mentors/mentors".to_string(),
            name: "Dragonslayer".to_string(),
            children: vec![OwnedItem {
                id: "choice".to_string(),
                kind: "mentors/choices".to_string(),
                data: choice.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let acquired = |item: OwnedItem| LedgerEvent::ItemAcquired {
            item: Box::new(item),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        apply_with_grants(&pool, &game, "ch1", &[acquired(mentor)])
            .await
            .unwrap();
        let now = get_character_db(&pool, "ch1").await.unwrap();
        assert!(now.base.adept_powers.iter().all(|p| p.granted));
        assert!(!now.base.adept_powers.is_empty());
        let known = get_ledger_db(&pool, "ch1").await.unwrap().len();

        let grade = LedgerEvent::Initiated {
            new_grade: 1,
            karma_cost: 12,
            step: Default::default(),
            nuyen: 0,
        };
        let centering = acquired(OwnedItem {
            id: "centering".to_string(),
            kind: "metamagic/metamagics".to_string(),
            name: "Adept Centering".to_string(),
            ..Default::default()
        });
        apply_with_grants(&pool, &game, "ch1", &[grade, centering])
            .await
            .unwrap();
        let now = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!((now.initiation_grade, now.total_karma_spent), (1, 12));
        assert_eq!(get_ledger_db(&pool, "ch1").await.unwrap().len(), known + 2);
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn traditions_and_mentors_bring_and_take_qualities_in_play() {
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
        for (kind, name, brings) in [
            (
                "traditions/traditions",
                "Traditionalist Shaman",
                "Code of Honor",
            ),
            ("mentors/mentors", "Boar", "Home Ground"),
            ("mentors/mentors", "Badger", "Perceptive"),
        ] {
            let found = shop::describe(&game, sr5, kind, name).await.unwrap();
            let item = OwnedItem {
                id: name.to_string(),
                kind: kind.to_string(),
                name: name.to_string(),
                data: found.data,
                ..Default::default()
            };
            let bought = LedgerEvent::ItemAcquired {
                item: Box::new(item),
                parent_id: None,
                nuyen: 0,
                karma: 0,
            };
            apply_with_grants(&pool, &game, "ch1", &[bought])
                .await
                .unwrap();
            let has = get_character_db(&pool, "ch1").await.unwrap().base.qualities;
            assert!(has.iter().any(|q| q.name == brings), "{name}: {has:?}");
            let left = LedgerEvent::ItemRemoved {
                item_id: name.to_string(),
                item_name: name.to_string(),
                nuyen: 0,
                reason: String::new(),
            };
            apply_with_grants(&pool, &game, "ch1", &[left])
                .await
                .unwrap();
            let now = get_character_db(&pool, "ch1").await.unwrap();
            assert!(now.base.qualities.is_empty(), "{name}");
        }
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
