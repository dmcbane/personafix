//! Texts of the user's own books. Everything in here is invented.

use std::path::{Path, PathBuf};

use personafix_core::model::edition::Edition;
use personafix_data::book_text::{Asked, Missing, describe, file_beside};
use sqlx::{ConnectOptions, Connection, SqlitePool, sqlite::SqliteConnectOptions};

const KIND: &str = "gear/gears";

async fn game() -> SqlitePool {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    personafix_data::MIGRATOR.run(&pool).await.unwrap();
    for (id, name, source) in [
        ("rope", "Rope", "SR5"),
        ("other-rope", "Rope", "XY"),
        ("string", "String", "SR5"),
        ("yarn", "Yarn", "ZZ"),
    ] {
        sqlx::query("INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) VALUES ('SR5', ?, ?, ?, '', ?, '12', '{}')")
            .bind(KIND).bind(id).bind(name).bind(source).execute(&pool).await.unwrap();
    }
    sqlx::query("INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) VALUES ('SR5', 'books/books', 'b', 'Knots', '', '', '', '{\"code\": \"SR5\"}')")
        .execute(&pool).await.unwrap();
    pool
}

async fn texts(folder: &Path) -> PathBuf {
    let file = file_beside(&folder.join("game_data.db"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&file)
        .create_if_missing(true);
    let mut db = options.connect().await.unwrap();
    for sql in [
        "create table texts (edition text, kind text, id text, heading text, exact integer, source text, page text, text text, primary key (edition, kind, id)) without rowid",
        "create table no_pdf (edition text, source text, primary key (edition, source)) without rowid",
        "insert into texts values ('SR5', 'gear/gears', 'rope', 'ROPES', 0, 'SR5', '14', 'Long and thin.')",
        "insert into no_pdf values ('SR5', 'ZZ')",
    ] {
        sqlx::query(sql).execute(&mut db).await.unwrap();
    }
    db.close().await.unwrap();
    file
}

fn asked(id: &str, name: &str, source: &str) -> Asked {
    Asked {
        kinds: vec!["programs/programs".to_string(), KIND.to_string()],
        id: id.to_string(),
        name: name.to_string(),
        source: source.to_string(),
    }
}

#[tokio::test]
async fn an_entry_shows_its_text_and_page() {
    let folder = tempfile::tempdir().unwrap();
    let (game, file) = (game().await, texts(folder.path()).await);
    let found = describe(&game, &file, Edition::SR5, &asked("rope", "", ""))
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!((&*found[0].source, &*found[0].page), ("SR5", "12"));
    assert_eq!(found[0].book, "Knots");
    let text = found[0].text.as_ref().unwrap();
    assert_eq!((&*text.heading, text.exact), ("ROPES", false));
    assert_eq!((&*text.page, &*text.text), ("14", "Long and thin."));
    assert_eq!(found[0].missing, None);
}

#[tokio::test]
async fn what_is_missing_says_why() {
    let folder = tempfile::tempdir().unwrap();
    let (game, file) = (game().await, texts(folder.path()).await);
    let why = async |file: &Path, name: &str| {
        let found = describe(&game, file, Edition::SR5, &asked("", name, "")).await;
        found.unwrap()[0].missing
    };
    assert_eq!(why(&file, "String").await, Some(Missing::NotFound));
    assert_eq!(why(&file, "Yarn").await, Some(Missing::NoPdf));
    let yarn = describe(&game, &file, Edition::SR5, &asked("", "Yarn", "")).await;
    assert_eq!(yarn.unwrap()[0].book, "ZZ");
    let nowhere = folder.path().join("nowhere.db");
    assert_eq!(why(&nowhere, "Rope").await, Some(Missing::NoFile));
    assert!(!nowhere.exists());
    let none = describe(&game, &file, Edition::SR5, &asked("", "Boat", ""))
        .await
        .unwrap();
    assert!(none.is_empty());
}

#[tokio::test]
async fn a_name_that_two_books_have_is_told_apart_by_the_book() {
    let folder = tempfile::tempdir().unwrap();
    let (game, file) = (game().await, texts(folder.path()).await);
    let books = async |id: &str, source: &str| -> Vec<String> {
        let found = describe(&game, &file, Edition::SR5, &asked(id, "Rope", source)).await;
        found.unwrap().into_iter().map(|d| d.source).collect()
    };
    assert_eq!(books("", "").await, ["SR5", "XY"]);
    assert_eq!(books("", "XY").await, ["XY"]);
    assert_eq!(books("other-rope", "").await, ["XY"]);
    // An id from older game data.
    assert_eq!(books("gone", "SR5").await, ["SR5"]);
}

#[tokio::test]
async fn a_file_that_is_no_database_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("texts.db");
    std::fs::write(&file, "This is no database at all, only a line of text.").unwrap();
    let found = describe(&game().await, &file, Edition::SR5, &asked("rope", "", "")).await;
    assert!(found.is_err());
}
