use std::collections::BTreeMap;

use personafix_core::engine::may_take::Gate;
use personafix_core::language::Names;
use personafix_core::model::character::CharacterDraft;
use personafix_core::model::edition::Edition;
use personafix_core::model::said::Said;
use personafix_core::say;
use personafix_data::catalog::{self, CatalogItem};
use personafix_data::{grants, names};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;
use tauri::State;

use super::paths::{project_root, resolve_path};
use super::{except_sr6, get_game_pool};
use crate::error::AppError;
use crate::state::{AppState, print_of};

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

/// Everything of one kind that the books in use have, by name.
async fn listed<T>(
    pool: &SqlitePool,
    edition: &str,
    kind: &str,
    read: impl Fn(CatalogItem) -> Result<T, AppError>,
) -> Result<Vec<T>, AppError> {
    let edition = super::parse_edition(edition)?;
    let mut items = catalog::listed(pool, edition, kind).await?;
    items.sort_by(|a, b| a.name.cmp(&b.name));
    items.into_iter().map(read).collect()
}

fn text(item: &CatalogItem, field: &str) -> String {
    let found = item.data.get(field).and_then(Value::as_str);
    found.unwrap_or_default().to_string()
}

/// SR4 writes "yes" and "no", SR5 "True" and "False".
fn is_no(item: &CatalogItem, field: &str) -> bool {
    matches!(text(item, field).as_str(), "False" | "no")
}

fn is_yes(item: &CatalogItem, field: &str) -> bool {
    matches!(text(item, field).as_str(), "True" | "yes")
}

pub async fn query_skills_db(pool: &SqlitePool, edition: &str) -> Result<Vec<GameSkill>, AppError> {
    listed(pool, edition, "skills/skills", |item| {
        Ok(GameSkill {
            linked_attribute: text(&item, "attribute"),
            skill_group: Some(text(&item, "skillgroup")).filter(|g| !g.is_empty()),
            id: item.id,
            name: item.name,
            category: item.category,
            source: item.source,
            page: item.page,
        })
    })
    .await
}

pub async fn query_qualities_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameQuality>, AppError> {
    let mut all = listed(pool, edition, "qualities/qualities", |item| {
        // SR4 has build points, the others karma. A life module's quality has no price.
        let cost = ["karma", "bp"].map(|field| text(&item, field));
        let cost = cost.iter().find(|c| !c.is_empty());
        let cost = cost.map_or(Ok(0), |cost| {
            cost.parse().map_err(|_| AppError {
                said: None,
                kind: "game_data".to_string(),
                message: format!("{}: the price is '{cost}'", item.name),
            })
        })?;
        Ok(GameQuality {
            cost,
            outside_limit: is_no(&item, "contributetolimit"),
            metagenic: is_yes(&item, "metagenic"),
            spell_points: is_yes(&item, "canbuywithspellpoints"),
            most: grants::most(&item.data),
            double_career: !is_no(&item, "doublecareer"),
            id: item.id,
            name: item.name,
            quality_type: item.category,
            source: item.source,
            page: item.page,
            incompatible_with: vec![],
        })
    })
    .await?;
    all.sort_by(|a, b| a.quality_type.cmp(&b.quality_type));
    Ok(all)
}

