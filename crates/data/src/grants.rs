//! Qualities that come with a metatype, an implant or another quality. They are worked out again
//! from what the character has each time, so nothing is left behind when that changes.

use personafix_core::engine::{
    magic::SPIRIT,
    requirements::{Facts, check},
};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::OwnedItem,
    qualities::{GRANTED, Quality, QualityType},
};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, magic, metatypes, shop};

/// One quality that something brings.
struct Grant {
    from: String,
    /// Id of what brings it.
    source: String,
    quality: String,
    choice: String,
    /// Comes even if the character couldn't take it.
    forced: bool,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// What a `<bonus>` brings.
fn from_bonus(from: &str, source: &str, data: &Value, out: &mut Vec<Grant>) {
    let list = match data.pointer("/bonus/addqualities/addquality") {
        None => return,
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    };
    for node in list {
        let name = node.as_str().unwrap_or_else(|| text(node, "$text"));
        let copies = text(node, "@rating").parse().unwrap_or(1);
        for _ in 0..copies {
            out.push(Grant {
                from: from.to_string(),
                source: source.to_string(),
                quality: name.to_string(),
                choice: text(node, "@select").to_string(),
                forced: text(node, "@forced") == "True",
            });
        }
    }
}

fn from_items(items: &[OwnedItem], out: &mut Vec<Grant>) {
    let worn = items.iter().filter(|i| i.equipped);
    let worn = worn.filter(|i| !matches!(i.file(), "weapons" | "vehicles" | "drugs"));
    // What a spirit has is its own.
    for item in worn.filter(|i| i.kind != SPIRIT) {
        from_bonus(&item.name, &item.id, &item.data, out);
        from_items(&item.children, out);
    }
}

/// How many times a quality can be taken. None: any number.
pub fn most(data: &Value) -> Option<u32> {
    match text(data, "limit") {
        "False" | "no" => None,
        // One is `{arm} - 1`, which is 1 with the usual number of arms.
        limit => Some(limit.parse().unwrap_or(1)),
    }
}

/// A free quality made from its catalogue entry.
pub(crate) fn quality(edition: Edition, data: Value, choice: String) -> DataResult<Quality> {
    let name = text(&data, "name").to_string();
    let cost = text(
        &data,
        if edition == Edition::SR4 {
            "bp"
        } else {
            "karma"
        },
    );
    Ok(Quality {
        cost: cost
            .parse()
            .map_err(|_| DataError::Invalid(format!("{name}: it costs '{cost}'")))?,
        quality_type: match text(&data, "category").contains("Negative") {
            true => QualityType::Negative,
            false => QualityType::Positive,
        },
        source: text(&data, "source").to_string(),
        page: text(&data, "page").to_string(),
        free: true,
        choice,
        name,
        data: Some(data),
        ..Default::default()
    })
}

/// Gives the draft the qualities, powers, spells and metamagics that come with what it has, and
/// takes back those that no longer do. Says which couldn't be given.
pub async fn settle(
    pool: &SqlitePool,
    draft: &mut CharacterDraft,
    essence: f64,
) -> DataResult<Vec<String>> {
    draft.qualities.retain(|q| !q.id.starts_with(GRANTED));
    let edition = draft.edition;
    let mut waiting = vec![];
    if let Some(limits) = &draft.racial_limits {
        let race = limits.metatype.to_string();
        let kin = limits.metavariant.as_deref();
        for (quality, choice) in metatypes::qualities(pool, edition, &race, kin).await? {
            waiting.push(Grant {
                from: race.clone(),
                source: "metatype".to_string(),
                quality,
                choice,
                forced: true,
            });
        }
    }
    for q in &draft.qualities {
        if let Some(data) = &q.data {
            from_bonus(&q.name, &q.id, data, &mut waiting);
        }
    }
    from_items(&draft.items, &mut waiting);

    let (given, mut notes) = give(pool, draft, waiting, essence, false).await?;
    // Whoever paid for one that can be had only once gets that back.
    draft.qualities.retain(|q| {
        let once = q.data.as_ref().map_or(1, |d| most(d).unwrap_or(0)) == 1;
        !(once && given.iter().any(|g| same(g, q)))
    });
    draft.qualities.extend(given);
    notes.extend(magic::settle(pool, draft).await?);
    Ok(notes)
}

fn same(a: &Quality, b: &Quality) -> bool {
    a.name == b.name && a.choice == b.choice
}

/// What something new brings to a character in play, who keeps what they have. `character` has it
/// already.
pub async fn brought_by(
    pool: &SqlitePool,
    character: &CharacterDraft,
    new: New<'_>,
    essence: f64,
) -> DataResult<(Vec<Quality>, Vec<String>)> {
    let mut waiting = vec![];
    match new {
        New::Item(item) => from_items(std::slice::from_ref(item), &mut waiting),
        New::Quality(Quality {
            id,
            name,
            data: Some(data),
            ..
        }) => from_bonus(name, id, data, &mut waiting),
        New::Quality(_) => {}
    }
    let (mut given, notes) = give(pool, character, waiting, essence, true).await?;
    given.retain(|g| {
        let once = g.data.as_ref().is_some_and(|d| most(d) == Some(1));
        !(once && character.qualities.iter().any(|q| same(g, q)))
    });
    Ok((given, notes))
}

pub enum New<'a> {
    Item(&'a OwnedItem),
    Quality(&'a Quality),
}

/// The qualities these grants come to, with what those bring in turn.
async fn give(
    pool: &SqlitePool,
    character: &CharacterDraft,
    mut waiting: Vec<Grant>,
    essence: f64,
    career: bool,
) -> DataResult<(Vec<Quality>, Vec<String>)> {
    let edition = character.edition;
    // With what is given so far, which can rule out what comes next.
    let mut with = character.clone();
    let mut given: Vec<Quality> = vec![];
    let mut notes = vec![];
    while !waiting.is_empty() {
        let grant = waiting.remove(0);
        let Grant {
            from,
            quality: name,
            ..
        } = &grant;
        let found = shop::describe(pool, edition, "qualities/qualities", name).await?;
        if !grant.forced {
            let mut open = found.data.clone();
            // Hidden ones can't be chosen, but do come with things.
            open.as_object_mut().map(|o| o.remove("hide"));
            let mut facts = Facts::from_draft(&with, essence);
            facts.career = career;
            let blocked = check(&open, "quality", &facts).blocked;
            if !blocked.is_empty() {
                notes.push(format!(
                    "{from} doesn't bring {name}: {}",
                    blocked.join("; ")
                ));
                continue;
            }
        }
        let mut quality = quality(edition, found.data, grant.choice.clone())?;
        let once = quality.data.as_ref().is_some_and(|d| most(d) == Some(1));
        if once && given.iter().any(|g| same(g, &quality)) {
            continue;
        }
        // Nothing in the data goes round in circles; this is for data that does.
        if given.len() > 100 {
            return Err(DataError::Invalid(format!(
                "{from} brings qualities without end"
            )));
        }
        quality.id = format!("{GRANTED}{}:{}", grant.source, given.len() + 1);
        if let Some(data) = &quality.data {
            from_bonus(name, &quality.id, data, &mut waiting);
        }
        with.qualities.push(quality.clone());
        given.push(quality);
    }
    Ok((given, notes))
}
