//! What the user's own books say about an entry of the game data, see `docs/book-texts.md`.
//!
//! The texts are in a file of their own that `tools/book_text` makes on the user's machine. They
//! never go in the game data or in a character, so that nothing can send, export or print them:
//! they are only read here, one at a time, to be shown.

use std::path::{Path, PathBuf};

use personafix_core::model::edition::Edition;
use serde::Serialize;
use sqlx::{ConnectOptions, SqliteConnection, SqlitePool, sqlite::SqliteConnectOptions};

use crate::DataResult;

/// Where the texts are if the game data is this file. The folder `vendor` is in no repository.
pub fn file_beside(game_data: &Path) -> PathBuf {
    let folder = game_data.parent().unwrap_or(Path::new(""));
    folder.join("vendor/book-text/texts.db")
}

/// What is looked for. With an id, the name is only for when there is no entry with it any more.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    /// Complex forms are of one kind in SR4 and of another in SR5.
    pub kinds: Vec<String>,
    pub id: String,
    pub name: String,
    /// Two books can have one of the same name. Empty: any.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Text {
    /// As it is printed.
    pub heading: String,
    /// The heading is its name, not that of a group it belongs to.
    pub exact: bool,
    /// Where the text begins; the entry's page can be that of a table.
    pub page: String,
    pub text: String,
}

/// Why there is only a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    /// No texts were read from any book.
    NoFile,
    NoPdf,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Described {
    pub kind: String,
    pub name: String,
    pub source: String,
    /// The title of the book, in English. Its code if the game data doesn't know it.
    pub book: String,
    pub page: String,
    pub text: Option<Text>,
    pub missing: Option<Missing>,
}

struct Entry {
    kind: String,
    id: String,
    name: String,
    source: String,
    page: String,
}

async fn entries(game: &SqlitePool, edition: Edition, asked: &Asked) -> DataResult<Vec<Entry>> {
    let mut by_name = vec![];
    for kind in &asked.kinds {
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT id, name, source, page FROM catalog \
             WHERE edition = ? AND kind = ? AND (id = ? OR name = ?) ORDER BY rowid",
        )
        .bind(edition.to_string())
        .bind(kind)
        .bind(&asked.id)
        .bind(&asked.name)
        .fetch_all(game)
        .await?;
        for (id, name, source, page) in rows {
            let entry = Entry {
                kind: kind.clone(),
                id,
                name,
                source,
                page,
            };
            if !asked.id.is_empty() && entry.id == asked.id {
                return Ok(vec![entry]);
            }
            by_name.push(entry);
        }
    }
    if by_name.iter().any(|e| e.source == asked.source) {
        by_name.retain(|e| e.source == asked.source);
    }
    Ok(by_name)
}

async fn title(game: &SqlitePool, edition: Edition, code: &str) -> DataResult<String> {
    let found: Option<(String,)> = sqlx::query_as(
        "SELECT name FROM catalog WHERE edition = ? AND kind = 'books/books' \
         AND json_extract(data_json, '$.code') = ?",
    )
    .bind(edition.to_string())
    .bind(code)
    .fetch_optional(game)
    .await?;
    Ok(found.map_or_else(|| code.to_string(), |(name,)| name))
}

async fn text_of(
    texts: &mut SqliteConnection,
    edition: Edition,
    entry: &Entry,
) -> DataResult<Result<Text, Missing>> {
    // An entry that the user's own data puts in place of the book's can be from elsewhere.
    let found: Option<(String, bool, String, String)> = sqlx::query_as(
        "SELECT heading, exact, page, text FROM texts \
         WHERE edition = ? AND kind = ? AND id = ? AND source = ?",
    )
    .bind(edition.to_string())
    .bind(&entry.kind)
    .bind(&entry.id)
    .bind(&entry.source)
    .fetch_optional(&mut *texts)
    .await?;
    if let Some((heading, exact, page, text)) = found {
        return Ok(Ok(Text {
            heading,
            exact,
            page,
            text,
        }));
    }
    let no_pdf: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM no_pdf WHERE edition = ? AND source = ?")
            .bind(edition.to_string())
            .bind(&entry.source)
            .fetch_optional(texts)
            .await?;
    Ok(Err(match no_pdf {
        Some(_) => Missing::NoPdf,
        None => Missing::NotFound,
    }))
}

/// Book, page and text of an entry; several if only a name is known that more than one has. Empty:
/// the game data has none. `file` needn't exist, but one that can't be read is an error.
pub async fn describe(
    game: &SqlitePool,
    file: &Path,
    edition: Edition,
    asked: &Asked,
) -> DataResult<Vec<Described>> {
    let mut texts = match file.try_exists()? {
        true => {
            let options = SqliteConnectOptions::new().filename(file).read_only(true);
            Some(options.connect().await?)
        }
        false => None,
    };
    let mut all: Vec<Described> = vec![];
    for entry in entries(game, edition, asked).await? {
        let found = match &mut texts {
            Some(texts) => text_of(texts, edition, &entry).await?,
            None => Err(Missing::NoFile),
        };
        let described = Described {
            missing: found.as_ref().err().copied(),
            text: found.ok(),
            book: title(game, edition, &entry.source).await?,
            kind: entry.kind,
            name: entry.name,
            source: entry.source,
            page: entry.page,
        };
        if !all.contains(&described) {
            all.push(described);
        }
    }
    Ok(all)
}
