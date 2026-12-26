//! Looking through the whole catalogue: what the game data has, and what the player's folders of
//! custom data add to it and change in it. Nothing here writes; [`crate::custom::Own`] does.

use std::collections::{BTreeMap, HashMap};

use personafix_core::engine::bonus_guide::{self, Meaning, details, needs, sr6};
use personafix_core::model::{
    edition::Edition,
    said::{Said, k, word},
};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{CatalogItem, read, text},
    layer::{self, Change},
};

pub mod edit;
pub mod trial;
pub mod words;

/// What one folder of custom data changes.
#[derive(Debug, Clone, Default)]
pub struct Brought {
    pub id: String,
    pub name: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    /// Words that the name has to have.
    pub text: String,
    /// "": all.
    pub kind: String,
    /// The code of a book. "": all.
    pub book: String,
    /// The id of a folder. "": all.
    pub folder: String,
}

/// An entry as a list shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listed {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub page: String,
    /// Id and name of the folder that it is from. "": it is of the game data.
    pub folder: String,
    pub from: String,
    /// The folder changes one of the game data.
    pub changed: bool,
    /// The folder takes it out of the game.
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KindCount {
    pub kind: String,
    pub label: Said,
    pub count: usize,
    /// Players take things from it; the others are lists for the app.
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    /// How many there are, though not all are listed.
    pub total: usize,
    pub entries: Vec<Listed>,
    /// Every kind with what else was asked for, whatever kind was asked for.
    pub kinds: Vec<KindCount>,
}

const MOST_LISTED: usize = 200;

fn listed(item: &CatalogItem) -> Listed {
    Listed {
        kind: item.kind.clone(),
        id: item.id.clone(),
        name: item.name.clone(),
        category: item.category.clone(),
        source: item.source.clone(),
        page: item.page.clone(),
        folder: String::new(),
        from: String::new(),
        changed: false,
        removed: false,
    }
}

