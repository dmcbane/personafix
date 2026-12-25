use std::collections::BTreeMap;

use super::rules_for_edition;
use personafix_core::engine::requirements::{Facts, check};
use personafix_core::model::character::CharacterDraft;
use personafix_data::grants;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use super::get_game_pool;
use super::paths::{project_root, resolve_path};
use crate::error::AppError;
use crate::state::AppState;

// ============================================================
// Game data query functions
// ============================================================

/// Skill record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSkill {
    pub id: String,
    pub name: String,
    pub linked_attribute: String,
    pub skill_group: Option<String>,
    /// e.g. "Technical Active". Empty if the database has no catalogue entry for it.
    pub category: String,
    pub source: String,
    pub page: String,
}

/// Quality record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameQuality {
    pub id: String,
    pub name: String,
    pub quality_type: String,
    pub cost: i32,
    pub source: String,
    pub page: String,
    pub incompatible_with: Vec<String>,
    /// Doesn't count to the limit on qualities.
    pub outside_limit: bool,
    /// A mutation.
    pub metagenic: bool,
    /// Free spells can pay for it.
    pub spell_points: bool,
    /// How many times it can be taken. None: any number.
    pub most: Option<u32>,
    /// Costs double after creation, as most do.
    pub double_career: bool,
}

/// Weapon record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameWeapon {
    pub id: String,
    pub name: String,
    pub category: String,
    pub damage: String,
    pub ap: String,
    pub mode: String,
    pub recoil_comp: String,
    pub ammo: String,
    pub availability: String,
    pub cost: String,
    pub source: String,
    pub page: String,
}

/// Augmentation record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAugmentation {
    pub id: String,
    pub name: String,
    pub augmentation_type: String,
    pub essence_cost: String,
    pub capacity: String,
    pub availability: String,
    pub cost: String,
    pub source: String,
    pub page: String,
}

pub async fn query_skills_db(pool: &SqlitePool, edition: &str) -> Result<Vec<GameSkill>, AppError> {
    type Row = (
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        String,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id, s.name, s.linked_attribute, s.skill_group, COALESCE(c.category, ''), \
         s.source, s.page FROM skills_data s \
         LEFT JOIN catalog c ON c.edition = s.edition AND c.kind = 'skills/skills' \
         AND c.name = s.name WHERE s.edition = ? ORDER BY s.name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(id, name, linked_attribute, skill_group, category, source, page)| GameSkill {
                id,
                name,
                linked_attribute,
                skill_group: skill_group.filter(|g| !g.is_empty()),
                category,
                source,
                page,
            },
        )
        .collect())
}

pub async fn query_qualities_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameQuality>, AppError> {
    type Row = (
        String,
        String,
        String,
        i32,
        String,
        String,
        String,
        bool,
        bool,
        bool,
        bool,
        String,
    );
    let flag = |field: &str, value: &str| {
        format!("COALESCE(json_extract(c.data_json, '$.{field}'), '') = '{value}'")
    };
    let sql = format!(
        "SELECT q.id, q.name, q.quality_type, q.cost, q.source, q.page, q.incompatible_with_json, \
         {}, {}, {}, {}, COALESCE(json_extract(c.data_json, '$.limit'), '') FROM qualities q LEFT JOIN catalog c \
         ON c.edition = q.edition AND c.kind = 'qualities/qualities' AND c.id = q.id \
         WHERE q.edition = ? ORDER BY q.quality_type, q.name",
        flag("contributetolimit", "False"),
        flag("metagenic", "True"),
        flag("canbuywithspellpoints", "True"),
        flag("doublecareer", "False"),
    );
    let rows: Vec<Row> = sqlx::query_as(&sql).bind(edition).fetch_all(pool).await?;
    rows.into_iter()
        .map(
            |(
                id,
                name,
                quality_type,
                cost,
                source,
                page,
                incompatible,
                outside,
                meta,
                spells,
                single,
                limit,
            )| {
                Ok(GameQuality {
                    id,
                    name,
                    quality_type,
                    cost,
                    source,
                    page,
                    incompatible_with: serde_json::from_str(&incompatible)?,
                    outside_limit: outside,
                    metagenic: meta,
                    spell_points: spells,
                    most: grants::most(&serde_json::json!({ "limit": limit })),
                    double_career: !single,
                })
            },
        )
        .collect()
}

