//! What a character is like beside its numbers, and pictures of it and its contacts.

use std::collections::BTreeMap;

use base64::{Engine, engine::general_purpose::STANDARD};
use personafix_core::model::details::{
    Details, Extras, MOST_BYTES, MOST_PORTRAITS, Portrait, check_picture,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{SqliteConnection, SqlitePool};
use tauri::State;

use super::{character::get_character_db, get_pool};
use crate::{error::AppError, state::AppState};

/// As they are in a JSON backup. Older ones have none.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedExtras {
    details: Details,
    portraits: Vec<SavedPortrait>,
    chummer: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize)]
struct SavedPortrait {
    #[serde(default)]
    contact_id: String,
    data: String,
}

impl From<Extras> for SavedExtras {
    fn from(extras: Extras) -> Self {
        let saved = |p: Portrait| SavedPortrait {
            contact_id: p.contact_id,
            data: STANDARD.encode(p.data),
        };
        SavedExtras {
            details: extras.details,
            portraits: extras.portraits.into_iter().map(saved).collect(),
            chummer: extras.chummer,
        }
    }
}

impl SavedExtras {
    pub fn read(self) -> Result<Extras, AppError> {
        if self.portraits.len() > MOST_PORTRAITS {
            let message = format!("The file has more than {MOST_PORTRAITS} pictures");
            return Err(AppError::validation(message));
        }
        let read = |p: SavedPortrait| {
            let data = STANDARD.decode(p.data);
            let data = data.map_err(|e| AppError::validation(format!("a picture: {e}")))?;
            portrait(p.contact_id, data)
        };
        let portraits = self.portraits.into_iter().map(read);
        Ok(Extras {
            details: self.details,
            portraits: portraits.collect::<Result<_, _>>()?,
            chummer: self.chummer,
        })
    }
}

fn portrait(contact_id: String, data: Vec<u8>) -> Result<Portrait, AppError> {
    Ok(Portrait {
        id: uuid::Uuid::new_v4().to_string(),
        contact_id,
        media: check_picture(&data).map_err(AppError::validation)?,
        data,
    })
}

async fn write_details(
    db: &mut SqliteConnection,
    character_id: &str,
    details: &Details,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO character_details (character_id, details_json) VALUES (?, ?)
         ON CONFLICT (character_id) DO UPDATE SET details_json = excluded.details_json",
    )
    .bind(character_id)
    .bind(serde_json::to_string(details)?)
    .execute(db)
    .await?;
    Ok(())
}

async fn write_portrait(
    db: &mut SqliteConnection,
    character_id: &str,
    portrait: &Portrait,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO portraits (id, character_id, contact_id, position, media_type, data)
         SELECT ?1, ?2, ?3, COALESCE(MAX(position), 0) + 1, ?4, ?5
         FROM portraits WHERE character_id = ?2",
    )
    .bind(&portrait.id)
    .bind(character_id)
    .bind(&portrait.contact_id)
    .bind(portrait.media.name())
    .bind(&portrait.data)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn save_extras(
    db: &mut SqliteConnection,
    character_id: &str,
    extras: &Extras,
) -> Result<(), AppError> {
    write_details(db, character_id, &extras.details).await?;
    if let Some(chummer) = &extras.chummer {
        sqlx::query("UPDATE character_details SET chummer_json = ? WHERE character_id = ?")
            .bind(chummer.to_string())
            .bind(character_id)
            .execute(&mut *db)
            .await?;
    }
    for portrait in &extras.portraits {
        write_portrait(db, character_id, portrait).await?;
    }
    Ok(())
}

pub async fn load_extras_db(pool: &SqlitePool, character_id: &str) -> Result<Extras, AppError> {
    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT details_json, chummer_json FROM character_details WHERE character_id = ?",
    )
    .bind(character_id)
    .fetch_optional(pool)
    .await?;
    let (details, chummer) = match &row {
        None => Default::default(),
        Some((details, chummer)) => (
            serde_json::from_str(details)?,
            chummer.as_deref().map(serde_json::from_str).transpose()?,
        ),
    };
    // One more than there may be, to notice a file that someone made by hand.
    let rows: Vec<(String, String, Vec<u8>)> = sqlx::query_as(
        "SELECT id, contact_id, substr(data, 1, ?) FROM portraits
         WHERE character_id = ? ORDER BY position LIMIT ?",
    )
    .bind(MOST_BYTES as i64 + 1)
    .bind(character_id)
    .bind(MOST_PORTRAITS as i64 + 1)
    .fetch_all(pool)
    .await?;
    if rows.len() > MOST_PORTRAITS {
        let message = format!("The character has more than {MOST_PORTRAITS} pictures");
        return Err(AppError::validation(message));
    }
    let read = |(id, contact_id, data): (String, String, Vec<u8>)| {
        Ok(Portrait {
            id,
            ..portrait(contact_id, data)?
        })
    };
    let portraits = rows.into_iter().map(read);
    Ok(Extras {
        details,
        portraits: portraits.collect::<Result<_, AppError>>()?,
        chummer,
    })
}

