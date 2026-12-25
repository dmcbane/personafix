use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentCampaign {
    pub path: String,
    pub name: String,
    pub last_opened: String,
}

// -- Recent campaigns helpers (filesystem, no pool needed) --

fn recent_campaigns_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("personafix").join("recent_campaigns.json"))
}

fn unix_now_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

pub fn get_recent_campaigns_sync() -> Vec<RecentCampaign> {
    let path = match recent_campaigns_path() {
        Some(p) => p,
        None => return vec![],
    };
    if !path.exists() {
        return vec![];
    }
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn record_recent_campaign_sync(path: &str, name: &str) {
    let json_path = match recent_campaigns_path() {
        Some(p) => p,
        None => return,
    };
    let mut recents = get_recent_campaigns_sync();
    recents.retain(|r| r.path != path);
    recents.insert(
        0,
        RecentCampaign {
            path: path.to_string(),
            name: name.to_string(),
            last_opened: unix_now_string(),
        },
    );
    recents.truncate(10);
    if let Some(parent) = json_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&recents) {
        let _ = std::fs::write(&json_path, json);
    }
}

pub(super) fn campaigns_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("personafix")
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
pub async fn get_recent_campaigns() -> Result<Vec<RecentCampaign>, AppError> {
    Ok(get_recent_campaigns_sync())
}

#[tauri::command]
pub async fn record_recent_campaign(path: String, name: String) -> Result<(), AppError> {
    record_recent_campaign_sync(&path, &name);
    Ok(())
}
