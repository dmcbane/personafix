//! What the app does differently for SR6 characters.

use sqlx::SqlitePool;
use tauri::State;

use personafix_core::engine::{
    people::{contacts, reputation},
    sr6,
    sr6_arts::brought,
    sr6_learning,
    sr6_magic::spells,
    sr6_matrix,
};
use personafix_core::model::{
    character::{CharacterDraft, ComputedCharacter},
    edition::Edition,
    sr6_life::LifePathModule,
};
use personafix_core::rules::{sr6::SR6Rules, sr6_life_path, traits::CharacterRules};
use personafix_core::say;
use personafix_data::{
    skills,
    sr6::{QualityList, qualities, settle},
    sr6_arts::{StepOffer, steps},
    sr6_edge::{self, EdgeUse},
    sr6_life, sr6_matrix as sr6_matrix_data,
    sr6_objects::{self, ObjectKind},
    sr6_refresh::{refresh, refresh_spells},
    sr6_shop,
};

use super::{
    character::{DraftReview, show_character},
    get_game_pool,
};
use crate::error::AppError;
use crate::state::AppState;

async fn with_learning(
    mut c: ComputedCharacter,
    game: Option<&SqlitePool>,
    creation: bool,
) -> Result<ComputedCharacter, AppError> {
    let facts = match game {
        Some(pool) => skills::facts(pool, Edition::SR6).await?,
        None => vec![],
    };
    if facts.is_empty() {
        c.unapplied.push(say!(
            "The other skills, and what karma can raise: the SR6 game data isn't loaded"
        ));
    }
    c.pools = sr6::pools(&c, &facts);
    sr6::arm(&mut c);
    let matrix = match game {
        Some(pool) => sr6_matrix_data::facts(pool).await?,
        None => Default::default(),
    };
    if matrix.actions.is_empty() && !facts.is_empty() {
        c.unapplied.push(say!(
            "Matrix actions: this game data was made without them. Build it again"
        ));
    }
    sr6_matrix::connect(&mut c, &facts, &matrix);
    c.learning = sr6_learning::of(&c, &facts, creation);
    Ok(c)
}

/// The numbers that follow from what it has; what came from its history stays.
fn recalculated(c: ComputedCharacter) -> ComputedCharacter {
    let mut now = SR6Rules.apply_improvements(&c.base, &c.active_improvements);
    let history = c.validation_errors.into_iter();
    now.validation_errors
        .extend(history.filter(|e| e.field == "ledger"));
    ComputedCharacter {
        condition: c.condition,
        total_karma_earned: c.total_karma_earned,
        total_karma_spent: c.total_karma_spent,
        nuyen: c.nuyen,
        initiation_grade: c.initiation_grade,
        submersion_grade: c.submersion_grade,
        ..now
    }
}

/// The character with its dice pools and what karma can raise.
pub async fn with_pools(
    mut c: ComputedCharacter,
    game: Option<&SqlitePool>,
) -> Result<ComputedCharacter, AppError> {
    if let Some(game) = game {
        let spells = refresh_spells(game, &mut c.base.spells).await?;
        if refresh(game, &mut c.base.items, &mut c.base.qualities).await? || spells {
            c = recalculated(c);
        }
    }
    with_learning(c, game, false).await
}