async fn originals(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Listed>> {
    let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT kind, id, name, category, source, page FROM catalog WHERE edition = ? \
         ORDER BY rowid",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let all = rows
        .into_iter()
        .map(|(kind, id, name, category, source, page)| Listed {
            kind,
            id,
            name,
            category,
            source,
            page,
            folder: String::new(),
            from: String::new(),
            changed: false,
            removed: false,
        });
    Ok(all.collect())
}

/// The entries of the game data, and those of each folder.
async fn all(pool: &SqlitePool, edition: Edition, folders: &[Brought]) -> DataResult<Vec<Listed>> {
    let mut all = originals(pool, edition).await?;
    let places = all.iter().enumerate();
    let places: HashMap<(String, String), usize> = places
        .map(|(i, e)| ((e.kind.clone(), e.id.clone()), i))
        .collect();
    for folder in folders {
        for change in &folder.changes {
            let (kind, id) = match change {
                Change::Put(item) => (&item.kind, &item.id),
                Change::Remove { kind, id } => (kind, id),
            };
            let old = places.get(&(kind.clone(), id.clone())).copied();
            let mut entry = match (change, old) {
                (Change::Put(item), _) => listed(item),
                (Change::Remove { .. }, Some(old)) => all[old].clone(),
                (Change::Remove { .. }, None) => continue,
            };
            entry.changed = old.is_some();
            entry.removed = matches!(change, Change::Remove { .. });
            entry.folder = folder.id.clone();
            entry.from = folder.name.clone();
            all.push(entry);
        }
    }
    Ok(all)
}

/// Finds entries. Those whose names start with the words come first.
pub async fn search(
    pool: &SqlitePool,
    edition: Edition,
    query: &Query,
    folders: &[Brought],
) -> DataResult<Found> {
    let wanted = query.text.trim().to_lowercase();
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let mut found = vec![];
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in all(pool, edition, folders).await? {
        let name = entry.name.to_lowercase();
        let fits = words.iter().all(|w| name.contains(w))
            && (query.book.is_empty() || entry.source == query.book)
            && (query.folder.is_empty() || entry.folder == query.folder);
        if !fits {
            continue;
        }
        *counts.entry(entry.kind.clone()).or_default() += 1;
        if query.kind.is_empty() || entry.kind == query.kind {
            let rank = match (name == wanted, name.starts_with(&wanted)) {
                (true, _) => 0,
                (_, true) => 1,
                _ => 2,
            };
            let main = words::is_main(&entry.kind);
            found.push(((rank, !main, name, entry.kind.clone()), entry));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let total = found.len();
    let entries = found.into_iter().take(MOST_LISTED).map(|(_, e)| e);
    let kinds = counts.into_iter().map(|(kind, count)| KindCount {
        label: words::kind(&kind),
        main: words::is_main(&kind),
        kind,
        count,
    });
    let mut kinds: Vec<KindCount> = kinds.collect();
    kinds.sort_by(|a, b| b.main.cmp(&a.main).then(a.label.cmp(&b.label)));
    Ok(Found {
        total,
        entries: entries.collect(),
        kinds,
    })
}

/// The names of everything of a kind, each once.
pub async fn names(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    folders: &[Brought],
) -> DataResult<Vec<String>> {
    let all = all(pool, edition, folders).await?.into_iter();
    let all = all.filter(|e| e.kind == kind && !e.removed);
    let mut names: Vec<String> = all.map(|e| e.name).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// One field of an entry.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fact {
    pub label: Said,
    pub value: Said,
    /// What the game data says, where a folder changes it.
    pub was: Option<Said>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Explained {
    pub entry: Listed,
    pub kind: Said,
    /// The book it is in, by name. "": none is given.
    pub book: String,
    pub facts: Vec<Fact>,
    pub needs: Vec<Said>,
    pub meaning: Meaning,
    pub data: Value,
}

/// Blocks with bonuses.
pub(crate) const BLOCKS: [&str; 5] = [
    "bonus",
    "wirelessbonus",
    "pairbonus",
    "wirelesspairbonus",
    "firstlevelbonus",
];

/// An effect of a block, with when it counts.
fn when(block: &str, effect: Said) -> Said {
    match block {
        "wirelessbonus" => say!("With wireless on: {effect}", effect),
        "pairbonus" => say!("With one on each side: {effect}", effect),
        "wirelesspairbonus" => {
            say!("With one on each side and wireless on: {effect}", effect)
        }
        "firstlevelbonus" => say!("The first level: {effect}", effect),
        _ => effect,
    }
}

/// Told apart from the plain fields.
const TOLD: [&str; 11] = [
    "id",
    "name",
    "source",
    "page",
    "category",
    "required",
    "forbidden",
    "effects",
    "bonuses",
    "play",
    "weaponbonus",
];

/// The highest rating, if it can have one.
fn highest(data: &Value) -> i32 {
    let fields = ["rating", "maxrating", "maxlevels", "maxLevel"].iter();
    let number = |v: &Value| match v {
        Value::String(text) => text.parse().ok(),
        other => other.as_i64(),
    };
    let found = fields.filter_map(|f| number(data.get(f)?)).max();
    // More than any book has; the texts are the same from here on.
    found.unwrap_or(1).clamp(1, 100) as i32
}

/// What the app makes of an entry.
pub fn meaning(kind: &str, edition: Edition, data: &Value) -> Meaning {
    let at = |rating: i32| {
        if edition == Edition::SR6 {
            return sr6::meaning(data, kind, rating);
        }
        let mut out = Meaning::default();
        let on = bonus_guide::place(kind, &text(data, "category"));
        for block in BLOCKS {
            let Some(bonus) = data.get(block) else {
                continue;
            };
            let one = bonus_guide::meaning(bonus, edition, rating, on);
            let named = |all: Vec<Said>| all.into_iter().map(move |t| when(block, t));
            out.does.extend(named(one.does));
            out.not.extend(named(one.not));
        }
        out
    };
    let mut first = at(1);
    let most = highest(data);
    if most > 1 {
        let last = at(most).does;
        if last != first.does && last.len() == first.does.len() {
            for (one, other) in first.does.iter_mut().zip(last) {
                if *one != other {
                    let effect = std::mem::take(one);
                    *one = say!("{effect} (at {most}: {other})", effect, most, other);
                }
            }
        }
    }
    let (_, unknown) = needs::told(data, kind, edition);
    first.not.extend(unknown);
    first
}

/// Puts names where the data has ids of other entries.
async fn named(pool: &SqlitePool, edition: Edition, data: &mut Value) -> DataResult<()> {
    let mut open = vec![data];
    while let Some(value) = open.pop() {
        match value {
            Value::String(text) => name_in(pool, edition, text).await?,
            Value::Array(all) => open.extend(all),
            Value::Object(all) => open.extend(all.values_mut()),
            _ => {}
        }
    }
    Ok(())
}

async fn name_in(pool: &SqlitePool, edition: Edition, text: &mut String) -> DataResult<()> {
    let is_id = |w: &&str| w.len() == 36 && w.bytes().filter(|b| *b == b'-').count() == 4;
    let ids: Vec<String> = (text.split([' ', ',', '(', ')']))
        .filter(is_id)
        .map(str::to_string)
        .collect();
    for id in ids {
        let found: Option<(String,)> =
            sqlx::query_as("SELECT name FROM catalog WHERE edition = ? AND id = ?")
                .bind(edition.to_string())
                .bind(id.to_lowercase())
                .fetch_optional(pool)
                .await?;
        if let Some((name,)) = found {
            *text = text.replace(&id, &name);
        }
    }
    Ok(())
}

fn facts(data: &Value, old: Option<&Value>) -> Vec<Fact> {
    let plain = |f: &&String| {
        !f.starts_with(['@', '$']) && !TOLD.contains(&f.as_str()) && !BLOCKS.contains(&f.as_str())
    };
    let shown = |data: &Value, field: &str| match data.get(field) {
        None => Said::default(),
        Some(Value::Bool(yes)) => Said::of(word(if *yes { k("yes") } else { k("no") })),
        Some(Value::String(text)) if text.is_empty() => Said::of(word(k("yes"))),
        Some(Value::String(text)) if text.starts_with("FixedValues(") => {
            let all = text
                .trim_start_matches("FixedValues(")
                .trim_end_matches(')');
            say!("{values}, by rating", values = all.replace(',', ", "))
        }
        Some(value) => Said::of(details(value)),
    };
    let fields = data.as_object().into_iter().flatten().map(|(f, _)| f);
    let gone = old.and_then(Value::as_object).into_iter().flatten();
    let gone = gone.map(|(f, _)| f).filter(|f| data.get(f).is_none());
    let mut out: Vec<Fact> = (fields.chain(gone).filter(plain))
        .map(|field| {
            let value = shown(data, field);
            let was = old.map(|o| shown(o, field)).filter(|w| *w != value);
            Fact {
                label: words::field(field),
                value,
                was,
            }
        })
        .collect();
    out.sort_by(|a, b| a.label.cmp(&b.label));
    out
}

/// One entry, as its folder has it or as the game data does.
pub async fn one(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    id: &str,
) -> DataResult<Option<CatalogItem>> {
    let row: Option<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT name, category, source, page, data_json FROM catalog \
         WHERE edition = ? AND kind = ? AND id = ?",
    )
    .bind(edition.to_string())
    .bind(kind)
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.map(|(name, category, source, page, json)| {
        Ok(CatalogItem {
            kind: kind.to_string(),
            id: id.to_string(),
            data: read(&name, &json)?,
            name,
            category,
            source,
            page,
        })
    })
    .transpose()
}

pub async fn explain(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    id: &str,
    folder: Option<&Brought>,
) -> DataResult<Explained> {
    let gone = || DataError::from(say!("This entry isn't there anymore"));
    let original = one(pool, edition, kind, id).await?;
    let own = folder.and_then(|f| {
        f.changes.iter().find(|c| match c {
            Change::Put(item) => item.kind == kind && item.id == id,
            Change::Remove { kind: k, id: i } => k == kind && i == id,
        })
    });
    if folder.is_some() && own.is_none() {
        return Err(gone());
    }
    let (item, old, removed) = match own {
        None => (original.ok_or_else(gone)?, None, false),
        Some(Change::Put(item)) => (item.clone(), original, false),
        Some(Change::Remove { .. }) => (original.ok_or_else(gone)?, None, true),
    };
    let mut entry = listed(&item);
    entry.changed = old.is_some();
    entry.removed = removed;
    if let Some(folder) = folder {
        entry.folder = folder.id.clone();
        entry.from = folder.name.clone();
    }
    let changes = folder.map_or(&[][..], |f| &f.changes);
    let books = layer::books_with(pool, edition, changes).await?;
    let book = books.into_iter().find(|b| b.code == item.source);
    let (needs, _) = needs::told(&item.data, kind, edition);
    let mut with_names = item.data.clone();
    named(pool, edition, &mut with_names).await?;
    let meaning = meaning(kind, edition, &with_names);
    Ok(Explained {
        kind: words::kind(kind),
        book: book.map(|b| b.name).unwrap_or_default(),
        facts: facts(&item.data, old.as_ref().map(|o| &o.data)),
        needs,
        meaning,
        data: item.data,
        entry,
    })
}

#[cfg(test)]
pub(crate) mod tests;
