use serde::Serialize;
use sqlx::SqlitePool;
use tauri::State;

use personafix_core::model::{
    character::CharacterDraft,
    details::{Details, Extras},
    edition::Edition,
    house_rules::HouseRules,
    said::Said,
};
use personafix_core::{engine::changed, ledger::events::LedgerEvent};
use personafix_data::critters::{self, CritterOption, CritterOrder};

use super::{
    character::{add_marked_character, get_character_base_db, get_character_db},
    details::load_extras_db,
    game_master_only, get_pool,
    house_rules::{game_for, game_of},
    ledger::{append_event, check_events_db},
    no_game_data,
};
use crate::error::AppError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct Critters {
    pub critters: Vec<CritterOption>,
    /// Lifeless things a spirit can be in.
    pub vessels: Vec<String>,
}

fn game(pool: Option<SqlitePool>) -> Result<SqlitePool, AppError> {
    pool.ok_or_else(no_game_data)
}

/// The game data by the rules a character is played by.
async fn game_for_one(
    state: &AppState,
    pool: &SqlitePool,
    id: &str,
) -> Result<SqlitePool, AppError> {
    let base = get_character_base_db(pool, id).await?;
    game(game_of(state, base.edition, base.build.as_ref()).await?)
}

#[tauri::command]
pub async fn list_critters(
    edition: Edition,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<Critters, AppError> {
    let pool = game(game_for(&state, edition, &house).await?)?;
    Ok(Critters {
        critters: critters::list(&pool, edition).await?,
        vessels: critters::vessels(&pool, edition).await?,
    })
}

#[derive(Serialize)]
pub struct BuiltCritter {
    pub draft: CharacterDraft,
    /// What it should have but couldn't be given.
    pub notes: Vec<Said>,
}

/// A critter as a draft, to change and save like any new character.
#[tauri::command]
pub async fn build_critter(
    edition: Edition,
    order: CritterOrder,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<BuiltCritter, AppError> {
    let pool = game(game_for(&state, edition, &house).await?)?;
    let (mut draft, notes) = critters::build(&pool, edition, &order).await?;
    if let Some(build) = &mut draft.build {
        build.house = house;
    }
    Ok(BuiltCritter { draft, notes })
}

pub async fn make_cyberzombie_db(
    pool: &SqlitePool,
    game: &SqlitePool,
    character_id: &str,
) -> Result<(), AppError> {
    let now = get_character_db(pool, character_id).await?;
    let items = critters::zombie_items(game, &now.base.as_draft()).await?;
    let event = LedgerEvent::CyberzombieMade { items };
    check_events_db(pool, Some(game), character_id, std::slice::from_ref(&event)).await?;
    let mut db = pool.acquire().await?;
    append_event(&mut db, character_id, &event).await
}

/// SR4, for a character without Essence.
#[tauri::command]
pub async fn make_cyberzombie(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    let game = game_for_one(&state, &pool, &character_id).await?;
    make_cyberzombie_db(&pool, &game, &character_id).await
}

/// Both stay as they are; what they are together is a new character.
pub async fn possess_db(
    pool: &SqlitePool,
    game: &SqlitePool,
    spirit_id: &str,
    vessel_id: &str,
) -> Result<String, AppError> {
    let now = get_character_db(pool, spirit_id).await?;
    let spirit = now.base;
    let vessel = get_character_db(pool, vessel_id).await?.base;
    let immunity = critters::immunity(game, &spirit.as_draft()).await?;
    let both = changed::possess(&spirit, &vessel, immunity);
    let mut both = both.map_err(AppError::validation)?;
    both.id = uuid::Uuid::new_v4().to_string();
    let reason = format!("From {}", spirit.name);
    let karma = LedgerEvent::KarmaReceived {
        amount: now.total_karma_earned - now.total_karma_spent,
        reason: reason.clone(),
        run_id: None,
    };
    let nuyen = LedgerEvent::NuyenReceived {
        amount: now.nuyen,
        reason,
        run_id: None,
    };
    let looks = body(load_extras_db(pool, vessel_id).await?);
    let marked = game_master_only::marked(pool).await?;
    let hidden = [spirit_id, vessel_id].iter().any(|id| marked.contains(*id));
    add_marked_character(pool, &both, &[karma, nuyen], &[], &looks, hidden).await?;
    Ok(both.id)
}

/// What anyone can see of a character. The rest stays with the mind that isn't there now.
fn body(of: Extras) -> Extras {
    let Details {
        sex,
        age,
        height,
        weight,
        eyes,
        hair,
        skin,
        description,
        ..
    } = of.details;
    let mut portraits = of.portraits;
    portraits.retain(|p| p.contact_id.is_empty());
    for portrait in &mut portraits {
        portrait.id = uuid::Uuid::new_v4().to_string();
    }
    Extras {
        details: Details {
            sex,
            age,
            height,
            weight,
            eyes,
            hair,
            skin,
            description,
            ..Default::default()
        },
        portraits,
        chummer: None,
    }
}

/// Returns the id of the new character.
#[tauri::command]
pub async fn possess(
    spirit_id: String,
    vessel_id: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let pool = get_pool(&state).await?;
    let game = game_for_one(&state, &pool, &spirit_id).await?;
    possess_db(&pool, &game, &spirit_id, &vessel_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{
        character::create_character_db, details::save_extras, ledger::apply_with_grants,
        test_support::setup_test_db,
    };
    use personafix_core::engine::critter;
    use personafix_core::model::{
        attributes::Metatype,
        details::{Media, Portrait},
        items::OwnedItem,
    };
    use serde_json::json;

    async fn data() -> SqlitePool {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let url = format!("sqlite:{path}?mode=ro");
        SqlitePool::connect(&url).await.unwrap()
    }

    async fn add(pool: &SqlitePool, id: &str, kind: &str, name: &str, ess: &str) {
        let item = OwnedItem {
            id: format!("{id}-{name}"),
            kind: kind.to_string(),
            name: name.to_string(),
            data: json!({"name": name, "ess": ess}),
            ..Default::default()
        };
        let event = LedgerEvent::ItemAcquired {
            item: Box::new(item),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        if kind == critter::POWER {
            // Spirits are made with it.
            let mut db = pool.acquire().await.unwrap();
            return append_event(&mut db, id, &event).await.unwrap();
        }
        let events = [event];
        let game = data().await;
        check_events_db(pool, Some(&game), id, &events)
            .await
            .unwrap();
        apply_with_grants(pool, &game, id, &events).await.unwrap();
    }

    #[tokio::test]
    #[ignore = "needs game_data.db: run make migrate"]
    async fn a_cyberzombie_is_kept_and_a_spirit_moves_in() {
        let (pool, game) = (setup_test_db().await, data().await);
        crate::commands::campaign::create_campaign_db(&pool, "c", "C", "SR4")
            .await
            .unwrap();
        for id in ["zed", "ghost"] {
            create_character_db(&pool, id, "c", &Edition::SR4, id, &Metatype::Human, None)
                .await
                .unwrap();
        }
        assert!(make_cyberzombie_db(&pool, &game, "zed").await.is_err());
        let implant = changed::STIMULATOR;
        add(&pool, "zed", "cyberware/cyberwares", implant, "6.5").await;
        make_cyberzombie_db(&pool, &game, "zed").await.unwrap();
        let zed = get_character_db(&pool, "zed").await.unwrap();
        assert!(changed::is_zombie(&zed.base));
        assert_eq!(zed.computed_attributes.magic, Some(1));
        assert_eq!(zed.computed_attributes.essence, -50);
        assert!(make_cyberzombie_db(&pool, &game, "zed").await.is_err());

        assert!(possess_db(&pool, &game, "ghost", "zed").await.is_err());
        let karma = LedgerEvent::KarmaReceived {
            amount: 7,
            reason: "Run".to_string(),
            run_id: None,
        };
        let mut db = pool.acquire().await.unwrap();
        append_event(&mut db, "ghost", &karma).await.unwrap();
        drop(db);
        add(&pool, "ghost", "critterpowers/powers", "Possession", "").await;
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR".to_vec();
        png.extend([0, 0, 0, 1, 0, 0, 0, 1]);
        let picture = |contact: &str| Portrait {
            id: format!("picture of {contact}"),
            contact_id: contact.to_string(),
            media: Media::Png,
            data: png.clone(),
        };
        let seen = Extras {
            details: Details {
                height: "1.80 m".to_string(),
                description: "Scars".to_string(),
                background: "Secret".to_string(),
                ..Default::default()
            },
            portraits: vec![picture(""), picture("fixer")],
            chummer: Some(json!({})),
        };
        let mut db = pool.acquire().await.unwrap();
        save_extras(&mut db, "zed", &seen).await.unwrap();
        drop(db);
        let id = possess_db(&pool, &game, "ghost", "zed").await.unwrap();
        assert!(!game_master_only::marked(&pool).await.unwrap().contains(&id));
        for hidden in ["ghost", "zed"] {
            game_master_only::set_db(&pool, hidden, true).await.unwrap();
            let new = possess_db(&pool, &game, "ghost", "zed").await.unwrap();
            let marked = game_master_only::marked(&pool).await.unwrap();
            assert!(marked.contains(&new), "{hidden}");
            game_master_only::set_db(&pool, hidden, false)
                .await
                .unwrap();
        }
        // It looks like the vessel, whose past stays its own.
        let looks = load_extras_db(&pool, &id).await.unwrap();
        assert_eq!(looks.details.height, "1.80 m");
        assert_eq!(looks.details.description, "Scars");
        assert_eq!(looks.details.background, "");
        assert_eq!(looks.portraits.len(), 1);
        assert_eq!(looks.portraits[0].contact_id, "");
        assert_eq!(looks.chummer, None);
        let own = load_extras_db(&pool, "zed").await.unwrap();
        assert_eq!(own.portraits.len(), 2);
        let both = get_character_db(&pool, &id).await.unwrap();
        assert_eq!(both.base.name, "zed (Possessed)");
        assert_eq!(both.total_karma_earned - both.total_karma_spent, 7);
        assert!(both.base.items.iter().any(|i| i.name == implant));
        assert!(both.base.items.iter().any(changed::is_immune));
    }
}