/// Gives the draft the qualities of its metatype, then checks it.
pub async fn review(
    game: Option<&SqlitePool>,
    mut draft: CharacterDraft,
) -> Result<DraftReview, AppError> {
    let notes = match game {
        Some(game) => {
            let notes = settle(game, &mut draft).await?;
            refresh(game, &mut draft.items, &mut draft.qualities).await?;
            refresh_spells(game, &mut draft.spells).await?;
            notes
        }
        None => vec![],
    };
    let facts = match game {
        Some(game) => skills::facts(game, Edition::SR6).await?,
        None => vec![],
    };
    let life = sr6_life_path::apply(&mut draft, &facts);
    brought::settle(&mut draft);
    let now = SR6Rules.apply_improvements(&draft.as_base(), &[]);
    let now = with_learning(now, game, true).await?;
    let mut sr6_magic = now.sr6.and_then(|s| s.magic);
    if let Some(magic) = &mut sr6_magic {
        magic.start = Some(spells::start(&draft));
    }
    let mut unapplied = now.unapplied;
    unapplied.extend(notes);
    Ok(DraftReview {
        contact_costs: contacts::costs(&draft),
        natural_magic: None,
        contacts: draft.contacts.clone(),
        knowledge_skills: Some(draft.knowledge_skills.clone()),
        errors: SR6Rules.validate_creation(&draft),
        budget: SR6Rules.budget(&draft),
        essence: draft.essence().essence.0,
        free_skill_rating: 0,
        free_groups: None,
        free_skill_names: None,
        item_costs: draft.item_costs(),
        unapplied,
        learning: now.learning,
        native_languages: 1,
        qualities: draft.qualities,
        adept_powers: draft.adept_powers,
        spells: draft.spells,
        items: draft.items,
        magic: Default::default(),
        resonance: Default::default(),
        critter: Default::default(),
        uncounted: Default::default(),
        sr6_magic,
        other_books: vec![],
        rules: Default::default(),
        life,
    })
}

/// The qualities to choose from with their prices, and those that can't be chosen.
#[tauri::command]
pub async fn list_sr6_qualities(state: State<'_, AppState>) -> Result<QualityList, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(qualities(&pool).await?)
}

/// The steps of quality paths that the character can take now.
#[tauri::command]
pub async fn list_sr6_path_steps(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<StepOffer>, AppError> {
    let now = show_character(&state, &character_id).await?;
    let pool = get_game_pool(&state).await?;
    Ok(steps(&pool, &now.base, reputation::heat(&now)).await?)
}

/// The modules that a life path is made of.
#[tauri::command]
pub async fn list_sr6_life_modules(
    state: State<'_, AppState>,
) -> Result<Vec<LifePathModule>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(sr6_life::modules(&pool).await?)
}

/// The complex forms, echoes and sprites there are.
#[tauri::command]
pub async fn list_sr6_resonance(
    state: State<'_, AppState>,
) -> Result<sr6_matrix_data::ResonanceList, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(sr6_matrix_data::resonance(&pool).await?)
}

/// Kinds of lifeless things, and how they resist magic.
#[tauri::command]
pub async fn list_sr6_objects(state: State<'_, AppState>) -> Result<Vec<ObjectKind>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(sr6_objects::kinds(&pool).await?)
}

/// The name of the formula that can be bought for any focus.
#[tauri::command]
pub async fn sr6_focus_formula(state: State<'_, AppState>) -> Result<Option<String>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(sr6_shop::focus_formula(&pool).await?)
}

/// What Edge can be spent on.
#[tauri::command]
pub async fn list_sr6_edge(state: State<'_, AppState>) -> Result<Vec<EdgeUse>, AppError> {
    let pool = get_game_pool(&state).await?;
    Ok(sr6_edge::uses(&pool).await?)
}

#[cfg(test)]
mod tests {
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{
        add_character_db, get_character_db, review_draft_db, with_pools,
    };
    use crate::commands::import_export::{export_character_json_db, import_character_json_db};
    use crate::commands::ledger::{apply_with_grants, check_events_db};
    use crate::commands::test_support::setup_test_db;
    use personafix_core::ledger::events::LedgerEvent;
    use personafix_core::model::{
        character::{CharacterDraft, ComputedCharacter},
        condition::Condition,
        items::OwnedItem,
    };
    use serde_json::json;

