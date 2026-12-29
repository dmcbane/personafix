use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use sqlx::{FromRow, SqliteConnection, SqlitePool};
use tauri::State;

use personafix_core::engine::{
    actions, ai, arms,
    books::{self, OtherBook},
    critter::{self, CritterPowers},
    drugs, knowledge,
    learning::{self, Learning},
    magic::{self, Magic},
    matrix, movement, natural_magic, people, pools,
    qualities::{Uncounted, uncounted},
    resonance::{self, Resonance},
    sheet,
    sr6_magic::Sr6Magic,
    two_forms, vehicles,
};
use personafix_core::ledger::{events::LedgerEvent, projection};
use personafix_core::model::said::Said;
use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    build::{Budget, BuildMethod},
    character::{CharacterBase, CharacterDraft, CharacterSummary, ComputedCharacter},
    contacts::Contact,
    details::Extras,
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, Spell},
    qualities::Quality,
    skills::KnowledgeSkill,
    validation::ValidationError,
};
use personafix_core::rules::{
    career::{StartingBalance, starting_balance},
    sr5_priority,
    sr6_life_path::LifeResult,
};
use personafix_core::say;
use personafix_data::{
    grants, layer,
    metatypes::{self, Race},
    skills,
};

use super::details;
use super::game_master_only;
use super::house_rules::game_of;
use super::ledger::{append_event_at, get_ledger_db};
use super::metatypes::get_racial_limits_for;
use super::{get_pool, parse_edition, rules_for_edition, sr6};
use crate::error::AppError;
use crate::state::AppState;

fn read_limits(json: Option<String>) -> Result<Option<RacialLimits>, AppError> {
    Ok(json.as_deref().map(serde_json::from_str).transpose()?)
}

pub async fn list_characters_db(
    pool: &SqlitePool,
    campaign_id: &str,
) -> Result<Vec<CharacterSummary>, AppError> {
    let rows: Vec<(String, String, String, String, Option<String>)> =
        sqlx::query_as("SELECT c.id, c.name, c.edition, cb.metatype, cb.racial_limits_json FROM characters c JOIN character_base cb ON c.id = cb.character_id WHERE c.campaign_id = ?")
            .bind(campaign_id)
            .fetch_all(pool)
            .await?;

    let marked = game_master_only::marked(pool).await?;
    // Unreadable rows are errors: guessing an edition or metatype would misreport the character.
    rows.into_iter()
        .map(|(id, name, edition, metatype, limits)| {
            let limits = read_limits(limits)?;
            let critter = limits.as_ref().and_then(|l| l.critter.as_ref());
            Ok(CharacterSummary {
                gm_only: marked.contains(&id),
                id,
                name,
                edition: parse_edition(&edition)?,
                metatype: Metatype::from(metatype.as_str()),
                owner: critter.and_then(|c| c.owner.clone()),
                metavariant: limits.and_then(|l| l.metavariant),
                total_karma: 0,
            })
        })
        .collect()
}

