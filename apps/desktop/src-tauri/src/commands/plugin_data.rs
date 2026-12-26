//! What plugins keep about characters. It is in the campaign and in our JSON files, both of which
//! come from other people too, and never in a Chummer file.

use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::AppError;
use crate::plugins::{is_line, manifest::is_id};

const BIGGEST: usize = 64 << 10;
/// Plugins with data about one character.
const MOST: usize = 50;
/// So that it can be read again inside something else.
const DEEPEST: usize = 20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginData {
    pub plugin: String,
    /// The plugin's, for when it isn't there.
    pub name: String,
    pub data: Value,
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(all) => 1 + all.iter().map(depth).max().unwrap_or(0),
        Value::Object(all) => 1 + all.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

impl PluginData {
    /// Its data as text, if it can be kept.
    fn check(&self) -> Result<String, String> {
        if !is_id(&self.plugin) || !is_line(&self.name, 60) {
            return Err("the id or name of a plugin is odd".to_string());
        }
        if depth(&self.data) > DEEPEST {
            return Err(format!(
                "the data has more than {DEEPEST} lists inside each other"
            ));
        }
        let text = self.data.to_string();
        match text.len() > BIGGEST {
            true => Err(format!("the data is larger than {} KB", BIGGEST >> 10)),
            false => Ok(text),
        }
    }
}

pub fn check_all(all: &[PluginData]) -> Result<(), AppError> {
    if all.len() > MOST {
        let message = say!(
            "More than {n} plugins have data about the character",
            n = MOST
        );
        return Err(AppError::validation(message));
    }
    for one in all {
        one.check().map_err(|e| {
            AppError::validation(format!("Data of the plugin {:?}: {e}", one.plugin))
        })?;
    }
    Ok(())
}

/// The text to keep, if it can be kept beside what is there.
pub async fn check_db(
    db: &mut SqliteConnection,
    character_id: &str,
    new: &PluginData,
) -> Result<String, AppError> {
    let text = new.check().map_err(AppError::validation)?;
    let (others,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM plugin_data WHERE character_id = ? AND plugin_id <> ?",
    )
    .bind(character_id)
    .bind(&new.plugin)
    .fetch_one(&mut *db)
    .await?;
    if others >= MOST as i64 {
        let message = say!(
            "{n} other plugins have data about the character already",
            n = MOST
        );
        return Err(AppError::validation(message));
    }
    Ok(text)
}

pub async fn save_db(
    db: &mut SqliteConnection,
    character_id: &str,
    new: &PluginData,
) -> Result<(), AppError> {
    let text = check_db(db, character_id, new).await?;
    sqlx::query(
        "INSERT INTO plugin_data (character_id, plugin_id, name, data_json) VALUES (?, ?, ?, ?)
         ON CONFLICT (character_id, plugin_id)
         DO UPDATE SET name = excluded.name, data_json = excluded.data_json",
    )
    .bind(character_id)
    .bind(&new.plugin)
    .bind(&new.name)
    .bind(text)
    .execute(db)
    .await?;
    Ok(())
}

/// All of it, or an error if some of it can't be one of ours.
pub async fn load_db(pool: &SqlitePool, character_id: &str) -> Result<Vec<PluginData>, AppError> {
    // A little more than there may be, to notice a file that someone made by hand.
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT substr(plugin_id, 1, 100), substr(name, 1, 100), substr(data_json, 1, ?)
         FROM plugin_data WHERE character_id = ? ORDER BY plugin_id LIMIT ?",
    )
    .bind(BIGGEST as i64 + 1)
    .bind(character_id)
    .bind(MOST as i64 + 1)
    .fetch_all(pool)
    .await?;
    let read = |(plugin, name, text): (String, String, String)| {
        let data = serde_json::from_str(&text).map_err(|e| {
            AppError::validation(format!(
                "What the plugin {plugin:?} kept can't be read: {e}"
            ))
        })?;
        Ok(PluginData { plugin, name, data })
    };
    let all: Vec<PluginData> = rows
        .into_iter()
        .map(read)
        .collect::<Result<_, AppError>>()?;
    check_all(&all)?;
    Ok(all)
}

/// What one plugin has kept, whatever state the others' is in.
pub async fn of_plugin_db(
    pool: &SqlitePool,
    character_id: &str,
    plugin: &str,
) -> Result<Option<Value>, AppError> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT substr(data_json, 1, ?) FROM plugin_data WHERE character_id = ? AND plugin_id = ?",
    )
    .bind(BIGGEST as i64 + 1)
    .bind(character_id)
    .bind(plugin)
    .fetch_optional(pool)
    .await?;
    let read = |(text,): (String,)| match serde_json::from_str::<Value>(&text) {
        Ok(data) if text.len() <= BIGGEST && depth(&data) <= DEEPEST => Ok(data),
        _ => Err(AppError::validation(say!(
            "What it kept about the character can't be read. Switch it off to delete that"
        ))),
    };
    row.map(read).transpose()
}

