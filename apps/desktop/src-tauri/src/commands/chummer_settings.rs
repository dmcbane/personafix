//! The house rules of characters imported from Chummer. Their files only name the settings they
//! were made with.

use std::path::Path;

use personafix_core::model::{edition::Edition, said::Said};
use personafix_core::say;
use personafix_data::settings_file::{self, Table, note};
use personafix_import_export::sr4;
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::State;

use super::character::{get_character_base_db, save_character_base};
use super::house_rules::own_file;
use super::import_export::import_chummer_character_db;
use super::{custom_data, get_pool, original_data};
use crate::error::AppError;
use crate::state::AppState;

/// The settings a character's file names.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedSettings {
    pub name: String,
    /// They come with the game data, so no file is needed.
    pub known: bool,
    /// Where the file seems to be.
    pub near: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Imported {
    pub id: String,
    /// What the player should know about the settings. It is in the character's notes as well.
    pub told: Option<Said>,
}

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError {
        said: None,
        kind: "import".to_string(),
        message: e.to_string(),
    }
}

/// None for files the importer will refuse.
fn edition(character: &Path) -> Option<Edition> {
    let extension = character.extension()?.to_str()?.to_lowercase();
    match extension.as_str() {
        "chum5" => Some(Edition::SR5),
        "chum" => Some(Edition::SR4),
        _ => None,
    }
}

fn name_in(character: &Path) -> Result<String, AppError> {
    // Both editions' files are read alike as far as this goes.
    let file = sr4::parse_file(character).map_err(failed)?;
    Ok(file["settings"].as_str().unwrap_or_default().to_string())
}

pub async fn named_settings(
    game: &SqlitePool,
    character: &Path,
) -> Result<NamedSettings, AppError> {
    let mut out = NamedSettings {
        name: name_in(character)?,
        known: false,
        near: None,
    };
    if let Some(edition) = edition(character) {
        let built_in = settings_file::built_in(game, edition, &out.name).await?;
        out.known = built_in.is_some();
    }
    if !out.known && !out.name.is_empty() {
        let near = settings_file::nearby(character, &out.name);
        out.near = near.map(|p| p.display().to_string());
    }
    Ok(out)
}

/// `chosen` is the settings file, or a folder it is in.
async fn table(
    game: &SqlitePool,
    character: &Path,
    name: &str,
    chosen: Option<&Path>,
) -> Result<Option<Table>, AppError> {
    let Some(edition) = edition(character) else {
        return Ok(None);
    };
    Ok(match chosen {
        Some(path) => {
            let file = settings_file::locate(path, name)?;
            Some(settings_file::read(game, edition, &file).await?)
        }
        None => settings_file::built_in(game, edition, name).await?,
    })
}

/// `folders` is the list of custom data on this computer.
pub async fn import_with_settings(
    campaigns: &SqlitePool,
    game: &SqlitePool,
    folders: &Path,
    campaign_id: &str,
    character: &str,
    chosen: Option<&Path>,
) -> Result<Imported, AppError> {
    let path = Path::new(character);
    let (mut table, mut name) = (None, String::new());
    // Settings that can't be read are told before there is a character.
    if edition(path).is_some() {
        name = name_in(path)?;
        table = self::table(game, path, &name, chosen).await?;
    }
    if let Some(table) = &mut table {
        let data = custom_data::found(folders, table.edition, &table.house.data)?;
        let chosen = custom_data::chosen(folders, table.edition, &data)?;
        table.house.data = data;
        table.left_out.extend(chosen.notes);
    }
    let id = import_chummer_character_db(campaigns, game, campaign_id, character).await?;
    if table.is_none() && name.is_empty() {
        return Ok(Imported { id, told: None });
    }
    let mut base = get_character_base_db(campaigns, &id).await?;
    let told = match table {
        Some(table) => {
            table.give_to(&mut base);
            table.told()
        }
        None => {
            let text = say!(
                "Made with the settings \"{name}\", which weren't there when it was imported. It \
                 follows the rulebook.",
                name
            );
            note(&mut base, &text);
            Some(text)
        }
    };
    save_character_base(&mut *campaigns.acquire().await?, &base).await?;
    Ok(Imported { id, told })
}

#[tauri::command]
pub async fn chummer_settings(
    chum_path: String,
    state: State<'_, AppState>,
) -> Result<NamedSettings, AppError> {
    named_settings(&original_data(&state).await?, Path::new(&chum_path)).await
}

#[tauri::command]
pub async fn import_chummer_character(
    campaign_id: String,
    chum_path: String,
    settings: Option<String>,
    state: State<'_, AppState>,
) -> Result<Imported, AppError> {
    let pool = get_pool(&state).await?;
    let game = original_data(&state).await?;
    let folders = own_file(custom_data::LIST)?;
    let chosen = settings.as_deref().map(|s| Path::new(s.trim()));
    import_with_settings(&pool, &game, &folders, &campaign_id, &chum_path, chosen).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::list_characters_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::rule_table::Rule;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

    async fn game() -> SqlitePool {
        let url = format!("sqlite:{ROOT}/game_data.db?mode=ro");
        SqlitePool::connect(&url).await.unwrap()
    }

    #[tokio::test]
    #[ignore = "needs vendor/ and game_data.db"]
    async fn an_imported_character_gets_the_rules_of_its_settings() {
        let (pool, game) = (setup_test_db().await, game().await);
        create_campaign_db(&pool, "c1", "C", "SR4").await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let list = folder.path().join("none.json");
        let sample = format!("{ROOT}/vendor/ChummerGenSR4/bin/saves/examples/Technomancer.chum");
        let named = named_settings(&game, Path::new(&sample)).await.unwrap();
        assert_eq!((named.name.as_str(), named.known), ("default.xml", false));
        assert!(named.near.unwrap().ends_with("settings/default.xml"));

        let settings = "<settings><name>Ours</name><karmacost><karmaattribute>3</karmaattribute>\
            </karmacost><customdatadirectorynames><customdatadirectoryname><directoryname>Extra\
            </directoryname><enabled>True</enabled></customdatadirectoryname>\
            </customdatadirectorynames></settings>";
        std::fs::write(folder.path().join("default.xml"), settings).unwrap();
        let give = async |chosen: Option<&Path>| {
            import_with_settings(&pool, &game, &list, "c1", &sample, chosen).await
        };
        let id = give(Some(folder.path())).await.unwrap().id;
        let base = get_character_base_db(&pool, &id).await.unwrap();
        assert!(base.notes.contains("\"Extra\" isn't on this computer"));
        let house = base.build.unwrap().house;
        assert_eq!(house.name, "Ours");
        assert_eq!(house.rules, [(Rule::AttributeKarma, 3)].into());

        let id = give(None).await.unwrap().id;
        let base = get_character_base_db(&pool, &id).await.unwrap();
        assert!(
            base.notes
                .contains("settings \"default.xml\", which weren't there")
        );
        assert!(base.build.unwrap().house.rules.is_empty());

        // Nothing is imported when they can't be read.
        std::fs::write(folder.path().join("default.xml"), "<settings/>").unwrap();
        assert!(give(Some(folder.path())).await.is_err());
        let all = list_characters_db(&pool, "c1").await.unwrap();
        assert_eq!(all.len(), 2);
    }
}