async fn create_character(
    db: &mut SqliteConnection,
    id: &str,
    campaign_id: &str,
    edition: &Edition,
    name: &str,
    metatype: &Metatype,
    racial_limits: Option<&RacialLimits>,
) -> Result<CharacterSummary, AppError> {
    let limits = match racial_limits {
        Some(limits) => limits.clone(),
        None => get_racial_limits_for(edition, metatype)?,
    };
    let limits_json = racial_limits.map(serde_json::to_string).transpose()?;

    let attributes = Attributes {
        body: limits.body.0,
        agility: limits.agility.0,
        reaction: limits.reaction.0,
        strength: limits.strength.0,
        willpower: limits.willpower.0,
        logic: limits.logic.0,
        intuition: limits.intuition.0,
        charisma: limits.charisma.0,
        edge: limits.edge.0,
        essence: 600,
        magic: None,
        resonance: None,
        depth: None,
    };

    let edition_str = edition.to_string();
    let metatype_str = metatype.to_string();
    let attributes_json = serde_json::to_string(&attributes)?;

    sqlx::query("INSERT INTO characters (id, campaign_id, edition, name) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(campaign_id)
        .bind(&edition_str)
        .bind(name)
        .execute(&mut *db)
        .await?;

    sqlx::query(
        "INSERT INTO character_base (character_id, metatype, attributes_json, racial_limits_json) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(id)
    .bind(&metatype_str)
    .bind(&attributes_json)
    .bind(&limits_json)
    .execute(&mut *db)
    .await?;

    Ok(CharacterSummary {
        id: id.to_string(),
        name: name.to_string(),
        edition: *edition,
        metatype: metatype.clone(),
        metavariant: limits.metavariant,
        owner: None,
        gm_only: false,
        total_karma: 0,
    })
}

#[cfg(test)]
pub async fn create_character_db(
    pool: &SqlitePool,
    id: &str,
    campaign_id: &str,
    edition: &Edition,
    name: &str,
    metatype: &Metatype,
    racial_limits: Option<&RacialLimits>,
) -> Result<CharacterSummary, AppError> {
    let mut db = pool.acquire().await?;
    create_character(
        &mut db,
        id,
        campaign_id,
        edition,
        name,
        metatype,
        racial_limits,
    )
    .await
}

/// A character as it was at creation, before its history.
pub async fn get_character_base_db(pool: &SqlitePool, id: &str) -> Result<CharacterBase, AppError> {
    let (edition_str, name, campaign_id, metatype_str): (String, String, String, String) =
        sqlx::query_as(
            "SELECT c.edition, c.name, c.campaign_id, cb.metatype \
             FROM characters c JOIN character_base cb ON c.id = cb.character_id \
             WHERE c.id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::not_found("character", id))?;

    let edition = parse_edition(&edition_str)?;
    let metatype = Metatype::from(metatype_str.as_str());

    // Load all JSON columns from character_base
    #[derive(FromRow)]
    struct CharacterBaseRow {
        racial_limits_json: Option<String>,
        build_json: Option<String>,
        purchases_json: Option<String>,
        attributes_json: String,
        skills_json: String,
        skill_groups_json: String,
        knowledge_skills_json: String,
        qualities_json: String,
        augmentations_json: String,
        spells_json: String,
        adept_powers_json: String,
        complex_forms_json: String,
        contacts_json: String,
        weapons_json: String,
        armor_json: String,
        gear_json: String,
        vehicles_json: String,
        items_json: Option<String>,
        priority_selection_json: Option<String>,
        magic_tradition: Option<String>,
        tradition_name: Option<String>,
        notes: String,
    }

    let row: CharacterBaseRow = sqlx::query_as(
        "SELECT racial_limits_json, build_json, purchases_json, attributes_json, skills_json, skill_groups_json, knowledge_skills_json, \
             qualities_json, augmentations_json, spells_json, adept_powers_json, \
             complex_forms_json, contacts_json, weapons_json, armor_json, gear_json, \
             vehicles_json, items_json, priority_selection_json, magic_tradition, tradition_name, notes \
             FROM character_base WHERE character_id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await?;

    Ok(CharacterBase {
        id: id.to_string(),
        campaign_id,
        name,
        edition,
        metatype,
        racial_limits: read_limits(row.racial_limits_json)?,
        build: row
            .build_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?,
        purchases: row
            .purchases_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or_default(),
        attributes: serde_json::from_str(&row.attributes_json)?,
        skills: serde_json::from_str(&row.skills_json)?,
        skill_groups: serde_json::from_str(&row.skill_groups_json)?,
        knowledge_skills: serde_json::from_str(&row.knowledge_skills_json)?,
        qualities: serde_json::from_str(&row.qualities_json)?,
        augmentations: serde_json::from_str(&row.augmentations_json)?,
        spells: serde_json::from_str(&row.spells_json)?,
        adept_powers: serde_json::from_str(&row.adept_powers_json)?,
        complex_forms: serde_json::from_str(&row.complex_forms_json)?,
        contacts: serde_json::from_str(&row.contacts_json)?,
        weapons: serde_json::from_str(&row.weapons_json)?,
        armor: serde_json::from_str(&row.armor_json)?,
        gear: serde_json::from_str(&row.gear_json)?,
        vehicles: serde_json::from_str(&row.vehicles_json)?,
        items: row
            .items_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or_default(),
        priority_selection: row
            .priority_selection_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?,
        magic_tradition: row
            .magic_tradition
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?,
        tradition_name: row.tradition_name,
        notes: row.notes,
        essence_hole: 0,
    })
}

pub async fn get_character_db(pool: &SqlitePool, id: &str) -> Result<ComputedCharacter, AppError> {
    let base = get_character_base_db(pool, id).await?;
    let events = get_ledger_db(pool, id).await?;
    let rules = rules_for_edition(&base.edition)?;
    let computed = projection::project(&base, &events, rules.as_ref());

    Ok(computed)
}

/// The character with its dice pools and weapons, for which the game data has the skills and
/// ranges.
pub async fn with_pools(
    mut computed: ComputedCharacter,
    game: Option<&SqlitePool>,
) -> Result<ComputedCharacter, AppError> {
    let animal = match computed.as_animal.take() {
        Some(animal) => Some(Box::pin(filled(*animal, game)).await?),
        None => None,
    };
    let computed = Box::pin(filled(computed, game)).await?;
    Ok(two_forms::joined(computed, animal))
}

async fn filled(
    mut computed: ComputedCharacter,
    game: Option<&SqlitePool>,
) -> Result<ComputedCharacter, AppError> {
    match computed.base.edition {
        Edition::SR4 | Edition::SR5 => {}
        // What follows would give it SR5's skills, unarmed attack and monitors.
        Edition::SR6 => return sr6::with_pools(computed, game).await,
    }
    let facts = match game {
        Some(pool) => skills::facts(pool, computed.base.edition).await?,
        None => {
            computed.unapplied.push(say!(
                "Skills learned as a group or not at all: the game data isn't loaded"
            ));
            vec![]
        }
    };
    computed.pools = pools::of(&computed, &facts);
    computed.magic = magic::of(&computed);
    computed.resonance = resonance::of(&computed);
    let weapons = match game {
        Some(pool) => {
            let needed = arms::needed(&computed);
            personafix_data::arms::facts(pool, computed.base.edition, &needed).await?
        }
        None => Default::default(),
    };
    computed.arms = arms::of(&computed, &weapons);
    computed.vehicles = vehicles::of(&computed, &weapons);
    computed.learning = learning::of(&computed, &facts);
    let facts = match game {
        Some(pool) => personafix_data::matrix::facts(pool, computed.base.edition).await?,
        None => Default::default(),
    };
    computed.matrix = matrix::of(&computed, &facts);
    if let Some(pool) = game {
        let all = personafix_data::actions::listed(pool, computed.base.edition).await?;
        computed.actions = actions::of(&computed, &all);
    }
    computed.drugs = drugs::of(&computed);
    computed.critter = critter::of(&computed);
    ai::settle(&mut computed);
    if let Some(pool) = game {
        let base = &computed.base;
        match metatypes::rates(pool, base.edition, Race::of(base)).await {
            Ok(rates) => computed.movement = movement::of(&computed, &rates),
            Err(e) => computed.unapplied.push(e.problem()?),
        }
    }
    Ok(computed)
}

/// What the app shows for a saved character.
pub async fn show_character(
    state: &State<'_, AppState>,
    id: &str,
) -> Result<ComputedCharacter, AppError> {
    let computed = get_character_db(&get_pool(state).await?, id).await?;
    let base = &computed.base;
    let game = game_of(state, base.edition, base.build.as_ref()).await?;
    let mut computed = with_pools(computed, game.as_ref()).await?;
    if let Some(game) = game {
        let more = layer::others(&game, &computed.base).await?;
        computed.other_books.extend(more);
    }
    Ok(computed)
}

/// What the builder shows about a draft.
#[derive(Debug, Clone, Serialize)]
pub struct DraftReview {
    pub errors: Vec<ValidationError>,
    pub budget: Vec<Budget>,
    /// Essence left, in hundredths.
    pub essence: i32,
    /// Rating of the skills that come free with an SR5 magic priority.
    pub free_skill_rating: u8,
    /// The skill groups one of which comes free with it, and its rating.
    pub free_groups: Option<(Vec<String>, u8)>,
    /// The only skills that can come free with it. None: it doesn't name them.
    pub free_skill_names: Option<Vec<String>>,
    /// Price of each item, parts included, by its id. Ones without a price are among the errors.
    pub item_costs: HashMap<String, f64>,
    /// Bonuses that aren't applied yet.
    pub unapplied: Vec<Said>,
    /// Its qualities, with those that come with its metatype and belongings.
    pub qualities: Vec<Quality>,
    /// Which skills it can learn, how far, and what to specialize in.
    pub learning: Learning,
    /// How many languages it can have spoken from childhood.
    pub native_languages: usize,
    /// Its powers, spells and items, with those that come with something else.
    pub adept_powers: Vec<AdeptPower>,
    pub spells: Vec<Spell>,
    pub items: Vec<OwnedItem>,
    /// Its contacts, with those that come with a quality.
    pub contacts: Vec<Contact>,
    /// SR6: what it knows, with what its qualities taught it. None: as it was.
    pub knowledge_skills: Option<Vec<KnowledgeSkill>>,
    /// What each of them costs, by its id.
    pub contact_costs: HashMap<String, i32>,
    /// Least and most of the Magic it has by nature. None: it has none, or a talent instead.
    pub natural_magic: Option<(u8, u8)>,
    pub magic: Magic,
    pub resonance: Resonance,
    pub critter: CritterPowers,
    pub uncounted: Uncounted,
    /// SR6 only. None: not Awakened.
    pub sr6_magic: Option<Sr6Magic>,
    /// What it has from books that aren't in use.
    pub other_books: Vec<OtherBook>,
    /// What the table's rules, or else the rulebook's, say.
    pub rules: BTreeMap<personafix_core::model::rule_table::Rule, i32>,
    /// SR6: what follows from a life path.
    pub life: Option<LifeResult>,
}

/// Check a character draft with its edition's rules, and total up what it has spent.
pub fn review_draft_with_rules(draft: &CharacterDraft) -> Result<DraftReview, AppError> {
    let rules = rules_for_edition(&draft.edition)?;
    let priority = match draft.edition {
        Edition::SR5 => draft.priority_selection.as_ref(),
        Edition::SR4 | Edition::SR6 => None,
    };
    let free_skill_rating = priority.map_or(0, |p| {
        sr5_priority::free_skills_of(p.magic_or_resonance, draft).1
    });
    Ok(DraftReview {
        errors: rules.validate_creation(draft),
        budget: rules.budget(draft),
        essence: draft.essence().essence.0,
        free_skill_rating,
        free_groups: priority
            .and_then(|p| sr5_priority::free_groups_of(p.magic_or_resonance, draft)),
        free_skill_names: priority
            .and_then(|p| sr5_priority::free_skill_names(p.magic_or_resonance, draft))
            .map(<[String]>::to_vec),
        item_costs: draft.item_costs(),
        unapplied: sheet::compute(&draft.as_base(), draft.racial_limits.as_ref()).unapplied,
        qualities: draft.qualities.clone(),
        learning: Learning::default(),
        native_languages: knowledge::native_languages(
            &learning::effects_of(draft),
            &draft.qualities,
            draft.edition,
        ),
        adept_powers: draft.adept_powers.clone(),
        spells: draft.spells.clone(),
        items: draft.items.clone(),
        knowledge_skills: None,
        contacts: draft.contacts.clone(),
        contact_costs: people::contacts::costs(draft),
        natural_magic: natural_magic::dormant(&draft.as_base()).map(|n| (n.start, n.max)),
        magic: Magic::default(),
        resonance: Resonance::default(),
        critter: CritterPowers::default(),
        uncounted: uncounted(draft),
        sr6_magic: None,
        other_books: vec![],
        rules: draft.rules().all(),
        life: None,
    })
}

/// Gives the draft the qualities that come with what it has, then checks it.
pub async fn review_draft_db(
    game: Option<&SqlitePool>,
    mut draft: CharacterDraft,
) -> Result<DraftReview, AppError> {
    if draft.edition == Edition::SR6 {
        return sr6::review(game, draft).await;
    }
    let rules = rules_for_edition(&draft.edition)?;
    let mut notes = vec![];
    if let Some(game) = game {
        let essence = draft.essence().essence;
        notes = grants::settle(game, &mut draft, essence.as_f64()).await?;
        skills::complete(game, &mut draft).await?;
    }
    let mut review = review_draft_with_rules(&draft)?;
    review.unapplied.extend(notes);
    let now = rules.apply_improvements(&draft.as_base(), &[]);
    if let Some(game) = game {
        let facts = skills::facts(game, draft.edition).await?;
        let karma = draft.edition != Edition::SR4
            || matches!(&draft.build, Some(b) if b.method == BuildMethod::Karma);
        review.learning = learning::at_creation(&now, &facts, karma);
    }
    let now = with_pools(now, game).await?;
    review.magic = now.magic;
    review.resonance = now.resonance;
    review.critter = now.critter;
    Ok(review)
}

/// What a finished draft takes into play; the player rolls the dice.
#[tauri::command]
pub async fn get_starting_balance(
    mut draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<StartingBalance, AppError> {
    if let Some(game) = game_of(&state, draft.edition, draft.build.as_ref()).await? {
        skills::complete(&game, &mut draft).await?;
    }
    let rules = rules_for_edition(&draft.edition)?;
    Ok(starting_balance(&draft, rules.as_ref()))
}

/// Save a finalized character base to the database (overwriting any existing base).
pub(super) async fn save_character_base(
    db: &mut SqliteConnection,
    base: &CharacterBase,
) -> Result<(), AppError> {
    let metatype_str = base.metatype.to_string();
    let limits_json = base
        .racial_limits
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let build_json = base.build.as_ref().map(serde_json::to_string).transpose()?;
    let purchases_json = serde_json::to_string(&base.purchases)?;
    let attributes_json = serde_json::to_string(&base.attributes)?;
    let skills_json = serde_json::to_string(&base.skills)?;
    let skill_groups_json = serde_json::to_string(&base.skill_groups)?;
    let knowledge_skills_json = serde_json::to_string(&base.knowledge_skills)?;
    let qualities_json = serde_json::to_string(&base.qualities)?;
    let augmentations_json = serde_json::to_string(&base.augmentations)?;
    let spells_json = serde_json::to_string(&base.spells)?;
    let adept_powers_json = serde_json::to_string(&base.adept_powers)?;
    let complex_forms_json = serde_json::to_string(&base.complex_forms)?;
    let contacts_json = serde_json::to_string(&base.contacts)?;
    let weapons_json = serde_json::to_string(&base.weapons)?;
    let armor_json = serde_json::to_string(&base.armor)?;
    let gear_json = serde_json::to_string(&base.gear)?;
    let vehicles_json = serde_json::to_string(&base.vehicles)?;
    let items_json = serde_json::to_string(&base.items)?;
    let priority_json = base
        .priority_selection
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let magic_tradition_json = base
        .magic_tradition
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;

    sqlx::query(
        "UPDATE character_base SET \
         metatype = ?, racial_limits_json = ?, build_json = ?, purchases_json = ?, attributes_json = ?, skills_json = ?, skill_groups_json = ?, \
         knowledge_skills_json = ?, \
         qualities_json = ?, augmentations_json = ?, spells_json = ?, adept_powers_json = ?, \
         complex_forms_json = ?, contacts_json = ?, weapons_json = ?, armor_json = ?, \
         gear_json = ?, vehicles_json = ?, items_json = ?, priority_selection_json = ?, magic_tradition = ?, \
         tradition_name = ?, notes = ? \
         WHERE character_id = ?",
    )
    .bind(&metatype_str)
    .bind(&limits_json)
    .bind(&build_json)
    .bind(&purchases_json)
    .bind(&attributes_json)
    .bind(&skills_json)
    .bind(&skill_groups_json)
    .bind(&knowledge_skills_json)
    .bind(&qualities_json)
    .bind(&augmentations_json)
    .bind(&spells_json)
    .bind(&adept_powers_json)
    .bind(&complex_forms_json)
    .bind(&contacts_json)
    .bind(&weapons_json)
    .bind(&armor_json)
    .bind(&gear_json)
    .bind(&vehicles_json)
    .bind(&items_json)
    .bind(&priority_json)
    .bind(&magic_tradition_json)
    .bind(&base.tradition_name)
    .bind(&base.notes)
    .bind(&base.id)
    .execute(db)
    .await?;

    Ok(())
}

#[cfg(test)]
pub async fn save_character_base_db(
    pool: &SqlitePool,
    base: &CharacterBase,
) -> Result<(), AppError> {
    let mut db = pool.acquire().await?;
    save_character_base(&mut db, base).await
}

/// Writes a new character with the history it starts with: all of it, or nothing.
pub async fn add_character_db(
    pool: &SqlitePool,
    base: &CharacterBase,
    history: &[LedgerEvent],
) -> Result<(), AppError> {
    add_played_character(pool, base, history, &[], &Extras::default()).await
}

/// `written` has when each event was written down, as far as that is known.
pub async fn add_played_character(
    pool: &SqlitePool,
    base: &CharacterBase,
    history: &[LedgerEvent],
    written: &[String],
    extras: &Extras,
) -> Result<(), AppError> {
    add_marked_character(pool, base, history, written, extras, false).await
}

/// `gm_only`: the players don't know of it, from the first moment on.
pub async fn add_marked_character(
    pool: &SqlitePool,
    base: &CharacterBase,
    history: &[LedgerEvent],
    written: &[String],
    extras: &Extras,
    gm_only: bool,
) -> Result<(), AppError> {
    let mut db = pool.begin().await?;
    create_character(
        &mut db,
        &base.id,
        &base.campaign_id,
        &base.edition,
        &base.name,
        &base.metatype,
        base.racial_limits.as_ref(),
    )
    .await?;
    save_character_base(&mut db, base).await?;
    for (i, event) in history.iter().enumerate() {
        append_event_at(&mut db, &base.id, event, written.get(i)).await?;
    }
    details::save_extras(&mut db, &base.id, extras).await?;
    game_master_only::set(&mut db, &base.id, gm_only).await?;
    db.commit().await?;
    Ok(())
}

// ============================================================
// Notes update
// ============================================================

pub async fn update_notes_db(
    pool: &SqlitePool,
    character_id: &str,
    notes: &str,
) -> Result<(), AppError> {
    sqlx::query("UPDATE character_base SET notes = ? WHERE character_id = ?")
        .bind(notes)
        .bind(character_id)
        .execute(pool)
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn update_notes(
    character_id: &str,
    notes: &str,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    update_notes_db(&pool, character_id, notes).await
}

pub async fn update_tradition_name_db(
    pool: &SqlitePool,
    character_id: &str,
    tradition_name: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query("UPDATE character_base SET tradition_name = ? WHERE character_id = ?")
        .bind(tradition_name)
        .bind(character_id)
        .execute(pool)
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn update_tradition_name(
    character_id: &str,
    tradition_name: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    update_tradition_name_db(&pool, character_id, tradition_name.as_deref()).await
}

#[tauri::command]
pub async fn list_characters(
    campaign_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<CharacterSummary>, AppError> {
    let pool = get_pool(&state).await?;
    list_characters_db(&pool, &campaign_id).await
}

#[tauri::command]
pub async fn get_character(
    id: String,
    state: State<'_, AppState>,
) -> Result<ComputedCharacter, AppError> {
    show_character(&state, &id).await
}

#[tauri::command]
pub async fn review_draft(
    draft: CharacterDraft,
    state: State<'_, AppState>,
) -> Result<DraftReview, AppError> {
    let game = game_of(&state, draft.edition, draft.build.as_ref()).await?;
    let mut review = review_draft_db(game.as_ref(), draft.clone()).await?;
    let base = draft.as_base();
    review.other_books = books::others(&base);
    if let Some(game) = game {
        let more = layer::others(&game, &base).await?;
        review.other_books.extend(more);
    }
    Ok(review)
}

/// Saves a finished draft. `base` has no id yet; `history` is what it starts play with.
#[tauri::command]
pub async fn save_new_character(
    mut base: CharacterBase,
    history: Vec<LedgerEvent>,
    state: State<'_, AppState>,
) -> Result<ComputedCharacter, AppError> {
    let pool = get_pool(&state).await?;
    base.id = uuid::Uuid::new_v4().to_string();
    add_character_db(&pool, &base, &history).await?;
    show_character(&state, &base.id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::test_support::{dryad, setup_test_db};
    use personafix_core::model::critter::{Critter, Owner};

    /// Every action of the game data is understood, and has a name to translate.
    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn sr5_fighters_know_what_they_can_do() {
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
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        let computed = with_pools(computed, Some(&game)).await.unwrap();
        for action in &computed.actions {
            assert_eq!(action.unread, "", "{}", action.name);
        }
        let shown: Vec<&str> = computed.actions.iter().map(|a| a.name.as_str()).collect();
        let known: Vec<&str> = actions::names().collect();
        let missing: Vec<_> = shown.iter().filter(|n| !known.contains(n)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
        for wanted in ["Full Defense", "Dodge", "Take Cover", "Counterstrike"] {
            assert!(shown.contains(&wanted), "{wanted}");
        }
    }

    #[tokio::test]
    async fn test_create_and_list_characters() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();

        // Create two characters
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
        create_character_db(
            &pool,
            "ch2",
            "c1",
            &Edition::SR5,
            "Adept",
            &Metatype::Elf,
            None,
        )
        .await
        .unwrap();

        let chars = list_characters_db(&pool, "c1").await.unwrap();
        assert_eq!(chars.len(), 2);
        assert_eq!(chars[0].name, "Runner");
        assert_eq!(chars[0].edition, Edition::SR4);
        assert_eq!(chars[1].name, "Adept");
        assert_eq!(chars[1].metatype, Metatype::Elf);
    }

    #[tokio::test]
    async fn test_create_character_sets_racial_minimum_attributes() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();

        // Create an Ork (SR4: BOD 4-9, STR 3-8)
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Ork Runner",
            &Metatype::Ork,
            None,
        )
        .await
        .unwrap();

        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.computed_attributes.body, 4); // Ork minimum
        assert_eq!(computed.computed_attributes.strength, 3); // Ork minimum
        assert_eq!(computed.computed_attributes.charisma, 1); // Ork CHA min
    }

    #[tokio::test]
    async fn a_critter_is_saved_with_its_owner() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        let mut limits = get_racial_limits_for(&Edition::SR4, &Metatype::Human).unwrap();
        limits.body = (9, 14);
        let owner = Owner {
            character_id: "mage".to_string(),
            item_id: "bound".to_string(),
        };
        limits.critter = Some(Critter {
            force: 5,
            owner: Some(owner.clone()),
            ..Default::default()
        });
        let beast = Metatype::from("Beast");
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Rex",
            &beast,
            Some(&limits),
        )
        .await
        .unwrap();
        let listed = list_characters_db(&pool, "c1").await.unwrap();
        // Whoever owned it may be gone.
        assert_eq!(listed[0].owner, Some(owner));
        let again = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(again.computed_attributes.body, 9);
        assert_eq!(again.base.racial_limits.unwrap().critter.unwrap().force, 5);
    }

    #[tokio::test]
    async fn every_character_has_an_unarmed_attack() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        let ork = Metatype::Ork;
        create_character_db(&pool, "ch1", "c1", &Edition::SR4, "Runner", &ork, None)
            .await
            .unwrap();
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        let weapons = with_pools(computed, None).await.unwrap().arms.weapons;
        assert_eq!(weapons.len(), 1);
        assert_eq!(weapons[0].name, "Unarmed Attack");
        assert!(!weapons[0].problems.is_empty()); // its numbers are in the game data
    }

    #[tokio::test]
    async fn test_get_character_computes_derived_stats() {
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

        let computed = get_character_db(&pool, "ch1").await.unwrap();

        // Human minimums: all 1, Edge 2. Body 1 → physical CM = 8 + ceil(1/2) = 9
        assert_eq!(computed.physical_condition_monitor, 9);
        // Willpower 1 → stun CM = 9
        assert_eq!(computed.stun_condition_monitor, 9);
        // Initiative: REA 1 + INT 1 = 2
        assert_eq!(computed.initiative, 2);
        // Full essence (no augmentations)
        assert_eq!(computed.computed_attributes.essence, 600);
    }

    #[tokio::test]
    async fn test_get_character_not_found() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();

        let result = get_character_db(&pool, "nonexistent").await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind, "not_found");
    }

    #[test]
    fn test_validate_draft_legal_sr4() {
        let draft = CharacterDraft {
            name: "Test".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 3,
                agility: 3,
                reaction: 3,
                strength: 3,
                willpower: 3,
                logic: 3,
                intuition: 3,
                charisma: 3,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            creation_points_spent: 0,
            nuyen_spent: 0,
        };
        let errors = review_draft_with_rules(&draft).unwrap().errors;
        let real_errors: Vec<_> = errors
            .iter()
            .filter(|e| e.severity == personafix_core::model::validation::ValidationSeverity::Error)
            .collect();
        assert!(
            real_errors.is_empty(),
            "Expected no errors, got: {real_errors:?}"
        );
    }

    #[test]
    fn test_validate_draft_catches_attribute_over_max() {
        let draft = CharacterDraft {
            name: "Test".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 8, // Over max of 6
                agility: 1,
                reaction: 1,
                strength: 1,
                willpower: 1,
                logic: 1,
                intuition: 1,
                charisma: 1,
                edge: 2,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            creation_points_spent: 0,
            nuyen_spent: 0,
        };
        let errors = review_draft_with_rules(&draft).unwrap().errors;
        assert!(errors.iter().any(|e| e.field == "attributes.body"));
    }

    #[tokio::test]
    async fn test_save_character_base_persists_skills() {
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

        // Build a base with skills
        use personafix_core::model::skills::Skill;
        let base = CharacterBase {
            id: "ch1".to_string(),
            campaign_id: "c1".to_string(),
            name: "Runner".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,
                agility: 5,
                reaction: 3,
                strength: 3,
                willpower: 3,
                logic: 2,
                intuition: 4,
                charisma: 2,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![Skill {
                id: "pistols".to_string(),
                name: "Pistols".to_string(),
                linked_attribute: "AGI".to_string(),
                group: None,
                rating: 5,
                specializations: vec![],
                ..Default::default()
            }],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            notes: String::new(),
            essence_hole: 0,
        };

        save_character_base_db(&pool, &base).await.unwrap();

        // Retrieve and verify
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.computed_attributes.body, 4);
        assert_eq!(computed.computed_attributes.agility, 5);
        assert_eq!(computed.physical_condition_monitor, 10); // 8 + ceil(4/2)
        assert_eq!(computed.initiative, 7); // REA 3 + INT 4
    }

    #[tokio::test]
    async fn test_save_full_character_with_qualities_round_trips() {
        use personafix_core::model::qualities::{Quality, QualityType};
        use personafix_core::model::skills::Skill;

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

        let base = CharacterBase {
            id: "ch1".to_string(),
            campaign_id: "c1".to_string(),
            name: "Street Sam".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 5,
                agility: 5,
                reaction: 4,
                strength: 4,
                willpower: 3,
                logic: 2,
                intuition: 4,
                charisma: 2,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![
                Skill {
                    id: "pistols".to_string(),
                    name: "Pistols".to_string(),
                    linked_attribute: "AGI".to_string(),
                    group: None,
                    rating: 5,
                    specializations: vec![],
                    ..Default::default()
                },
                Skill {
                    id: "dodge".to_string(),
                    name: "Dodge".to_string(),
                    linked_attribute: "REA".to_string(),
                    group: None,
                    rating: 4,
                    specializations: vec![],
                    ..Default::default()
                },
            ],
            skill_groups: vec![],
            qualities: vec![
                Quality {
                    id: "ambidextrous".to_string(),
                    name: "Ambidextrous".to_string(),
                    quality_type: QualityType::Positive,
                    cost: 5,
                    source: "SR4".to_string(),
                    page: "90".to_string(),
                    improvements: vec![],
                    incompatible_with: vec![],
                    ..Default::default()
                },
                Quality {
                    id: "sinner".to_string(),
                    name: "SINner".to_string(),
                    quality_type: QualityType::Negative,
                    cost: 5,
                    source: "SR4".to_string(),
                    page: "91".to_string(),
                    improvements: vec![],
                    incompatible_with: vec![],
                    ..Default::default()
                },
            ],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            notes: String::new(),
            essence_hole: 0,
        };

        save_character_base_db(&pool, &base).await.unwrap();

        // Read back and verify everything persisted
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.base.skills.len(), 2);
        assert_eq!(computed.base.skills[0].name, "Pistols");
        assert_eq!(computed.base.skills[0].rating, 5);
        assert_eq!(computed.base.skills[1].name, "Dodge");
        assert_eq!(computed.base.qualities.len(), 2);
        assert_eq!(computed.base.qualities[0].name, "Ambidextrous");
        assert_eq!(
            computed.base.qualities[1].quality_type,
            QualityType::Negative
        );
        assert_eq!(computed.computed_attributes.body, 5);
        assert_eq!(computed.physical_condition_monitor, 11); // 8 + ceil(5/2)
    }

    #[tokio::test]
    async fn test_save_sr5_character_with_priority_selection() {
        use personafix_core::model::build::{BuildMethod, BuildSettings};
        use personafix_core::model::priority::{PriorityLevel, PrioritySelection};
        use personafix_core::model::skills::Skill;

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR5,
            "Adept",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        let build = BuildSettings {
            method: BuildMethod::SumToTen,
            sum_to_ten: 14,
            ..BuildSettings::standard(Edition::SR5)
        };
        let base = CharacterBase {
            id: "ch1".to_string(),
            campaign_id: "c1".to_string(),
            name: "Adept".to_string(),
            edition: Edition::SR5,
            metatype: Metatype::Human,
            racial_limits: None,
            build: Some(build.clone()),
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,
                agility: 5,
                reaction: 4,
                strength: 3,
                willpower: 3,
                logic: 2,
                intuition: 5,
                charisma: 3,
                edge: 3,
                essence: 600,
                magic: Some(6),
                resonance: None,
                depth: None,
            },
            skills: vec![Skill {
                id: "unarmed".to_string(),
                name: "Unarmed Combat".to_string(),
                linked_attribute: "AGI".to_string(),
                group: None,
                rating: 6,
                specializations: vec![],
                ..Default::default()
            }],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: Some(PrioritySelection {
                metatype: PriorityLevel::D,
                attributes: PriorityLevel::A,
                magic_or_resonance: PriorityLevel::B,
                skills: PriorityLevel::C,
                resources: PriorityLevel::E,
            }),
            magic_tradition: None,
            tradition_name: None,
            notes: String::new(),
            essence_hole: 0,
        };

        save_character_base_db(&pool, &base).await.unwrap();

        // Read back — priority selection should persist
        let computed = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(computed.base.build, Some(build));
        let priority = computed.base.priority_selection.unwrap();
        assert_eq!(priority.metatype, PriorityLevel::D);
        assert_eq!(priority.attributes, PriorityLevel::A);
        assert_eq!(priority.magic_or_resonance, PriorityLevel::B);
        assert_eq!(priority.skills, PriorityLevel::C);
        assert_eq!(priority.resources, PriorityLevel::E);
        assert_eq!(computed.computed_attributes.magic, Some(6));
    }

    #[tokio::test]
    async fn test_skill_specialization_roundtrip() {
        use personafix_core::model::skills::{Skill, Specialization};

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Sniper",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        let base = CharacterBase {
            id: "ch1".to_string(),
            campaign_id: "c1".to_string(),
            name: "Sniper".to_string(),
            edition: Edition::SR4,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 4,
                agility: 5,
                reaction: 4,
                strength: 3,
                willpower: 3,
                logic: 2,
                intuition: 4,
                charisma: 2,
                edge: 3,
                essence: 600,
                magic: None,
                resonance: None,
                depth: None,
            },
            skills: vec![Skill {
                id: "longarms".to_string(),
                name: "Longarms".to_string(),
                linked_attribute: "AGI".to_string(),
                group: Some("Firearms".to_string()),
                rating: 5,
                specializations: vec![Specialization {
                    name: "Sniper Rifles".to_string(),
                    bonus: 2,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: None,
            tradition_name: None,
            notes: String::new(),
            essence_hole: 0,
        };

        save_character_base_db(&pool, &base).await.unwrap();
        let loaded = get_character_db(&pool, "ch1").await.unwrap();
        let skill = loaded
            .base
            .skills
            .iter()
            .find(|s| s.id == "longarms")
            .unwrap();
        assert_eq!(skill.specializations.len(), 1);
        assert_eq!(skill.specializations[0].name, "Sniper Rifles");
        assert_eq!(skill.specializations[0].bonus, 2);
    }

    #[tokio::test]
    async fn test_tradition_name_roundtrip() {
        use personafix_core::model::magic::MagicTradition;
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR5,
            "Magician",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();

        let base = CharacterBase {
            id: "ch1".to_string(),
            campaign_id: "c1".to_string(),
            name: "Magician".to_string(),
            edition: Edition::SR5,
            metatype: Metatype::Human,
            racial_limits: None,
            build: None,
            purchases: Default::default(),
            attributes: Attributes {
                body: 3,
                agility: 3,
                reaction: 3,
                strength: 2,
                willpower: 4,
                logic: 4,
                intuition: 4,
                charisma: 3,
                edge: 2,
                essence: 600,
                magic: Some(5),
                resonance: None,
                depth: None,
            },
            skills: vec![],
            skill_groups: vec![],
            qualities: vec![],
            augmentations: vec![],
            spells: vec![],
            adept_powers: vec![],
            complex_forms: vec![],
            contacts: vec![],
            weapons: vec![],
            armor: vec![],
            gear: vec![],
            vehicles: vec![],
            items: vec![],
            knowledge_skills: vec![],
            priority_selection: None,
            magic_tradition: Some(MagicTradition::Magician),
            tradition_name: Some("Hermetic".to_string()),
            notes: String::new(),
            essence_hole: 0,
        };

        save_character_base_db(&pool, &base).await.unwrap();
        let loaded = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(
            loaded.base.tradition_name.as_deref(),
            Some("Hermetic"),
            "tradition_name should roundtrip through save/load"
        );

        // update via update_tradition_name_db
        update_tradition_name_db(&pool, "ch1", Some("Shaman"))
            .await
            .unwrap();
        let updated = get_character_db(&pool, "ch1").await.unwrap();
        assert_eq!(
            updated.base.tradition_name.as_deref(),
            Some("Shaman"),
            "tradition_name should be updatable"
        );

        // clear tradition name
        update_tradition_name_db(&pool, "ch1", None).await.unwrap();
        let cleared = get_character_db(&pool, "ch1").await.unwrap();
        assert!(
            cleared.base.tradition_name.is_none(),
            "tradition_name should be clearable to None"
        );
    }

    #[tokio::test]
    async fn metavariants_survive_saving_and_listing() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "C", "SR4").await.unwrap();
        let limits = dryad();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR4,
            "Ivy",
            &Metatype::Elf,
            Some(&limits),
        )
        .await
        .unwrap();
        let base = get_character_db(&pool, "ch1").await.unwrap().base;
        assert_eq!(base.attributes.agility, 3);
        save_character_base_db(&pool, &base).await.unwrap();
        let base = get_character_db(&pool, "ch1").await.unwrap().base;
        assert_eq!(base.racial_limits, Some(limits));
        let listed = list_characters_db(&pool, "c1").await.unwrap();
        assert_eq!(listed[0].metavariant.as_deref(), Some("Dryad"));
    }

    #[tokio::test]
    async fn metatypes_without_known_limits_are_refused() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "C", "SR4").await.unwrap();
        let naga = Metatype::from("Naga");
        let result = create_character_db(&pool, "ch1", "c1", &Edition::SR4, "N", &naga, None).await;
        assert!(result.unwrap_err().message.contains("Naga"));
        assert!(list_characters_db(&pool, "c1").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_character_is_saved_with_its_history_or_not_at_all() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let human = &Metatype::Human;
        create_character_db(&pool, "a", "c1", &Edition::SR5, "A", human, None)
            .await
            .unwrap();
        let mut base = get_character_base_db(&pool, "a").await.unwrap();
        let history = [LedgerEvent::NuyenReceived {
            amount: 60,
            reason: "Starting nuyen".to_string(),
            run_id: None,
        }];
        base.id = "b".to_string();
        add_character_db(&pool, &base, &history).await.unwrap();
        assert_eq!(get_character_db(&pool, "b").await.unwrap().nuyen, 60);

        sqlx::query("DROP TABLE ledger")
            .execute(&pool)
            .await
            .unwrap();
        base.id = "c".to_string();
        assert!(add_character_db(&pool, &base, &history).await.is_err());
        let ids: Vec<(String,)> = sqlx::query_as("SELECT id FROM characters ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(ids, [("a".to_string(),), ("b".to_string(),)]);
    }

    #[tokio::test]
    async fn sr6_never_gets_sr5_dice_pools_or_an_sr5_unarmed_attack() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let human = Metatype::Human;
        create_character_db(&pool, "ch1", "c1", &Edition::SR5, "One", &human, None)
            .await
            .unwrap();
        let mut computed = get_character_db(&pool, "ch1").await.unwrap();
        assert!(with_pools(computed.clone(), None).await.is_ok());
        computed.base.edition = Edition::SR6;
        let sr6 = with_pools(computed, None).await.unwrap();
        assert!(sr6.arms.weapons.is_empty() && sr6.pools.limits.is_empty());
    }
}
