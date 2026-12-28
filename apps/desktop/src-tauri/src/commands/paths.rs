use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentCampaign {
    pub path: String,
    pub name: String,
    pub last_opened: String,
}

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Phones have their own idea of where an app keeps its files, and say it when the app starts.
#[cfg(mobile)]
pub(crate) fn keep_files_in(folder: PathBuf) {
    // Android starts the app's window anew in the same process: it is the same folder then.
    let _ = FOLDER.set(folder);
}

fn folder_of(said: Option<&PathBuf>, usual: Option<PathBuf>) -> Option<PathBuf> {
    said.cloned()
        .or_else(|| usual.map(|folder| folder.join("personafix")))
}

/// Where the app keeps its files.
pub(crate) fn own_folder() -> Option<PathBuf> {
    folder_of(FOLDER.get(), dirs::data_dir())
}

// -- Recent campaigns helpers (filesystem, no pool needed) --

fn recent_campaigns_path() -> Option<PathBuf> {
    own_folder().map(|folder| folder.join("recent_campaigns.json"))
}

fn unix_now_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn list_error(path: &Path, why: impl std::fmt::Display) -> AppError {
    AppError {
        said: None,
        kind: "io".to_string(),
        message: format!("{}: {why}", path.display()),
    }
}

fn read_recent(path: &Path) -> Result<Vec<RecentCampaign>, AppError> {
    let text = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        read => read.map_err(|e| list_error(path, e))?,
    };
    serde_json::from_str(&text).map_err(|e| list_error(path, e))
}

/// Puts a campaign first. A list that can't be read is left as it is.
fn record_recent(path: &Path, campaign: &str, name: &str) -> Result<(), AppError> {
    let mut recents = read_recent(path)?;
    recents.retain(|r| r.path != campaign);
    recents.insert(
        0,
        RecentCampaign {
            path: campaign.to_string(),
            name: name.to_string(),
            last_opened: unix_now_string(),
        },
    );
    recents.truncate(10);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| list_error(parent, e))?;
    }
    // Written beside it first, so that a crash can't leave half a list.
    let new = path.with_extension("json.new");
    std::fs::write(&new, serde_json::to_string_pretty(&recents)?)
        .map_err(|e| list_error(&new, e))?;
    std::fs::rename(&new, path).map_err(|e| list_error(path, e))
}

/// A campaign opens all the same when the list can't be written. The home screen, which asks for
/// the list next, says why.
pub(super) async fn remember_campaign(state: &AppState, campaign: &str, name: &str) {
    let done = match recent_campaigns_path() {
        Some(path) => record_recent(&path, campaign, name),
        None => Ok(()),
    };
    *state.recents_problem.lock().await = done.err();
}

pub(super) fn campaigns_dir() -> PathBuf {
    own_folder()
        .unwrap_or_else(|| PathBuf::from("./personafix"))
        .join("campaigns")
}

/// Returns the path where .srx campaign files are stored.
#[tauri::command]
pub async fn get_campaigns_dir() -> Result<String, AppError> {
    let dir = campaigns_dir();
    std::fs::create_dir_all(&dir).ok();
    Ok(dir.to_string_lossy().into_owned())
}

/// Project root directory (workspace root, not src-tauri/).
pub(super) fn project_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
}

/// Resolve a path: absolute paths used as-is, relative paths resolved
/// against the project root (not the working directory, which Tauri
/// sets to src-tauri/).
pub(super) fn resolve_path(path: &str) -> PathBuf {
    let p = PathBuf::from(path);
    if p.is_absolute() {
        p
    } else {
        project_root().join(&p)
    }
}

/// Debug command: check if a file exists and return info about paths.
#[tauri::command]
pub fn debug_check_file(path: String) -> Result<String, AppError> {
    let abs_path = resolve_path(&path);
    let cwd = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    let exists = abs_path.exists();
    let is_file = abs_path.is_file();
    let size = if exists {
        std::fs::metadata(&abs_path)
            .map(|m| format!("{} bytes", m.len()))
            .unwrap_or_else(|e| format!("error: {e}"))
    } else {
        "N/A".to_string()
    };

    Ok(format!(
        "Input path: {}\nProject root: {}\nWorking dir: {}\nResolved to: {}\nExists: {}\nIs file: {}\nSize: {}",
        path,
        project_root().display(),
        cwd,
        abs_path.display(),
        exists,
        is_file,
        size
    ))
}

#[tauri::command]
pub async fn get_recent_campaigns(
    state: State<'_, AppState>,
) -> Result<Vec<RecentCampaign>, AppError> {
    if let Some(problem) = state.recents_problem.lock().await.take() {
        return Err(problem);
    }
    recent_campaigns_path().map_or(Ok(vec![]), |path| read_recent(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_says_where_files_are_kept() {
        let (phone, usual) = (PathBuf::from("/data/app"), PathBuf::from("/home/me"));
        assert_eq!(folder_of(Some(&phone), Some(usual.clone())), Some(phone));
        assert_eq!(
            folder_of(None, Some(usual)),
            Some("/home/me/personafix".into())
        );
        assert_eq!(folder_of(None, None), None);
    }

    #[test]
    fn the_last_opened_comes_first_and_once() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("own").join("recent.json");
        assert!(read_recent(&list).unwrap().is_empty());
        for (path, name) in [("a", "A"), ("b", "B"), ("a", "New A")] {
            record_recent(&list, path, name).unwrap();
        }
        let names: Vec<_> = read_recent(&list).unwrap();
        let names: Vec<_> = names.into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["New A", "B"]);
    }

    #[test]
    fn a_list_that_cannot_be_read_is_reported_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("recent.json");
        std::fs::write(&list, "[{\"path\": ").unwrap();
        let problem = read_recent(&list).unwrap_err();
        assert!(problem.message.contains("recent.json"), "{problem}");
        assert!(record_recent(&list, "a", "A").is_err());
        assert_eq!(std::fs::read_to_string(&list).unwrap(), "[{\"path\": ");
    }
}