/// Ids and names of the plugins, whatever state the data is in.
pub async fn list_db(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<Vec<(String, String)>, AppError> {
    let rows = sqlx::query_as(
        "SELECT substr(plugin_id, 1, 100), substr(name, 1, 100)
         FROM plugin_data WHERE character_id = ? ORDER BY plugin_id LIMIT 200",
    );
    Ok(rows.bind(character_id).fetch_all(pool).await?)
}

pub async fn delete_db(
    pool: &SqlitePool,
    character_id: &str,
    plugin: &str,
) -> Result<(), AppError> {
    let done = sqlx::query("DELETE FROM plugin_data WHERE character_id = ? AND plugin_id = ?")
        .bind(character_id)
        .bind(plugin)
        .execute(pool)
        .await?;
    match done.rows_affected() {
        0 => Err(AppError::not_found("data of the plugin", plugin)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::create_character_db;
    use crate::commands::import_export::{
        export_character_json_db, export_chummer_character_db, import_character_json_db,
    };
    use crate::commands::test_support::{setup_game_data_db, setup_test_db};
    use personafix_core::model::{attributes::Metatype, edition::Edition};
    use serde_json::json;

    async fn campaign() -> SqlitePool {
        let pool = setup_test_db().await;
        let made = create_campaign_db(&pool, "c1", "Campaign", "SR5").await;
        made.unwrap();
        let (sr5, human) = (Edition::SR5, Metatype::Human);
        let made = create_character_db(&pool, "a", "c1", &sr5, "A", &human, None).await;
        made.unwrap();
        pool
    }

    fn kept(plugin: &str, data: Value) -> PluginData {
        PluginData {
            plugin: plugin.to_string(),
            name: "Mine".to_string(),
            data,
        }
    }

    async fn save(pool: &SqlitePool, new: &PluginData) -> Result<(), AppError> {
        save_db(&mut pool.acquire().await.unwrap(), "a", new).await
    }

    #[tokio::test]
    async fn data_is_in_our_files_and_not_in_chummers() {
        let pool = campaign().await;
        assert!(load_db(&pool, "a").await.unwrap().is_empty());
        let (one, two) = (kept("one", json!({"secret": 1})), kept("two", json!([2])));
        save(&pool, &kept("one", json!(null))).await.unwrap();
        for new in [&one, &two] {
            save(&pool, new).await.unwrap();
        }
        assert_eq!(
            load_db(&pool, "a").await.unwrap(),
            [one.clone(), two.clone()]
        );

        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name).to_str().unwrap().to_string();
        let json = path("a.json");
        export_character_json_db(&pool, "a", &json).await.unwrap();
        let id = import_character_json_db(&pool, "c1", &json).await.unwrap();
        assert_eq!(load_db(&pool, &id).await.unwrap(), [one, two.clone()]);
        let (game, chummer) = (setup_game_data_db().await, path("a.chum5"));
        let made = export_chummer_character_db(&pool, &game, "a", &chummer).await;
        made.unwrap();
        assert!(!std::fs::read_to_string(chummer).unwrap().contains("secret"));

        delete_db(&pool, "a", "one").await.unwrap();
        assert!(delete_db(&pool, "a", "one").await.is_err());
        assert_eq!(load_db(&pool, "a").await.unwrap(), [two]);
    }

    #[tokio::test]
    async fn too_much_or_odd_data_is_refused() {
        let pool = campaign().await;
        let deep = (0..21).fold(json!(1), |inside, _| json!([inside]));
        for (new, why) in [
            (kept("one", json!("x".repeat(BIGGEST))), "larger than 64 KB"),
            (kept("one", deep), "inside each other"),
            (kept("../one", json!(1)), "odd"),
        ] {
            let error = save(&pool, &new).await.unwrap_err();
            assert!(error.message.contains(why), "{error}");
        }
        for i in 0..MOST {
            let new = kept(&format!("plugin-{i}"), json!(1));
            save(&pool, &new).await.unwrap();
        }
        save(&pool, &kept("plugin-0", json!(2))).await.unwrap();
        assert!(save(&pool, &kept("more", json!(1))).await.is_err());

        // Files made by hand.
        let hostile = [
            "{",
            &"[".repeat(5000),
            &format!("\"{}\"", "x".repeat(BIGGEST)),
        ];
        for text in hostile {
            let put =
                sqlx::query("UPDATE plugin_data SET data_json = ? WHERE plugin_id = 'plugin-0'");
            put.bind(text).execute(&pool).await.unwrap();
            assert!(load_db(&pool, "a").await.is_err());
        }
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.json");
        let path = path.to_str().unwrap();
        delete_db(&pool, "a", "plugin-0").await.unwrap();
        export_character_json_db(&pool, "a", path).await.unwrap();
        let file = std::fs::read_to_string(path).unwrap();
        for (from, to) in [("plugin-1\"", "../x\""), ("\"Mine\"", "\"a\\u202eb\"")] {
            std::fs::write(path, file.replace(from, to)).unwrap();
            assert!(import_character_json_db(&pool, "c1", path).await.is_err());
        }
    }
}
