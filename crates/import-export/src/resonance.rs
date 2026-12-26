//! What Chummer files say about technomancers, in both editions.

use personafix_core::engine::resonance::STREAM;
use personafix_core::model::{
    edition::Edition,
    items::OwnedItem,
    magic::{ComplexForm, FormOption},
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::error::{ImportError, ImportResult};
use crate::items::{each, fill_bonus, snapshot, text};
use crate::magic::{catalogue, new_item};

/// The stream. Newer files have it where others have their tradition; older ones only name it, or
/// leave the name out but say what resists fading.
pub(crate) async fn stream(
    root: &Value,
    pool: &SqlitePool,
    edition: Edition,
    notes: &mut Vec<String>,
) -> ImportResult<Option<OwnedItem>> {
    // Older files name a stream for everyone.
    let emerged = ["technomancer", "resenabled"];
    if emerged.iter().all(|flag| text(root, flag) != "True") {
        return Ok(None);
    }
    let node = &root["tradition"];
    let own = text(node, "traditiontype") == "RES";
    let drain = match own {
        true => text(node, "drain"),
        false => text(root, "streamdrain"),
    };
    let name = match (own, text(root, "stream"), drain) {
        (true, ..) if text(node, "name").is_empty() => "Custom",
        (true, ..) => text(node, "name"),
        (false, "", "") => return Ok(None),
        (false, "", _) => "Default",
        (false, name, _) => name,
    };
    let known = catalogue(pool, edition, STREAM, name).await?;
    if known.is_none() && drain.is_empty() {
        notes.push(format!(
            "what resists fading in the stream {name}: not in the game data"
        ));
    }
    let mut data = known.unwrap_or_else(|| json!({ "name": name }));
    if !drain.is_empty() {
        data["drain"] = json!(drain);
    }
    let sprites = each(node, "spirits", "spirit");
    if own && !sprites.is_empty() {
        data["spirits"] = json!({ "spirit": sprites });
    }
    Ok(Some(new_item(STREAM, name, data)))
}

/// The complex forms, which SR4 files call programs.
pub(crate) async fn forms(
    root: &Value,
    pool: &SqlitePool,
    edition: Edition,
) -> ImportResult<Vec<ComplexForm>> {
    let sr4 = edition == Edition::SR4;
    let (list, one, kind) = match sr4 {
        true => ("techprograms", "techprogram", "programs/programs"),
        false => ("complexforms", "complexform", "complexforms/complexforms"),
    };
    let mut out = vec![];
    for node in each(root, list, one) {
        let own = |field: &str| text(node, field).to_string();
        let name = own("name");
        if name.is_empty() {
            continue;
        }
        let level = |node: &Value, field: &str| match text(node, field) {
            "" => Ok(0),
            level => level.parse().map_err(|_| {
                ImportError::Invalid(format!("an option of {name}: its {field} is '{level}'"))
            }),
        };
        let options = each(node, "programoptions", "programoption").into_iter();
        let options = options.map(|o| {
            Ok(FormOption {
                name: text(o, "name").to_string(),
                rating: level(o, "rating")?,
                most: level(o, "maxrating")?,
                source: text(o, "source").to_string(),
                page: text(o, "page").to_string(),
            })
        });
        let options = options.collect::<ImportResult<Vec<_>>>()?;
        let mut data = snapshot(node);
        fill_bonus(&mut data, kind, &name, edition, pool).await?;
        out.push(ComplexForm {
            id: match text(node, "guid") {
                "" => uuid::Uuid::new_v4().to_string(),
                id => id.to_string(),
            },
            target: own("target"),
            duration: own("duration"),
            fading: own("fv"),
            source: own("source"),
            page: own("page"),
            rating: match text(node, "rating") {
                _ if !sr4 => 0,
                rating => rating.parse().map_err(|_| {
                    ImportError::Invalid(format!("{name}: its rating is '{rating}'"))
                })?,
            },
            category: own("category"),
            choice: own("extra"),
            options,
            // Learned at a grade of submersion.
            free: !matches!(text(node, "grade"), "" | "0"),
            data,
            name,
        });
    }
    Ok(out)
}
