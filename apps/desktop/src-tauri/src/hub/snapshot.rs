//! What is sent of a character, and how one from a hub is shown. The hub only looks at its name,
//! edition and format.

use std::collections::HashSet;

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::language::{Language, Names};
use personafix_core::model::details::{Portrait, check_picture};
use personafix_core::model::edition::Edition;
use personafix_core::phrase::Phrase;
use personafix_core::say;
use personafix_core::sheets::{
    Document,
    shared::{self, Share},
};
use personafix_data::names;
use personafix_hub::protocol::{MOST_BYTES, MOST_NAME, Upload, is_name};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use unicode_normalization::char::is_combining_mark;

use super::client::error;
use super::picture::only_the_picture;
use super::viewer::{self, Wanted};
use crate::commands::character::get_character_db;
use crate::commands::sheets::{Data, Preview, load};
use crate::error::AppError;
use crate::lang;
use crate::pages::{Paper, height};
use crate::plugins::odd;

/// Goes up when older apps can't read what is sent any more.
pub const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    format: u32,
    edition: Edition,
    document: Document<Phrase>,
    /// PNG or JPEG, in Base64.
    portrait: Option<String>,
}

pub struct Made {
    pub upload: Upload,
    /// SHA-256 of the content: another one means that the character has changed.
    pub print: String,
}

/// Marks on one letter, such as accents. No language needs more, and laying out many takes long.
const MOST_MARKS: usize = 5;
/// Different letters. Looking for each in all fonts of the computer takes a while.
const MOST_LETTERS: usize = 4_000;
/// Lines, about 60 to a page.
const HIGHEST: usize = 15_000;

/// Without what hides or turns around other text, and without towers of marks.
fn without_odd(text: &str) -> String {
    let mut marks = 0;
    let fine = text.chars().filter(|c| {
        marks = if is_combining_mark(*c) { marks + 1 } else { 0 };
        marks <= MOST_MARKS && !odd(&c.to_string())
    });
    fine.collect()
}

/// Whether laying it out doesn't take forever. The paper makes little difference.
fn can_be_drawn(document: &Document) -> bool {
    let mut letters = HashSet::new();
    document.map(&mut |text: &String| letters.extend(text.chars()));
    letters.len() <= MOST_LETTERS && height(document, Paper::A4) <= HIGHEST
}

/// One plain line, as it can come from anybody.
pub fn tidy_name(name: &str) -> String {
    let line = without_odd(&name.replace(['\n', '\t'], " "));
    let fine = line.chars().filter(|c| is_name(&format!("a{c}")));
    let name: String = fine.collect();
    let name: String = name.trim().chars().take(MOST_NAME).collect();
    match name.trim() {
        "" => "?".to_string(),
        name => name.to_string(),
    }
}

/// The very text that an upload has. Nothing is sent here.
pub async fn make(
    pool: &SqlitePool,
    game: Data<'_>,
    id: &str,
    share: Share,
) -> Result<Made, AppError> {
    let character = get_character_db(pool, id).await?;
    let game = game.of(&character.base).await?;
    let loaded = load(pool, game.as_ref(), id, character).await?;
    let base = &loaded.character.base;
    let mut portraits = loaded.extras.portraits.iter();
    let main = portraits.find(|p| p.contact_id.is_empty() && share.portrait);
    let portrait = main.map(|p| {
        let damaged = || AppError::validation(say!("The portrait is damaged. Leave it out"));
        let data = only_the_picture(&p.data).ok_or_else(damaged)?;
        Ok::<_, AppError>(STANDARD.encode(data))
    });
    let document = shared::document(&loaded.subject(), share, lang::known()?);
    let read = shared::read(&document, &Language::default());
    if !shared::is_fine(&document) || !read.is_some_and(|d| can_be_drawn(&d)) {
        return Err(AppError::validation(say!(
            "The sheet is longer than the app of others shows. Leave out the notes or the \
             background, or shorten them"
        )));
    }
    let snapshot = Snapshot {
        format: FORMAT,
        edition: base.edition,
        document,
        portrait: portrait.transpose()?,
    };
    let content = serde_json::to_string(&snapshot)?;
    if content.len() > MOST_BYTES {
        return Err(AppError::validation(say!(
            "The character is too large for the hub. A smaller portrait may help"
        )));
    }
    let print = Sha256::digest(&content);
    Ok(Made {
        print: print.iter().map(|b| format!("{b:02x}")).collect(),
        upload: Upload {
            name: tidy_name(&base.name),
            edition: base.edition.to_string(),
            format: FORMAT,
            content,
        },
    })
}

fn damaged() -> AppError {
    let said = say!("This character is damaged, or not from this app. It can't be shown");
    error("hub_odd", said)
}

/// Of a snapshot that this app may be able to read.
fn edition(content: &str) -> Result<Edition, AppError> {
    #[derive(Deserialize)]
    struct Format {
        format: u32,
    }
    #[derive(Deserialize)]
    struct Head {
        edition: Edition,
    }
    let head: Format = serde_json::from_str(content).map_err(|_| damaged())?;
    if head.format > FORMAT {
        let said = say!("This character was sent by a newer version of the app. Update yours");
        return Err(error("hub_newer", said));
    }
    let head: Head = serde_json::from_str(content).map_err(|_| damaged())?;
    Ok(head.edition)
}

fn read(content: &str) -> Result<Snapshot, AppError> {
    edition(content)?;
    let snapshot: Snapshot = serde_json::from_str(content).map_err(|_| damaged())?;
    match shared::is_fine(&snapshot.document) {
        true => Ok(snapshot),
        false => Err(damaged()),
    }
}

/// As pages, in the language of the one who looks. `game`: only for the names of things in it.
pub async fn show(
    content: String,
    game: Option<&SqlitePool>,
    language: &str,
    paper: Paper,
) -> Result<Preview, AppError> {
    // The rest is only read where it can do no harm.
    let names = match game {
        Some(game) => names::load(game, edition(&content)?, language).await?,
        None => Names::new(),
    };
    let wanted = Wanted {
        content,
        language: language.to_string(),
        names,
        paper,
    };
    viewer::pages(&wanted).await
}

/// In the process that is only there for this.
pub fn pages(wanted: Wanted) -> Result<Preview, AppError> {
    let snapshot = read(&wanted.content)?;
    let language = lang::language(&wanted.language, wanted.names)?;
    let document = shared::read(&snapshot.document, &language).ok_or_else(damaged)?;
    let document = document.map(&mut |text: &String| without_odd(text));
    if !can_be_drawn(&document) {
        return Err(damaged());
    }
    let mut portraits = vec![];
    if let Some(portrait) = &snapshot.portrait {
        let data = STANDARD.decode(portrait).map_err(|_| damaged())?;
        portraits.push(Portrait {
            id: String::new(),
            contact_id: String::new(),
            media: check_picture(&data).map_err(|_| damaged())?,
            data,
        });
    }
    Preview::of(
        &[(document, portraits.as_slice())],
        wanted.paper,
        language.code(),
    )
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