pub async fn query_weapons_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameWeapon>, AppError> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, String, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, category, damage, ap, mode, recoil_comp, ammo, availability, cost, source, page \
         FROM weapons WHERE edition = ? ORDER BY category, name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                name,
                category,
                damage,
                ap,
                mode,
                recoil_comp,
                ammo,
                availability,
                cost,
                source,
                page,
            )| GameWeapon {
                id,
                name,
                category,
                damage,
                ap,
                mode,
                recoil_comp,
                ammo,
                availability,
                cost,
                source,
                page,
            },
        )
        .collect())
}

pub async fn query_augmentations_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameAugmentation>, AppError> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, augmentation_type, essence_cost, capacity, availability, cost, source, page \
         FROM augmentations WHERE edition = ? ORDER BY augmentation_type, name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                name,
                augmentation_type,
                essence_cost,
                capacity,
                availability,
                cost,
                source,
                page,
            )| GameAugmentation {
                id,
                name,
                augmentation_type,
                essence_cost,
                capacity,
                availability,
                cost,
                source,
                page,
            },
        )
        .collect())
}

#[tauri::command]
pub async fn load_game_data(path: String, state: State<'_, AppState>) -> Result<String, AppError> {
    let abs_path = resolve_path(&path);

    if !abs_path.exists() {
        return Err(AppError {
            kind: "file_not_found".to_string(),
            message: format!(
                "Game data file not found at: {}\nProject root: {}\nOriginal path: {}",
                abs_path.display(),
                project_root().display(),
                path
            ),
        });
    }

    let db_url = format!("sqlite:{}?mode=ro", abs_path.display());
    let pool = SqlitePool::connect(&db_url).await.map_err(|e| AppError {
        kind: "database".to_string(),
        message: format!("Failed to open {}: {}", abs_path.display(), e),
    })?;

    // Verify it has game data by checking a table
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM skills_data")
        .fetch_one(&pool)
        .await
        .map_err(|e| AppError {
            kind: "database".to_string(),
            message: format!("File opened but doesn't look like a game data DB: {e}"),
        })?;

    *state.game_data_pool.write().await = Some(pool);

    Ok(format!(
        "Loaded game data from {} ({} skills)",
        abs_path.display(),
        count.0
    ))
}

#[tauri::command]
pub async fn get_skills(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameSkill>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_skills_db(&pool, &edition).await
}

/// A quality the draft can't take, or has but shouldn't.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockedQuality {
    pub name: String,
    pub reasons: Vec<String>,
}

pub async fn check_qualities_db(
    game_data: &SqlitePool,
    draft: &CharacterDraft,
    career: bool,
) -> Result<Vec<BlockedQuality>, AppError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog \
         WHERE edition = ? AND kind = 'qualities/qualities' ORDER BY rowid",
    )
    .bind(draft.edition.to_string())
    .fetch_all(game_data)
    .await?;

    let rules = rules_for_edition(&draft.edition)?;
    let essence = rules
        .essence(&draft.all_augmentations(), &draft.qualities)
        .as_f64();
    let mut facts = Facts::from_draft(draft, essence);
    facts.career = career;

    // Two books can print a quality under one name; it is blocked only if every version is.
    let mut results: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, json) in rows {
        let item: serde_json::Value = serde_json::from_str(&json)?;
        // One the character already has is judged as if it were being added.
        let mut without = None;
        if let Some(i) = draft.qualities.iter().position(|q| q.name == name) {
            let mut facts = facts.clone();
            facts.owned.entry("quality").or_default().remove(i);
            without = Some(facts);
        }
        let reasons = check(&item, "quality", without.as_ref().unwrap_or(&facts)).blocked;
        results
            .entry(name)
            .and_modify(|r| {
                if reasons.is_empty() {
                    r.clear();
                }
            })
            .or_insert(reasons);
    }
    Ok(results
        .into_iter()
        .filter(|(_, reasons)| !reasons.is_empty())
        .map(|(name, reasons)| BlockedQuality { name, reasons })
        .collect())
}

#[tauri::command]
pub async fn check_qualities(
    draft: CharacterDraft,
    career: bool,
    state: State<'_, AppState>,
) -> Result<Vec<BlockedQuality>, AppError> {
    let pool = get_game_pool(&state).await?;
    check_qualities_db(&pool, &draft, career).await
}