    /// Invented limits, priorities and numbers.
    fn draft() -> CharacterDraft {
        serde_json::from_value(json!({
            "name": "Digger", "edition": "SR6", "metatype": "Mole",
            "racial_limits": {
                "metatype": "Mole", "edition": "SR6", "body": [1, 9], "agility": [1, 6],
                "reaction": [1, 6], "strength": [1, 6], "willpower": [1, 6], "logic": [1, 6],
                "intuition": [1, 6], "charisma": [1, 6], "edge": [1, 5],
                "priority": [{"level": "A", "special_points": 4, "karma": 0}],
            },
            "build": {
                "name": "Priority", "method": "Priority", "points": 50, "sum_to_ten": 10,
                "priority_array": ["A", "B", "C", "D", "E"], "quality_limit": 20,
                "contact_multiplier": 6, "resources": {"D": 700},
                "sr6": {
                    "attribute_points": {"B": 14}, "skill_points": {"C": 9},
                    "talents": {"E": []},
                },
            },
            "purchases": {"attribute_adjusted": {"body": 2}},
            "attributes": {"body": 3, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1,
                "logic": 1, "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
                "magic": null, "resonance": null},
            "skills": [{"id": "Dig", "name": "Dig", "linked_attribute": "BOD", "group": null,
                "rating": 2, "specializations": []}],
            "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [],
            "priority_selection": {"metatype": "A", "attributes": "B", "skills": "C",
                "resources": "D", "magic_or_resonance": "E"},
            "creation_points_spent": 0, "nuyen_spent": 0,
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn a_character_survives_saving_and_learns_in_play() {
        let game = setup_test_db().await;
        for (kind, data) in [
            ("metatypes/metatypes", json!({"name": "Mole"})),
            (
                "skills/skills",
                json!({"name": "Dig", "attribute": "BOD", "untrained": true}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '', ?)",
            )
            .bind(kind)
            .bind(kind)
            .bind(data["name"].as_str())
            .bind(data.to_string())
            .execute(&game)
            .await
            .unwrap();
        }
        let review = review_draft_db(Some(&game), draft()).await.unwrap();
        let fatal = review
            .errors
            .iter()
            .filter(|e| format!("{:?}", e.severity) == "Error");
        assert_eq!(fatal.count(), 0, "{:?}", review.errors);
        assert_eq!(review.learning.skills[0].most, 6);

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR6")
            .await
            .unwrap();
        let mut base = draft().as_base();
        (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        let earned = LedgerEvent::KarmaReceived {
            amount: 40,
            reason: String::new(),
            run_id: None,
        };
        add_character_db(&pool, &base, &[earned]).await.unwrap();
        let raise = |from, karma_cost| LedgerEvent::SkillImproved {
            skill_name: "Dig".to_string(),
            subject: String::new(),
            from,
            to: from + 1,
            karma_cost,
            linked_attribute: None,
        };
        let refused = check_events_db(&pool, Some(&game), "ch1", &[raise(2, 6)]).await;
        assert!(refused.is_err());
        let events = [raise(2, 15), raise(3, 20)];
        check_events_db(&pool, Some(&game), "ch1", &events)
            .await
            .unwrap();
        apply_with_grants(&pool, &game, "ch1", &events)
            .await
            .unwrap();

        // Reopened without the game data, everything it was built with is still there.
        let c = get_character_db(&pool, "ch1").await.unwrap();
        let c = with_pools(c, None).await.unwrap();
        assert_eq!((c.total_karma_earned, c.total_karma_spent), (40, 35));
        assert_eq!(c.base.purchases.attribute_adjusted["body"], 2);
        assert_eq!(c.base.build, draft().build);
        assert_eq!(c.pools.skills.len(), 1);
        assert_eq!(c.pools.skills[0].pool, Some(7));
        assert!(c.pools.limits.is_empty() && c.arms.weapons.is_empty());
        assert_eq!(c.sr6.unwrap().minor_actions, 2);
    }

    /// Something bought with game data that didn't say yet what it does.
    #[tokio::test]
    async fn gear_bought_earlier_works_with_newer_game_data() {
        let game = setup_test_db().await;
        let now = json!({"name": "Vest", "cost": 90, "effects": {"defenseRating": 3}});
        sqlx::query(
            "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
             VALUES ('SR6', 'gear/gears', 'vest', 'Vest', '', '', '', ?)",
        )
        .bind(now.to_string())
        .execute(&game)
        .await
        .unwrap();
        let mut draft = draft();
        draft.items = vec![
            serde_json::from_value(json!({
                "id": "1", "kind": "gear/gears", "catalog_id": "vest", "name": "Vest",
                "data": {"name": "Vest", "cost": 50},
            }))
            .unwrap(),
        ];
        let review = review_draft_db(Some(&game), draft.clone()).await.unwrap();
        assert_eq!(review.items[0].data["effects"], now["effects"]);
        assert_eq!(review.item_costs["1"], 50.0);

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR6")
            .await
            .unwrap();
        let mut base = draft.as_base();
        (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        let start = LedgerEvent::NuyenReceived {
            amount: 700,
            reason: String::new(),
            run_id: None,
        };
        add_character_db(&pool, &base, &[start]).await.unwrap();
        let before = get_character_db(&pool, "ch1").await.unwrap();
        let after = with_pools(before.clone(), Some(&game)).await.unwrap();
        assert_eq!(after.base.items[0].data["effects"], now["effects"]);
        assert_eq!(after.nuyen, before.nuyen);
        let defense = |c: ComputedCharacter| c.sr6.unwrap().defense_rating;
        assert_eq!(defense(after), defense(before) + 3);
    }

    /// SR6 characters move between computers as JSON, as Chummer has no files for them.
    #[tokio::test]
    async fn a_json_file_holds_the_whole_character() {
        let pool = setup_test_db().await;
        for id in ["c1", "c2"] {
            create_campaign_db(&pool, id, "Campaign", "SR6")
                .await
                .unwrap();
        }
        let mut base = draft().as_base();
        (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        let hurt: Condition = serde_json::from_value(json!({
            "physical": 2, "edge_spent": 1, "sr6_matrix": {"overwatch": 5},
        }))
        .unwrap();
        let events = [
            LedgerEvent::KarmaReceived {
                amount: 9,
                reason: String::new(),
                run_id: None,
            },
            LedgerEvent::ConditionChanged {
                now: Box::new(hurt),
            },
        ];
        add_character_db(&pool, &base, &events).await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.json");
        let path = path.to_str().unwrap();
        export_character_json_db(&pool, "ch1", path).await.unwrap();
        let id = import_character_json_db(&pool, "c2", path).await.unwrap();

        let before = get_character_db(&pool, "ch1").await.unwrap();
        let mut after = get_character_db(&pool, &id).await.unwrap();
        assert_eq!(after.base.campaign_id, "c2");
        assert_eq!(after.condition.sr6_matrix.overwatch, 5);
        (after.base.id, after.base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        let json = |c| serde_json::to_value(c).unwrap();
        assert_eq!(json(after), json(before));
    }

    #[tokio::test]
    async fn a_life_path_survives_saving() {
        let game = setup_test_db().await;
        for (kind, data) in [
            ("metatypes/metatypes", json!({"name": "Mole"})),
            (
                "skills/skills",
                json!({"name": "Dig", "attribute": "BOD", "untrained": true}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '', ?)",
            )
            .bind(kind)
            .bind(kind)
            .bind(data["name"].as_str())
            .bind(data.to_string())
            .execute(&game)
            .await
            .unwrap();
        }
        let mut data = serde_json::to_value(draft()).unwrap();
        data["skills"] = json!([]);
        data["priority_selection"] = json!(null);
        data["build"]["method"] = json!("LifeModules");
        data["build"]["sr6"] = json!(null);
        data["build"]["sr6_method"] = json!({"LifePath": {
            "talents": [], "attribute_start": 1, "high_attribute_start": 2, "mundane_edge": 1,
            "childhood_skills": ["Dig"], "childhood_picks": 1, "childhood_rank": 1,
            "strongest_rank": 2, "strongest_childhood_rank": 3, "best_attribute": 4,
            "nuyen": 900, "contact_types": ["Miner"], "contact_points": 2, "modules": 1,
        }});
        let step = json!({
            "module": {"name": "Miner", "choices": [
                {"choose": 1, "bonus": 1, "options": [{"skill": "Dig"}, "attribute"]},
            ]},
            "picks": [[{"skill": "Dig"}]],
        });
        data["purchases"] = json!({"sr6": {"life": {
            "native_language": "Molish", "home": "Shaft 9", "childhood_skills": ["Dig"],
            "strongest_skill": "Dig", "best_attribute": "body",
            "contacts": [{"id": "1", "name": "Bo"}],
            "first_contact": [{"contact": "1", "connection": 1, "loyalty": 1, "kind": "Miner"}],
            "steps": [step],
        }}});
        let mut draft: CharacterDraft = serde_json::from_value(data).unwrap();
        let review = review_draft_db(Some(&game), draft.clone()).await.unwrap();
        let fatal = review.errors.iter();
        let fatal = fatal.filter(|e| format!("{:?}", e.severity) == "Error");
        assert_eq!(fatal.count(), 0, "{:?}", review.errors);
        // The screen takes over what follows from the life.
        let life = review.life.unwrap();
        assert_eq!((life.attributes.body, life.skills[0].rating), (6, 4));
        draft.attributes = life.attributes;
        draft.skills = life.skills;
        draft.knowledge_skills = life.knowledge_skills;
        draft.contacts = life.contacts;
        draft.purchases.sr6.life = Some(life.life);

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR6")
            .await
            .unwrap();
        let mut base = draft.as_base();
        (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        add_character_db(&pool, &base, &[]).await.unwrap();
        let c = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(c.base.purchases, base.purchases);
        assert_eq!(c.base.contacts, base.contacts);
        assert_eq!(c.base.build, base.build);
        assert_eq!(c.base.attributes.body, 6);

        // It learns in play, and moves to another campaign with its life.
        let raise = [
            LedgerEvent::KarmaReceived {
                amount: 30,
                reason: String::new(),
                run_id: None,
            },
            LedgerEvent::SkillImproved {
                skill_name: "Dig".to_string(),
                subject: String::new(),
                from: 4,
                to: 5,
                karma_cost: 25,
                linked_attribute: None,
            },
        ];
        check_events_db(&pool, Some(&game), "ch1", &raise)
            .await
            .unwrap();
        apply_with_grants(&pool, &game, "ch1", &raise)
            .await
            .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.json");
        let path = path.to_str().unwrap();
        export_character_json_db(&pool, "ch1", path).await.unwrap();
        create_campaign_db(&pool, "c2", "Campaign", "SR6")
            .await
            .unwrap();
        let id = import_character_json_db(&pool, "c2", path).await.unwrap();
        let copy = get_character_db(&pool, &id).await.unwrap();
        assert_eq!(copy.base.purchases, base.purchases);
        assert_eq!(copy.base.skills[0].rating, 5);
    }

    #[tokio::test]
    async fn gear_is_paid_for_once() {
        let thing = |id: &str, cost: i64| -> OwnedItem {
            serde_json::from_value(json!({
                "id": id, "kind": "gear/gears", "name": id, "data": {"cost": cost},
            }))
            .unwrap()
        };
        let mut draft = draft();
        draft.items = vec![thing("Stool", 300)];
        let mut plate = thing("Plate", 200);
        plate.kind = "cyberware/cyberwares".to_string();
        plate.data["ess"] = json!(0.7);
        draft.items.push(plate);
        let review = review_draft_db(None, draft.clone()).await.unwrap();
        assert_eq!(review.item_costs["Stool"], 300.0);
        assert_eq!(review.essence, 530);
        let spent = review.budget.iter().find(|b| b.key == "resources").unwrap();
        assert_eq!(spent.spent, 500);

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR6")
            .await
            .unwrap();
        let mut base = draft.as_base();
        (base.id, base.campaign_id) = ("ch1".to_string(), "c1".to_string());
        let start = LedgerEvent::NuyenReceived {
            amount: 1_000,
            reason: String::new(),
            run_id: None,
        };
        add_character_db(&pool, &base, &[start]).await.unwrap();
        let bought = LedgerEvent::ItemAcquired {
            item: Box::new(thing("Lamp", 50)),
            parent_id: None,
            nuyen: 50,
            karma: 0,
        };
        let sold = LedgerEvent::ItemRemoved {
            item_id: "Stool".to_string(),
            item_name: "Stool".to_string(),
            nuyen: 20,
            reason: "Sold".to_string(),
        };
        let events = [bought, sold];
        check_events_db(&pool, None, "ch1", &events).await.unwrap();
        apply_with_grants(&pool, &pool, "ch1", &events)
            .await
            .unwrap();
        let c = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(c.nuyen, 970);
        let names: Vec<_> = c.base.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Plate", "Lamp"]);
    }
}
