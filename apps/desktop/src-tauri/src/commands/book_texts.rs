//! Shows what the user's own books say about something. What this gives is only for the screen.

use std::path::Path;

use personafix_data::book_text::{Asked, Described, describe, file_beside};
use sqlx::SqlitePool;
use tauri::State;

use super::{get_game_pool, no_game_data, parse_edition};
use crate::error::AppError;
use crate::state::AppState;

/// `game_data`: where the game data was loaded from. The texts are in a folder beside it.
pub async fn describe_db(
    game: &SqlitePool,
    game_data: &Path,
    edition: &str,
    asked: &Asked,
) -> Result<Vec<Described>, AppError> {
    let edition = parse_edition(edition)?;
    let file = file_beside(game_data);
    let found = describe(game, &file, edition, asked).await;
    found.map_err(|e| AppError {
        said: None,
        kind: "book_texts".to_string(),
        message: format!("{}: {e}", file.display()),
    })
}

/// `id`, `source`: empty if they aren't known.
#[tauri::command]
pub async fn describe_entry(
    edition: String,
    kinds: Vec<String>,
    id: String,
    name: String,
    source: String,
    state: State<'_, AppState>,
) -> Result<Vec<Described>, AppError> {
    let game = get_game_pool(&state).await?;
    let file = state.game_data_file().await.ok_or_else(no_game_data)?;
    let asked = Asked {
        kinds,
        id,
        name,
        source,
    };
    describe_db(&game, &file, &edition, &asked).await
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use personafix_core::model::attributes::Metatype;
    use personafix_core::model::edition::Edition;
    use personafix_core::sheets::shared::Share;
    use serde_json::json;
    use sqlx::{ConnectOptions, Connection, sqlite::SqliteConnectOptions};

    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{
        create_character_db, get_character_base_db, get_character_db, save_character_base_db,
    };
    use crate::commands::import_export::{export_character_json_db, export_chummer_character_db};
    use crate::commands::sheets::{Data, Format, Wanted, file_db, load};
    use crate::commands::tabletop::export_tabletop_db;
    use crate::commands::test_support::game_file;
    use crate::hub::commands::look;
    use crate::pages::Paper;
    use personafix_import_export::tabletop::Target;

    const MARK: &str = "Honkmarked canvas";

    fn tent() -> Asked {
        Asked {
            kinds: vec!["gear/gears".to_string()],
            id: "tent".to_string(),
            ..Asked::default()
        }
    }

    /// The game data has a tent, and the books a text about it.
    async fn texts(game_data: &Path) {
        let file = file_beside(game_data);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let options = SqliteConnectOptions::new().filename(&file);
        let mut db = options.create_if_missing(true).connect().await.unwrap();
        for sql in [
            "CREATE TABLE texts (edition, kind, id, heading, exact, source, page, text)",
            "CREATE TABLE no_pdf (edition, source)",
        ] {
            sqlx::query(sql).execute(&mut db).await.unwrap();
        }
        for edition in ["SR4", "SR5", "SR6"] {
            sqlx::query("INSERT INTO texts VALUES (?, 'gear/gears', 'tent', 'TENT', 1, ?, '7', ?)")
                .bind(edition)
                .bind(edition)
                .bind(MARK)
                .execute(&mut db)
                .await
                .unwrap();
        }
        db.close().await.unwrap();
    }

    /// The accept rule of PF-45: whatever leaves the app has nothing of the books' texts.
    #[tokio::test]
    async fn texts_are_shown_and_never_leave() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        let game = game_file(folder.path()).await;
        let game_data = at("game.db");
        texts(&game_data).await;
        for edition in ["SR4", "SR6"] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES (?, 'gear/gears', 'tent', 'Tent', '', ?, '', '{\"name\": \"Tent\"}')",
            )
            .bind(edition)
            .bind(edition)
            .execute(&game)
            .await
            .unwrap();
        }
        // The file for tabletops isn't made without any skills.
        for edition in ["SR4", "SR5", "SR6"] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, data_json) \
                 VALUES (?, 'skills/skills', 'camping', 'Camping', 'Outdoors', ?)",
            )
            .bind(edition)
            .bind(json!({"name": "Camping", "attribute": "WIL", "default": "True", "untrained": true}).to_string())
            .execute(&game)
            .await
            .unwrap();
        }

        let url = format!("sqlite:{}?mode=rwc", at("own.srx").display());
        let pool = SqlitePool::connect(&url).await.unwrap();
        personafix_data::MIGRATOR.run(&pool).await.unwrap();
        create_campaign_db(&pool, "c", "Campaign", "SR5")
            .await
            .unwrap();
        let human = Metatype::Human;
        create_character_db(&pool, "a", "c", &Edition::SR5, "Razor", &human, None)
            .await
            .unwrap();
        let mut base = get_character_base_db(&pool, "a").await.unwrap();
        let owned = json!([{
            "id": "t", "kind": "gear/gears", "catalog_id": "tent", "name": "Tent", "rating": 0,
            "quantity": 1.0, "choice": "", "data": {"source": "SR5", "page": "7"}, "children": [],
        }]);
        base.items = serde_json::from_value(owned).unwrap();
        save_character_base_db(&pool, &base).await.unwrap();

        // Without this the rest would prove nothing.
        let shown = describe_db(&game, &game_data, "SR5", &tent())
            .await
            .unwrap();
        assert_eq!(shown[0].text.as_ref().unwrap().text, MARK);

        let mut out: Vec<(&str, Vec<u8>)> = vec![];
        let share = Share {
            notes: true,
            description: true,
            portrait: true,
        };
        let data = Data::Same(Some(&game));
        let seen = look(&pool, data, Some(&game), "a", share, "en", Paper::A4).await;
        out.push(("the hub", seen.unwrap().content.into_bytes()));

        for (what, format) in [("text", Format::Text), ("html", Format::Html)] {
            let wanted: Wanted = serde_json::from_value(json!({"characters": ["a"]})).unwrap();
            let data = Data::Same(Some(&game));
            out.push((what, file_db(&pool, data, wanted, format).await.unwrap()));
        }
        // Plugins and sheets of one's own get what they show from here.
        let character = get_character_db(&pool, "a").await.unwrap();
        let loaded = load(&pool, Some(&game), "a", character).await.unwrap();
        let all = serde_json::to_vec(&loaded.character).unwrap();
        out.push(("the character", all));

        let written = |name: &str| at(name).to_str().unwrap().to_string();
        export_character_json_db(&pool, "a", &written("a.json"))
            .await
            .unwrap();
        export_chummer_character_db(&pool, &game, "a", &written("a.chum5"))
            .await
            .unwrap();
        export_tabletop_db(
            &pool,
            Some(&game),
            "a",
            &written("a.tabletop.json"),
            Target::Sr5,
        )
        .await
        .unwrap();
        create_campaign_db(&pool, "d", "Campaign", "SR6")
            .await
            .unwrap();
        let limits = serde_json::from_value(json!({
            "metatype": "Human", "edition": "SR6", "body": [1, 6], "agility": [1, 6],
            "reaction": [1, 6], "strength": [1, 6], "willpower": [1, 6], "logic": [1, 6],
            "intuition": [1, 6], "charisma": [1, 6], "edge": [1, 5],
        }));
        let limits = Some(limits.unwrap());
        create_character_db(
            &pool,
            "b",
            "d",
            &Edition::SR6,
            "Edge",
            &human,
            limits.as_ref(),
        )
        .await
        .unwrap();
        let mut sixth = get_character_base_db(&pool, "b").await.unwrap();
        sixth.items = base.items.clone();
        save_character_base_db(&pool, &sixth).await.unwrap();
        let shown = describe_db(&game, &game_data, "SR6", &tent())
            .await
            .unwrap();
        assert_eq!(shown[0].text.as_ref().unwrap().text, MARK);
        for (name, target) in [
            ("b.sixth.json", Target::SixthWorld),
            ("b.german.json", Target::SixthGerman),
            ("b.foundry.json", Target::SixthFoundry),
        ] {
            export_tabletop_db(&pool, Some(&game), "b", &written(name), target)
                .await
                .unwrap();
            out.push((name, std::fs::read(at(name)).unwrap()));
        }
        create_campaign_db(&pool, "e", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(&pool, "f", "e", &Edition::SR4, "Fourth", &human, None)
            .await
            .unwrap();
        let mut fourth = get_character_base_db(&pool, "f").await.unwrap();
        fourth.items = base.items.clone();
        save_character_base_db(&pool, &fourth).await.unwrap();
        let shown = describe_db(&game, &game_data, "SR4", &tent())
            .await
            .unwrap();
        assert_eq!(shown[0].text.as_ref().unwrap().text, MARK);
        let path = written("f.xml");
        export_tabletop_db(&pool, Some(&game), "f", &path, Target::Sr4)
            .await
            .unwrap();
        out.push(("f.xml", std::fs::read(at("f.xml")).unwrap()));
        pool.close().await;
        game.close().await;
        for name in ["a.json", "a.chum5", "a.tabletop.json", "own.srx", "game.db"] {
            out.push((name, std::fs::read(at(name)).unwrap()));
        }

        let has = |content: &[u8], text: &str| {
            let wanted = text.as_bytes();
            content.windows(wanted.len()).any(|w| w == wanted)
        };
        for (what, content) in &out {
            // The tent itself is in all of them.
            assert!(has(content, "Tent"), "{what}");
            assert!(!has(content, MARK), "{what}");
        }
        assert!(has(&std::fs::read(file_beside(&game_data)).unwrap(), MARK));
    }

    /// Nothing else may read them. Whoever needs to add a file here must first make sure that the
    /// texts don't get into anything that is saved or sent.
    #[test]
    fn only_this_command_reads_the_texts() {
        fn all(folder: PathBuf, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => all(path, out),
                    false => out.push(path),
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let mut files = vec![];
        for folder in [
            "apps/desktop/src-tauri/src",
            "crates/data/src",
            "crates/core/src",
            "crates/import-export/src",
            "crates/hub/src",
        ] {
            all(root.join(folder), &mut files);
        }
        let reads = |path: &&PathBuf| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            ["book_text::", "book-text/", "describe_db"]
                .iter()
                .any(|word| text.contains(word))
        };
        let mut readers: Vec<_> = files.iter().filter(reads).collect();
        readers.sort();
        let names = readers.iter().map(|p| p.file_name().unwrap());
        let names: Vec<_> = names.map(|n| n.to_str().unwrap()).collect();
        assert_eq!(names, ["book_texts.rs", "book_text.rs"]);
    }
}