#[tauri::command]
pub async fn get_qualities(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameQuality>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_qualities_db(&pool, &edition).await
}

#[tauri::command]
pub async fn get_weapons(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameWeapon>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_weapons_db(&pool, &edition).await
}

#[tauri::command]
pub async fn get_augmentations(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameAugmentation>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_augmentations_db(&pool, &edition).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameArmor {
    pub id: String,
    pub name: String,
    pub armor_value: String,
    pub availability: String,
    pub cost: String,
    pub source: String,
    pub page: String,
}

pub async fn query_armor_db(pool: &SqlitePool, edition: &str) -> Result<Vec<GameArmor>, AppError> {
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, armor_value, availability, cost, source, page \
         FROM armor WHERE edition = ? ORDER BY name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, armor_value, availability, cost, source, page)| GameArmor {
                id,
                name,
                armor_value,
                availability,
                cost,
                source,
                page,
            },
        )
        .collect())
}

#[tauri::command]
pub async fn get_armor(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameArmor>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_armor_db(&pool, &edition).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameSpell {
    pub id: String,
    pub name: String,
    pub category: String,
    pub spell_type: String,
    pub range: String,
    pub damage: String,
    pub duration: String,
    pub drain: String,
    pub source: String,
    pub page: String,
}

type SpellRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

pub async fn query_spells_db(pool: &SqlitePool, edition: &str) -> Result<Vec<GameSpell>, AppError> {
    let rows: Vec<SpellRow> = sqlx::query_as(
        "SELECT id, name, category, spell_type, range, damage, duration, drain, source, page \
         FROM spells WHERE edition = ? ORDER BY category, name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, category, spell_type, range, damage, duration, drain, source, page)| {
                GameSpell {
                    id,
                    name,
                    category,
                    spell_type,
                    range,
                    damage,
                    duration,
                    drain,
                    source,
                    page,
                }
            },
        )
        .collect())
}

#[tauri::command]
pub async fn get_spells(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameSpell>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_spells_db(&pool, &edition).await
}

/// Adept power record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAdeptPower {
    pub id: String,
    pub name: String,
    /// Power point cost as decimal string (e.g. "0.25", "1.00").
    pub cost: String,
    /// Paid once on top, e.g. "0.5".
    pub extra_cost: String,
    pub levels: bool,
    pub source: String,
    pub page: String,
}

pub async fn query_adept_powers_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameAdeptPower>, AppError> {
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, json_extract(data_json, '$.points'), \
         COALESCE(json_extract(data_json, '$.extrapointcost'), '0'), \
         json_extract(data_json, '$.levels'), source, page \
         FROM catalog WHERE edition = ? AND kind = 'powers/powers' ORDER BY name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, cost, extra_cost, levels, source, page)| GameAdeptPower {
                id,
                name,
                cost,
                extra_cost,
                // "yes"/"True", or the highest level.
                levels: !matches!(levels.as_str(), "no" | "False"),
                source,
                page,
            },
        )
        .collect())
}

#[tauri::command]
pub async fn get_adept_powers(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameAdeptPower>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_adept_powers_db(&pool, &edition).await
}

/// Complex form record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameComplexForm {
    pub id: String,
    pub name: String,
    pub target: String,
    pub duration: String,
    /// Fading value (e.g. "L-2").
    pub fading: String,
    pub source: String,
    pub page: String,
    /// SR4: kind of program. Empty in SR5.
    pub category: String,
    /// SR4 forms are learned at a rating, up to this if it's set. SR5 forms have none.
    pub max_rating: Option<u8>,
}

/// SR4 technomancers thread versions of ordinary programs.
async fn query_program_forms(pool: &SqlitePool) -> Result<Vec<GameComplexForm>, AppError> {
    let rows: Vec<(String, String, String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, name, category, source, page, json_extract(data_json, '$.maxrating') \
         FROM catalog WHERE edition = 'SR4' AND kind = 'programs/programs' \
         AND json_extract(data_json, '$.complexform') = 'yes' ORDER BY name",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|(id, name, category, source, page, max)| {
            let max_rating = match max.as_deref() {
                None | Some("") => None,
                Some(max) => Some(max.parse().map_err(|_| AppError {
                    kind: "game_data".to_string(),
                    message: format!("{name}: maximum rating is '{max}'"),
                })?),
            };
            Ok(GameComplexForm {
                id,
                name,
                target: String::new(),
                duration: String::new(),
                fading: String::new(),
                source,
                page,
                category,
                max_rating,
            })
        })
        .collect()
}