#[tauri::command]
pub async fn load_game_data(path: String, state: State<'_, AppState>) -> Result<Said, AppError> {
    let abs_path = resolve_path(&path);

    if !abs_path.exists() {
        return Err(AppError {
            said: None,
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
        said: None,
        kind: "database".to_string(),
        message: format!("Failed to open {}: {}", abs_path.display(), e),
    })?;

    // Verify it has game data by checking a table
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM skills_data")
        .fetch_one(&pool)
        .await
        .map_err(|e| AppError {
            said: None,
            kind: "database".to_string(),
            message: format!("File opened but doesn't look like a game data DB: {e}"),
        })?;

    let print = print_of(&abs_path).map_err(|e| AppError {
        said: None,
        kind: "database".to_string(),
        message: format!("Failed to open {}: {}", abs_path.display(), e),
    })?;
    state.set_game_data(pool, print).await;

    Ok(say!(
        "Loaded game data from {path} ({n} skills)",
        path = abs_path.display().to_string(),
        n = count.0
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

/// What the game data is called in another language: by kind and English name.
#[tauri::command]
pub async fn list_names(
    state: State<'_, AppState>,
    edition: Edition,
    language: String,
) -> Result<Names, AppError> {
    match state.original_data().await {
        Some(pool) => Ok(names::load(&pool, edition, &language).await?),
        None => Ok(Names::new()),
    }
}

/// Something the character can't take, or has but shouldn't.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockedEntry {
    pub name: String,
    pub reasons: Vec<Said>,
}

const QUALITY: &str = "qualities/qualities";

/// What of one kind this character can't learn. `career`: in play.
pub async fn check_entries_db(
    game_data: &SqlitePool,
    draft: &CharacterDraft,
    kind: &str,
    career: bool,
) -> Result<Vec<BlockedEntry>, AppError> {
    except_sr6(draft.edition, "Requirements")?;
    let all = catalog::listed(game_data, draft.edition, kind).await?;
    let gate = Gate::new(draft, kind, None, career);

    // Two books can print something under one name; it is blocked only if every version is.
    let mut results: BTreeMap<String, Vec<Said>> = BTreeMap::new();
    for CatalogItem { name, data, .. } in all {
        // A quality the character already has is judged as if it were being added.
        let own = draft.qualities.iter().position(|q| q.name == name);
        let without = own.filter(|_| kind == QUALITY).map(|i| {
            let mut rest = draft.clone();
            rest.qualities.remove(i);
            Gate::new(&rest, kind, None, career)
        });
        let reasons = without.as_ref().unwrap_or(&gate).check(&data).blocked;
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
        .map(|(name, reasons)| BlockedEntry { name, reasons })
        .collect())
}

#[tauri::command]
pub async fn check_entries(
    draft: CharacterDraft,
    kind: String,
    career: bool,
    state: State<'_, AppState>,
) -> Result<Vec<BlockedEntry>, AppError> {
    let pool = get_game_pool(&state).await?;
    check_entries_db(&pool, &draft, &kind, career).await
}

#[tauri::command]
pub async fn get_qualities(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameQuality>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_qualities_db(&pool, &edition).await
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

pub async fn query_spells_db(pool: &SqlitePool, edition: &str) -> Result<Vec<GameSpell>, AppError> {
    let mut all = listed(pool, edition, "spells/spells", |item| {
        Ok(GameSpell {
            spell_type: match text(&item, "type").as_str() {
                "P" => "Physical".to_string(),
                "M" => "Mana".to_string(),
                other => other.to_string(),
            },
            range: text(&item, "range"),
            damage: text(&item, "damage"),
            duration: text(&item, "duration"),
            drain: text(&item, "dv"),
            id: item.id,
            name: item.name,
            category: item.category,
            source: item.source,
            page: item.page,
        })
    })
    .await?;
    all.sort_by(|a, b| a.category.cmp(&b.category));
    Ok(all)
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
    listed(pool, edition, "powers/powers", |item| {
        let extra = Some(text(&item, "extrapointcost")).filter(|c| !c.is_empty());
        Ok(GameAdeptPower {
            cost: text(&item, "points"),
            extra_cost: extra.unwrap_or_else(|| "0".to_string()),
            // "yes"/"True", or the highest level.
            levels: !is_no(&item, "levels"),
            id: item.id,
            name: item.name,
            source: item.source,
            page: item.page,
        })
    })
    .await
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

pub async fn query_complex_forms_db(
    pool: &SqlitePool,
    edition: &str,
) -> Result<Vec<GameComplexForm>, AppError> {
    // SR4 technomancers thread versions of ordinary programs.
    let sr4 = edition == "SR4";
    let kind = match sr4 {
        true => "programs/programs",
        false => "complexforms/complexforms",
    };
    let all = listed(pool, edition, kind, |item| {
        if sr4 && !is_yes(&item, "complexform") {
            return Ok(None);
        }
        let max_rating = match text(&item, "maxrating").as_str() {
            "" => None,
            max => Some(max.parse().map_err(|_| AppError {
                said: None,
                kind: "game_data".to_string(),
                message: format!("{}: maximum rating is '{max}'", item.name),
            })?),
        };
        Ok(Some(GameComplexForm {
            target: text(&item, "target"),
            duration: text(&item, "duration"),
            fading: text(&item, "fv"),
            id: item.id,
            name: item.name,
            source: item.source,
            page: item.page,
            category: item.category,
            max_rating,
        }))
    });
    Ok(all.await?.into_iter().flatten().collect())
}

#[tauri::command]
pub async fn get_complex_forms(
    edition: String,
    state: State<'_, AppState>,
) -> Result<Vec<GameComplexForm>, AppError> {
    let pool = get_game_pool(&state).await?;
    query_complex_forms_db(&pool, &edition).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::setup_game_data_db;
    use personafix_core::model::said::{self, Joint};
    use std::path::PathBuf;

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn lists_only_hold_the_edition_asked_for() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        for (edition, powers, forms, spells) in [("SR4", 89, 71, 253), ("SR5", 109, 38, 363)] {
            let p = query_adept_powers_db(&pool, edition).await.unwrap();
            let f = query_complex_forms_db(&pool, edition).await.unwrap();
            let s = query_spells_db(&pool, edition).await.unwrap();
            // A book that is only there if its owner added it from its pages.
            let known = s.iter().filter(|s| s.source != "SF").count();
            assert_eq!((p.len(), f.len(), known), (powers, forms, spells));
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
    async fn test_query_empty_edition_returns_empty() {
        let pool = setup_game_data_db().await;
        let skills = query_skills_db(&pool, "SR6").await.unwrap();
        assert!(skills.is_empty());
    }

    // -- L3a data smoke (requires a real game_data.db; blocked on backlog P1-1) --

    #[tokio::test]
    #[ignore = "needs game_data.db"]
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
                let list = check_entries_db(&pool, &d, QUALITY, false).await.unwrap();
                list.into_iter()
                    .map(|b| {
                        format!(
                            "{}: {}",
                            b.name,
                            said::list(b.reasons.clone(), Joint::Semicolon)
                        )
                    })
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
            let list = check_entries_db(&pool, &draft(edition, "Human", &[]), QUALITY, false)
                .await
                .unwrap();
            for b in list.iter().step_by(list.len() / 12 + 1) {
                println!(
                    "{edition} {}/{}: {}",
                    list.len(),
                    b.name,
                    said::list(b.reasons.clone(), Joint::Semicolon)
                );
            }
            assert!(!list.iter().any(|b| b.name == free));
            assert!(list.iter().any(|b| b.name == needs));
        }
    }
}
