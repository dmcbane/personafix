//! Loads the characters that come with Chummer, for the tests that compare us with it.
#![allow(dead_code)] // each test file uses a different part

use std::path::{Path, PathBuf};

use personafix_core::model::{
    attributes::Attributes,
    character::{CharacterBase, CharacterDraft},
};
use personafix_import_export::{sr4, sr5};
use serde_json::Value;
use sqlx::SqlitePool;

/// File name, the file as JSON, and the character imported from it.
pub type Save = (String, Value, CharacterBase);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub async fn pool() -> SqlitePool {
    let url = format!("sqlite:{}?mode=ro", root().join("game_data.db").display());
    SqlitePool::connect(&url).await.unwrap()
}

fn find(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            find(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
    out.sort();
}

pub async fn sr5_saves() -> Vec<Save> {
    let pool = pool().await;
    let mut paths = vec![];
    let dir = root().join("vendor/chummer5a/Chummer.Tests/TestFiles");
    find(&dir, "chum5", &mut paths);
    assert!(!paths.is_empty());
    let mut out = vec![];
    for path in paths {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let chum = sr5::parse_file(&path).unwrap();
        let base = sr5::map::import_sr5(&chum, &pool, "c", "id").await;
        let base = base.unwrap_or_else(|e| panic!("{name}: {e}"));
        out.push((name, chum.raw, base));
    }
    out
}

/// The SR4 characters in one folder of its saves; "" for all.
pub async fn sr4_saves(folder: &str) -> Vec<Save> {
    let pool = pool().await;
    let saves = root().join("vendor/ChummerGenSR4/bin/saves");
    let mut paths = vec![];
    find(&saves.join(folder), "chum", &mut paths);
    let mut out = vec![];
    for path in paths {
        let name = path.strip_prefix(&saves).unwrap().display().to_string();
        let raw = sr4::parse_file(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let base = sr4::import_sr4(&raw, &pool, "c", "id").await;
        let base = base.unwrap_or_else(|e| panic!("{name}: {e}"));
        out.push((name, raw, base));
    }
    out
}

pub fn as_draft(base: &CharacterBase) -> CharacterDraft {
    let mut json = serde_json::to_value(base).unwrap();
    json["creation_points_spent"] = 0.into();
    json["nuyen_spent"] = 0.into();
    serde_json::from_value(json).unwrap()
}

pub fn physical_and_mental(a: &Attributes) -> [(&'static str, i32); 9] {
    [
        ("BOD", a.body),
        ("AGI", a.agility),
        ("REA", a.reaction),
        ("STR", a.strength),
        ("CHA", a.charisma),
        ("INT", a.intuition),
        ("LOG", a.logic),
        ("WIL", a.willpower),
        ("EDG", a.edge),
    ]
    .map(|(code, value)| (code, i32::from(value)))
}

pub fn saved_attribute(raw: &Value, code: &str, field: &str) -> i32 {
    let all = raw["attributes"]["attribute"].as_array().unwrap();
    let found = all.iter().find(|a| a["name"] == code).unwrap();
    found[field].as_str().unwrap().parse().unwrap()
}
