//! House rules: the sets the player keeps on this computer, the one a campaign uses, and the game
//! data as they leave it.

use std::path::{Path, PathBuf};

use personafix_core::model::{
    build::BuildSettings,
    edition::Edition,
    house_rules::HouseRules,
    rule_table::{self, RuleFact},
    said::{Joint, Said, list},
};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use super::{get_pool, parse_edition};
use crate::error::AppError;
use crate::state::AppState;

/// House rules with a name, to give to characters and campaigns. They get a copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleSet {
    pub name: String,
    pub edition: Edition,
    pub house: HouseRules,
}

fn io(what: &str, path: &Path, e: impl std::fmt::Display) -> AppError {
    AppError {
        said: None,
        kind: "io".to_string(),
        message: format!("Can't {what} {}: {e}", path.display()),
    }
}

/// Where the player's own files of this kind are kept.
pub(crate) fn own_file(name: &str) -> Result<PathBuf, AppError> {
    let folder = dirs::data_dir().ok_or_else(|| AppError {
        said: None,
        kind: "io".to_string(),
        message: "This computer has no folder for the app's files".to_string(),
    })?;
    Ok(folder.join("personafix").join(name))
}

/// None yet: an empty list.
pub(crate) fn read_list<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<Vec<T>, AppError> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| io("read", path, e)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(io("read", path, e)),
    }
}

/// Replaces the file at once, so that a crash leaves the old one.
pub(crate) fn write_list<T: Serialize>(path: &Path, all: &[T]) -> Result<(), AppError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| io("make", folder, e))?;
    }
    let new = path.with_extension("new");
    std::fs::write(&new, serde_json::to_string_pretty(all)?).map_err(|e| io("write", &new, e))?;
    std::fs::rename(&new, path).map_err(|e| io("write", path, e))
}

fn refuse(problems: Vec<Said>) -> Result<(), AppError> {
    match problems.is_empty() {
        true => Ok(()),
        false => Err(AppError::validation(Said::of(list(
            problems,
            Joint::Semicolon,
        )))),
    }
}

pub fn save_set(path: &Path, set: RuleSet) -> Result<Vec<RuleSet>, AppError> {
    if set.name.trim().is_empty() {
        return Err(AppError::validation(say!("Give the house rules a name")));
    }
    refuse(set.house.problems(set.edition))?;
    let mut all: Vec<RuleSet> = read_list(path)?;
    match all
        .iter_mut()
        .find(|s| s.name == set.name && s.edition == set.edition)
    {
        Some(old) => *old = set,
        None => all.push(set),
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    write_list(path, &all)?;
    Ok(all)
}

const SETS: &str = "house_rules.json";

#[tauri::command]
pub async fn list_rule_sets(edition: String) -> Result<Vec<RuleSet>, AppError> {
    let edition = parse_edition(&edition)?;
    let mut all: Vec<RuleSet> = read_list(&own_file(SETS)?)?;
    all.retain(|s| s.edition == edition);
    Ok(all)
}

#[tauri::command]
pub async fn save_rule_set(set: RuleSet) -> Result<(), AppError> {
    save_set(&own_file(SETS)?, set)?;
    Ok(())
}

#[tauri::command]
pub async fn delete_rule_set(edition: String, name: String) -> Result<(), AppError> {
    let edition = parse_edition(&edition)?;
    let path = own_file(SETS)?;
    let mut all: Vec<RuleSet> = read_list(&path)?;
    all.retain(|s| s.edition != edition || s.name != name);
    write_list(&path, &all)
}

/// The numbers and yes-or-no rules an edition has.
#[tauri::command]
pub async fn list_rules(edition: String) -> Result<Vec<RuleFact>, AppError> {
    Ok(rule_table::list(parse_edition(&edition)?))
}

/// What new characters of a campaign start with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Start {
    /// None: what the build method says.
    pub house: Option<HouseRules>,
    /// The name of the build method. None: nobody has chosen one.
    pub method: Option<String>,
}