pub async fn query_complex_forms_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameComplexForm>, AppError> {
    if edition == "SR4" {
        return query_program_forms(pool).await;
    }
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT id, name, target, duration, fading, source, page \
         FROM complex_forms WHERE edition = ? ORDER BY name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, name, target, duration, fading, source, page)| GameComplexForm {
                id,
                name,
                target,
                duration,
                fading,
                source,
                page,
                category: String::new(),
                max_rating: None,
            },
        )
        .collect())
}

#[tauri::command]
pub async fn get_complex_forms(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameComplexForm>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_complex_forms_db(&pool, &edition).await
}

/// Vehicle record from the game data DB.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameVehicle {
    pub id: String,
    pub name: String,
    pub handling: String,
    pub speed: String,
    pub acceleration: String,
    pub body: String,
    pub armor: String,
    pub pilot: String,
    pub sensor: String,
    pub availability: String,
    pub cost: String,
    pub edition: String,
    pub source: String,
    pub page: String,
}

pub async fn query_vehicles_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameVehicle>, AppError> {
    type VehicleRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
    );
    let rows: Vec<VehicleRow> = sqlx::query_as(
        "SELECT id, name, handling, speed, acceleration, body, armor, pilot, sensor, \
         availability, cost, source, page FROM vehicles WHERE edition = ? ORDER BY name",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                id,
                name,
                handling,
                speed,
                acceleration,
                body,
                armor,
                pilot,
                sensor,
                availability,
                cost,
                source,
                page,
            )| {
                GameVehicle {
                    id,
                    name,
                    handling,
                    speed,
                    acceleration,
                    body,
                    armor,
                    pilot,
                    sensor,
                    availability,
                    cost,
                    edition: String::new(),
                    source,
                    page,
                }
            },
        )
        .collect())
}