#[derive(Debug, Serialize)]
pub struct ShownPortrait {
    id: String,
    contact_id: String,
    /// The picture itself, as a data URL.
    url: String,
}

#[derive(Debug, Serialize)]
pub struct ShownDetails {
    details: Details,
    portraits: Vec<ShownPortrait>,
}

pub async fn get_details_db(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<ShownDetails, AppError> {
    let extras = load_extras_db(pool, character_id).await?;
    let shown = |p: Portrait| ShownPortrait {
        url: format!("data:{};base64,{}", p.media.name(), STANDARD.encode(p.data)),
        id: p.id,
        contact_id: p.contact_id,
    };
    Ok(ShownDetails {
        details: extras.details,
        portraits: extras.portraits.into_iter().map(shown).collect(),
    })
}

/// What the player writes in the form. Notes on things are written one by one.
pub async fn save_details_db(
    pool: &SqlitePool,
    character_id: &str,
    details: Details,
) -> Result<(), AppError> {
    let mut db = pool.begin().await?;
    let thing_notes = read_details(&mut db, character_id).await?.thing_notes;
    let details = Details {
        thing_notes,
        ..details
    };
    write_details(&mut db, character_id, &details).await?;
    db.commit().await?;
    Ok(())
}

async fn read_details(db: &mut SqliteConnection, character_id: &str) -> Result<Details, AppError> {
    let text: Option<String> =
        sqlx::query_scalar("SELECT details_json FROM character_details WHERE character_id = ?")
            .bind(character_id)
            .fetch_optional(db)
            .await?;
    Ok(match text {
        Some(text) => serde_json::from_str(&text)?,
        None => Details::default(),
    })
}

/// The notes on the qualities, spells, powers and complex forms that a character has, by their
/// ids. Those without one aren't in it.
pub async fn thing_notes_db(
    pool: &SqlitePool,
    character_id: &str,
) -> Result<BTreeMap<String, String>, AppError> {
    let base = get_character_db(pool, character_id).await?.base;
    let extras = load_extras_db(pool, character_id).await?;
    let own = |id: &String, note: &str| (id.clone(), note.to_string());
    let qualities = base.qualities.iter();
    let powers = base.adept_powers.iter();
    let spells = base.spells.iter().map(|s| &s.id);
    let plain = spells.chain(base.complex_forms.iter().map(|f| &f.id));
    let all = qualities
        .map(|q| own(&q.id, extras.quality_note(q)))
        .chain(powers.map(|p| own(&p.id, extras.power_note(p))))
        .chain(plain.map(|id| own(id, extras.note(id, id))));
    Ok(all.filter(|(_, note)| !note.is_empty()).collect())
}

/// "" clears it, also one that was imported.
pub async fn save_thing_note_db(
    pool: &SqlitePool,
    character_id: &str,
    id: &str,
    note: &str,
) -> Result<(), AppError> {
    let mut db = pool.begin().await?;
    let mut details = read_details(&mut db, character_id).await?;
    details.thing_notes.insert(id.to_string(), note.to_string());
    write_details(&mut db, character_id, &details).await?;
    db.commit().await?;
    Ok(())
}

/// "": of the character itself.
pub async fn add_portrait_db(
    pool: &SqlitePool,
    character_id: &str,
    contact_id: &str,
    path: &str,
) -> Result<(), AppError> {
    let io = |e: std::io::Error| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    };
    // Looked at first, so that a huge file isn't read.
    if std::fs::metadata(path).map_err(io)?.len() > MOST_BYTES as u64 {
        let most = MOST_BYTES / 1024 / 1024;
        let message = format!("The picture is larger than {most} MB");
        return Err(AppError::validation(message));
    }
    let portrait = portrait(contact_id.to_string(), std::fs::read(path).map_err(io)?)?;
    let mut db = pool.begin().await?;
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM portraits WHERE character_id = ?")
        .bind(character_id)
        .fetch_one(&mut *db)
        .await?;
    if count >= MOST_PORTRAITS as i64 {
        let message = format!("There can be {MOST_PORTRAITS} pictures at most");
        return Err(AppError::validation(message));
    }
    write_portrait(&mut db, character_id, &portrait).await?;
    db.commit().await?;
    Ok(())
}