pub async fn campaign_start_db(pool: &SqlitePool) -> Result<Start, AppError> {
    let (json, method): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT house_json, build_method FROM campaigns LIMIT 1")
            .fetch_one(pool)
            .await?;
    let house = json.map(|json| serde_json::from_str(&json)).transpose()?;
    Ok(Start { house, method })
}

pub async fn set_campaign_start_db(pool: &SqlitePool, start: &Start) -> Result<(), AppError> {
    let house = start
        .house
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    sqlx::query("UPDATE campaigns SET house_json = ?, build_method = ?")
        .bind(house)
        .bind(&start.method)
        .execute(pool)
        .await?;
    Ok(())
}

/// Of the open campaign.
#[tauri::command]
pub async fn campaign_start(state: State<'_, AppState>) -> Result<Start, AppError> {
    campaign_start_db(&get_pool(&state).await?).await
}

#[tauri::command]
pub async fn set_campaign_start(start: Start, state: State<'_, AppState>) -> Result<(), AppError> {
    set_campaign_start_db(&get_pool(&state).await?, &start).await
}

/// From here on the lists offer what these rules leave.
#[tauri::command]
pub async fn use_house_rules(
    edition: String,
    house: HouseRules,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let edition = parse_edition(&edition)?;
    game_for(&state, edition, &house).await?;
    Ok(())
}

/// The game data as these rules leave it. The commands that aren't about one character use it too
/// from here on. None: no game data is loaded.
pub async fn game_for(
    state: &AppState,
    edition: Edition,
    house: &HouseRules,
) -> Result<Option<SqlitePool>, AppError> {
    state.follow(edition, house).await
}

pub async fn game_of(
    state: &AppState,
    edition: Edition,
    build: Option<&BuildSettings>,
) -> Result<Option<SqlitePool>, AppError> {
    let house = build.map(|b| b.house.clone()).unwrap_or_default();
    game_for(state, edition, &house).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::setup_test_db;

    #[test]
    fn sets_are_kept_by_name_and_edition() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new").join("sets.json");
        let set = |name: &str, edition, books: &[&str]| RuleSet {
            name: name.to_string(),
            edition,
            house: HouseRules {
                books: Some(books.iter().map(|b| b.to_string()).collect()),
                ..Default::default()
            },
        };
        save_set(&path, set("Street", Edition::SR5, &["A"])).unwrap();
        save_set(&path, set("Street", Edition::SR4, &["B"])).unwrap();
        let all = save_set(&path, set("Street", Edition::SR5, &["C"])).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].house.books, Some(vec!["C".to_string()]));
        assert_eq!(read_list::<RuleSet>(&path).unwrap(), all);
        assert!(save_set(&path, set(" ", Edition::SR5, &[])).is_err());
        let mut wrong = set("Free money", Edition::SR5, &[]);
        wrong.house.rules = [(rule_table::Rule::NuyenPerKarma, 0)].into();
        assert!(save_set(&path, wrong).is_err());
        // A damaged file is reported, and not replaced.
        std::fs::write(&path, "[{").unwrap();
        assert!(save_set(&path, set("New", Edition::SR5, &[])).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[{");
    }

    #[tokio::test]
    async fn a_campaign_remembers_its_rules_and_build_method() {
        let pool = setup_test_db().await;
        crate::commands::campaign::create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        assert_eq!(campaign_start_db(&pool).await.unwrap(), Start::default());
        let house = HouseRules {
            books: Some(vec!["A".to_string()]),
            ..Default::default()
        };
        let method = Some("Street Level".to_string());
        for (house, method) in [(Some(house), method.clone()), (None, method), (None, None)] {
            let start = Start { house, method };
            set_campaign_start_db(&pool, &start).await.unwrap();
            assert_eq!(campaign_start_db(&pool).await.unwrap(), start);
        }
    }
}