#[tauri::command]
pub async fn get_vehicles(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameVehicle>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_vehicles_db(&pool, &edition).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::setup_game_data_db;
    use std::path::PathBuf;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn lists_only_hold_the_edition_asked_for() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        for (edition, powers, forms, vehicles) in [("SR4", 89, 71, 482), ("SR5", 109, 38, 380)] {
            let p = query_adept_powers_db(&pool, edition).await.unwrap();
            let f = query_complex_forms_db(&pool, edition).await.unwrap();
            let v = query_vehicles_db(&pool, edition).await.unwrap();
            assert_eq!((p.len(), f.len(), v.len()), (powers, forms, vehicles));
            let boost = p.iter().find(|p| p.name == "Attribute Boost").unwrap();
            assert!(boost.levels);
            let skills = query_skills_db(&pool, edition).await.unwrap();
            assert!(skills.iter().all(|s| !s.category.is_empty()));
            assert!(skills.iter().any(|s| s.skill_group.is_none()));
        }
    }

    #[tokio::test]
    async fn test_query_skills_by_edition() {
        let pool = setup_game_data_db().await;
        let sr4_skills = query_skills_db(&pool, "SR4").await.unwrap();
        assert_eq!(sr4_skills.len(), 3);
        assert!(sr4_skills.iter().any(|s| s.name == "Pistols"));
        assert!(sr4_skills.iter().any(|s| s.name == "Perception"));

        let sr5_skills = query_skills_db(&pool, "SR5").await.unwrap();
        assert_eq!(sr5_skills.len(), 2);
        assert!(sr5_skills.iter().any(|s| s.name == "Sneaking"));
    }

    #[tokio::test]
    async fn test_query_skills_returns_attributes_and_groups() {
        let pool = setup_game_data_db().await;
        let skills = query_skills_db(&pool, "SR4").await.unwrap();
        let pistols = skills.iter().find(|s| s.name == "Pistols").unwrap();
        assert_eq!(pistols.linked_attribute, "AGI");
        assert_eq!(pistols.skill_group.as_deref(), Some("Firearms"));

        let perception = skills.iter().find(|s| s.name == "Perception").unwrap();
        assert!(perception.skill_group.is_none());
    }

    #[tokio::test]
    async fn test_query_qualities_by_edition() {
        let pool = setup_game_data_db().await;
        let sr4_quals = query_qualities_db(&pool, "SR4").await.unwrap();
        assert_eq!(sr4_quals.len(), 3);

        let positives: Vec<_> = sr4_quals
            .iter()
            .filter(|q| q.quality_type == "Positive")
            .collect();
        let negatives: Vec<_> = sr4_quals
            .iter()
            .filter(|q| q.quality_type == "Negative")
            .collect();
        assert_eq!(positives.len(), 2);
        assert_eq!(negatives.len(), 1);
        assert_eq!(negatives[0].name, "SINner");
        assert_eq!(negatives[0].cost, 5);
    }

    #[tokio::test]
    async fn test_query_weapons_by_edition() {
        let pool = setup_game_data_db().await;
        let weapons = query_weapons_db(&pool, "SR5").await.unwrap();
        assert_eq!(weapons.len(), 1);
        assert_eq!(weapons[0].name, "Ares Predator V");
        assert_eq!(weapons[0].damage, "8P");
    }

    #[tokio::test]
    async fn test_query_augmentations_by_edition() {
        let pool = setup_game_data_db().await;
        let augs = query_augmentations_db(&pool, "SR4").await.unwrap();
        assert_eq!(augs.len(), 1);
        assert_eq!(augs[0].name, "Wired Reflexes 1");
        assert_eq!(augs[0].augmentation_type, "Cyberware");
    }

    #[tokio::test]
    async fn test_query_empty_edition_returns_empty() {
        let pool = setup_game_data_db().await;
        let skills = query_skills_db(&pool, "SR6").await.unwrap();
        assert!(skills.is_empty());
    }

    // -- L3a data smoke (requires a real game_data.db; blocked on backlog P1-1) --

    #[tokio::test]
    async fn data_smoke_real_game_data_db() {
        let db_path = std::env::var("GAME_DATA_DB").unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../../game_data.db")
                .to_string_lossy()
                .to_string()
        });
        let db_url = format!("sqlite:{db_path}");
        let pool = SqlitePool::connect(&db_url).await.unwrap_or_else(|e| {
            panic!(
                "Cannot open game_data.db at '{db_path}': {e}\n\
                 Set GAME_DATA_DB env var or run `make migrate` to generate the file."
            )
        });

        let sr4_skills = query_skills_db(&pool, "SR4").await.unwrap();
        assert!(
            !sr4_skills.is_empty(),
            "Expected non-empty SR4 skills from real game_data.db, got 0 rows"
        );
        for skill in &sr4_skills {
            assert!(!skill.name.is_empty(), "Skill has empty name: {skill:?}");
            assert!(
                !skill.linked_attribute.is_empty(),
                "Skill has empty linked_attribute: {skill:?}"
            );
        }

        let sr4_qualities = query_qualities_db(&pool, "SR4").await.unwrap();
        assert!(
            !sr4_qualities.is_empty(),
            "Expected non-empty SR4 qualities from real game_data.db, got 0 rows"
        );
        assert!(
            sr4_qualities.iter().any(|q| q.quality_type == "Positive"),
            "Expected at least one Positive quality in SR4 data"
        );
        assert!(
            sr4_qualities.iter().any(|q| q.quality_type == "Negative"),
            "Expected at least one Negative quality in SR4 data"
        );

        let sr5_powers = query_adept_powers_db(&pool, "SR5").await.unwrap();
        assert!(
            !sr5_powers.is_empty(),
            "Expected non-empty SR5 adept powers from real game_data.db, got 0 rows"
        );
        for p in &sr5_powers {
            assert!(!p.name.is_empty(), "Adept power has empty name: {p:?}");
            let cost: f64 = p.cost.parse().unwrap_or(-1.0);
            assert!(
                cost >= 0.0,
                "Adept power '{}' has invalid cost: '{}'",
                p.name,
                p.cost
            );
        }

        let sr5_complex_forms = query_complex_forms_db(&pool, "SR5").await.unwrap();
        assert!(
            !sr5_complex_forms.is_empty(),
            "Expected non-empty SR5 complex forms from real game_data.db, got 0 rows"
        );
        for f in &sr5_complex_forms {
            assert!(!f.name.is_empty(), "Complex form has empty name: {f:?}");
            assert!(
                !f.fading.is_empty(),
                "Complex form '{}' has empty fading value",
                f.name
            );
        }

        let vehicles = query_vehicles_db(&pool, "SR5").await.unwrap();
        assert!(
            !vehicles.is_empty(),
            "Expected non-empty vehicles from real game_data.db, got 0 rows.\n\
             Run `make migrate` to re-seed the DB with vehicle data."
        );
        for v in &vehicles {
            assert!(!v.name.is_empty(), "Vehicle has empty name: {v:?}");
        }
    }

    fn draft(edition: &str, metatype: &str, qualities: &[&str]) -> CharacterDraft {
        let qualities: Vec<_> = qualities
            .iter()
            .map(|name| {
                serde_json::json!({
                    "id": name, "name": name, "quality_type": "Positive", "cost": 5,
                    "source": "", "page": "", "improvements": [], "incompatible_with": []
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "name": "T", "edition": edition, "metatype": metatype,
            "attributes": {
                "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3,
                "logic": 3, "intuition": 3, "charisma": 3, "edge": 2, "essence": 600,
                "magic": null, "resonance": null
            },
            "skills": [], "skill_groups": [], "qualities": qualities, "augmentations": [],
            "spells": [], "adept_powers": [], "complex_forms": [], "contacts": [],
            "weapons": [], "armor": [], "gear": [], "vehicles": [],
            "priority_selection": null, "creation_points_spent": 0, "nuyen_spent": 0
        }))
        .unwrap()
    }

    #[tokio::test]
    async fn quality_requirements_follow_the_draft() {
        let pool = setup_game_data_db().await;
        for (id, name, data) in [
            (
                "1",
                "Sharp Ears",
                r#"{"required":{"oneof":{"metatype":"Elf"}}}"#,
            ),
            (
                "2",
                "Lucky",
                r#"{"name":"Lucky","forbidden":{"oneof":{"quality":"Bad Luck"}}}"#,
            ),
            ("3", "Bad Luck", r#"{"name":"Bad Luck"}"#),
            // Same name in two books: the second has no restriction.
            (
                "4",
                "Schooled",
                r#"{"required":{"oneof":{"metatype":"Elf"}}}"#,
            ),
            ("5", "Schooled", "{}"),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR4', 'qualities/qualities', ?, ?, '', '', '', ?)",
            )
            .bind(id)
            .bind(name)
            .bind(data)
            .execute(&pool)
            .await
            .unwrap();
        }
        let blocked = |d: CharacterDraft| {
            let pool = pool.clone();
            async move {
                let list = check_qualities_db(&pool, &d, false).await.unwrap();
                list.into_iter()
                    .map(|b| format!("{}: {}", b.name, b.reasons.join("; ")))
                    .collect::<Vec<_>>()
            }
        };
        assert!(blocked(draft("SR4", "Elf", &[])).await.is_empty());
        assert_eq!(
            blocked(draft("SR4", "Ork", &["Bad Luck"])).await,
            ["Lucky: Not allowed with Bad Luck", "Sharp Ears: Needs Elf"]
        );
        // Having a quality doesn't make it count against itself, but conflicts still show.
        assert_eq!(
            blocked(draft("SR4", "Elf", &["Lucky", "Bad Luck"])).await,
            ["Lucky: Not allowed with Bad Luck"]
        );
    }

    #[tokio::test]
    #[ignore = "requires game_data.db; run `make migrate` first"]
    async fn an_ordinary_human_can_take_most_general_qualities() {
        let path = project_root().join("game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{}?mode=ro", path.display()))
            .await
            .unwrap();
        for (edition, free, needs) in [
            ("SR4", "Toughness", "Human-Looking"),
            ("SR5", "Toughness", "Human-Looking"),
        ] {
            let list = check_qualities_db(&pool, &draft(edition, "Human", &[]), false)
                .await
                .unwrap();
            for b in list.iter().step_by(list.len() / 12 + 1) {
                println!(
                    "{edition} {}/{}: {:.150}",
                    list.len(),
                    b.name,
                    b.reasons.join("; ")
                );
            }
            assert!(!list.iter().any(|b| b.name == free));
            assert!(list.iter().any(|b| b.name == needs));
        }
    }
}