pub async fn remove_portrait_db(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let done = sqlx::query("DELETE FROM portraits WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    match done.rows_affected() {
        0 => Err(AppError::not_found("picture", id)),
        _ => Ok(()),
    }
}

/// Puts it before the others.
pub async fn make_main_portrait_db(pool: &SqlitePool, id: &str) -> Result<(), AppError> {
    let done = sqlx::query(
        "UPDATE portraits SET position =
         (SELECT MIN(p.position) - 1 FROM portraits p
          WHERE p.character_id = portraits.character_id)
         WHERE id = ?",
    )
    .bind(id)
    .execute(pool)
    .await?;
    match done.rows_affected() {
        0 => Err(AppError::not_found("picture", id)),
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn get_details(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<ShownDetails, AppError> {
    get_details_db(&get_pool(&state).await?, &character_id).await
}

#[tauri::command]
pub async fn save_details(
    character_id: String,
    details: Details,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    save_details_db(&get_pool(&state).await?, &character_id, details).await
}

#[tauri::command]
pub async fn get_thing_notes(
    character_id: String,
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, AppError> {
    thing_notes_db(&get_pool(&state).await?, &character_id).await
}

#[tauri::command]
pub async fn save_thing_note(
    character_id: String,
    id: String,
    note: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    save_thing_note_db(&get_pool(&state).await?, &character_id, &id, &note).await
}

#[tauri::command]
pub async fn add_portrait(
    character_id: String,
    contact_id: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    add_portrait_db(&pool, &character_id, &contact_id, &path).await
}

#[tauri::command]
pub async fn remove_portrait(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    remove_portrait_db(&get_pool(&state).await?, &id).await
}

#[tauri::command]
pub async fn make_main_portrait(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    make_main_portrait_db(&get_pool(&state).await?, &id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::create_character_db;
    use crate::commands::import_export::{export_character_json_db, import_character_json_db};
    use crate::commands::ledger::apply_event_db;
    use crate::commands::test_support::setup_test_db;
    use personafix_core::model::{attributes::Metatype, edition::Edition};
    use serde_json::json;

    fn png(width: u8) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR\0\0\0".to_vec();
        out.extend([width, 0, 0, 0, 1]);
        out
    }

    /// Campaign files come from other people too.
    #[tokio::test]
    async fn pictures_in_a_campaign_file_are_checked() {
        let pool = setup_test_db().await;
        let campaign = create_campaign_db(&pool, "c1", "Campaign", "SR5").await;
        campaign.unwrap();
        let (sr5, human) = (Edition::SR5, Metatype::Human);
        let made = create_character_db(&pool, "a", "c1", &sr5, "A", &human, None).await;
        made.unwrap();
        let mut large = png(1);
        large.resize(MOST_BYTES + 1, 0);
        let mut wide = png(1);
        wide[16..24].fill(0x10);
        for (data, why) in [
            (large, "larger"),
            (wide, "pixels"),
            (b"GIF".to_vec(), "neither"),
        ] {
            sqlx::query("DELETE FROM portraits")
                .execute(&pool)
                .await
                .unwrap();
            put(&pool, 1, &data).await;
            let refused = load_extras_db(&pool, "a").await.unwrap_err();
            assert!(refused.message.contains(why), "{refused}");
        }
        sqlx::query("DELETE FROM portraits")
            .execute(&pool)
            .await
            .unwrap();
        put(&pool, MOST_PORTRAITS + 1, &png(1)).await;
        let refused = load_extras_db(&pool, "a").await.unwrap_err();
        assert!(refused.message.contains("more than"), "{refused}");
    }

    async fn put(pool: &SqlitePool, count: usize, data: &[u8]) {
        for i in 0..count {
            sqlx::query(
                "INSERT INTO portraits (id, character_id, contact_id, media_type, data, position)
                 VALUES (?, 'a', '', 'image/png', ?, ?)",
            )
            .bind(i.to_string())
            .bind(data)
            .bind(i as i64)
            .execute(pool)
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn notes_on_things_stay_when_the_details_are_saved() {
        let pool = setup_test_db().await;
        let campaign = create_campaign_db(&pool, "c1", "Campaign", "SR5").await;
        campaign.unwrap();
        let spell = |id: &str| {
            json!({"id": id, "name": id, "category": "Combat", "spell_type": "Mana",
                "range": "", "damage": "", "duration": "", "drain": "", "source": "", "page": ""})
        };
        let (sr5, human) = (Edition::SR5, Metatype::Human);
        let made = create_character_db(&pool, "a", "c1", &sr5, "A", &human, None).await;
        made.unwrap();
        for id in ["s1", "s2"] {
            let event = json!({"SpellLearned": {"spell": spell(id), "karma_cost": 5}});
            let event = serde_json::from_value(event).unwrap();
            apply_event_db(&pool, "a", &event).await.unwrap();
        }
        sqlx::query("INSERT INTO character_details VALUES ('a', '{}', ?)")
            .bind(r#"{"notes": {"s1": "imported", "other": "of an item"}}"#)
            .execute(&pool)
            .await
            .unwrap();
        let notes = async || {
            let all = thing_notes_db(&pool, "a").await.unwrap();
            all.into_iter()
                .map(|(id, note)| format!("{id} {note}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(notes().await, ["s1 imported"]);
        save_thing_note_db(&pool, "a", "s1", "").await.unwrap();
        save_thing_note_db(&pool, "a", "s2", "mine").await.unwrap();
        // From a form that was opened before.
        let form = Details {
            alias: "Zoë".to_string(),
            ..Default::default()
        };
        save_details_db(&pool, "a", form).await.unwrap();
        assert_eq!(notes().await, ["s2 mine"]);
        let kept = load_extras_db(&pool, "a").await.unwrap();
        assert_eq!(kept.details.alias, "Zoë");
        assert!(kept.chummer.is_some());
    }

    #[tokio::test]
    async fn details_and_pictures_are_kept_and_go_into_a_backup() {
        let pool = setup_test_db().await;
        let campaign = create_campaign_db(&pool, "c1", "Campaign", "SR5").await;
        campaign.unwrap();
        let (sr5, human) = (Edition::SR5, Metatype::Human);
        let made = create_character_db(&pool, "a", "c1", &sr5, "A", &human, None).await;
        made.unwrap();
        // One from before there were details has none.
        assert_eq!(load_extras_db(&pool, "a").await.unwrap(), Extras::default());

        let folder = tempfile::tempdir().unwrap();
        let file = |name: &str, data: &[u8]| {
            let path = folder.path().join(name);
            std::fs::write(&path, data).unwrap();
            path.to_str().unwrap().to_string()
        };
        for (width, contact) in [(1, ""), (2, "bo"), (3, "")] {
            let path = file("picture.png", &png(width));
            add_portrait_db(&pool, "a", contact, &path).await.unwrap();
        }
        let odd = file("odd.png", b"<svg/>");
        let refused = add_portrait_db(&pool, "a", "", &odd).await.unwrap_err();
        assert!(refused.message.contains("PNG"), "{refused}");
        let details = Details {
            alias: "Zoë".to_string(),
            ..Default::default()
        };
        save_details_db(&pool, "a", details.clone()).await.unwrap();

        let order = |extras: &Extras| -> Vec<(u8, String)> {
            let all = extras.portraits.iter();
            all.map(|p| (p.data[19], p.contact_id.clone())).collect()
        };
        let of = |all: [(u8, &str); 3]| all.map(|(n, c)| (n, c.to_string())).to_vec();
        let extras = load_extras_db(&pool, "a").await.unwrap();
        assert_eq!(order(&extras), of([(1, ""), (2, "bo"), (3, "")]));
        let last = &extras.portraits[2].id;
        make_main_portrait_db(&pool, last).await.unwrap();
        let extras = load_extras_db(&pool, "a").await.unwrap();
        assert_eq!(order(&extras), of([(3, ""), (1, ""), (2, "bo")]));

        let path = folder.path().join("a.json");
        let path = path.to_str().unwrap();
        export_character_json_db(&pool, "a", path).await.unwrap();
        let id = import_character_json_db(&pool, "c1", path).await.unwrap();
        let back = load_extras_db(&pool, &id).await.unwrap();
        assert_eq!((order(&back), back.details), (order(&extras), details));

        remove_portrait_db(&pool, last).await.unwrap();
        assert!(remove_portrait_db(&pool, last).await.is_err());
        assert!(make_main_portrait_db(&pool, "none").await.is_err());
        let left = load_extras_db(&pool, "a").await.unwrap().portraits.len();
        assert_eq!(left, 2);
    }
}
