//! The game data as one table uses it: with its custom entries, and without the books it leaves
//! out. The original is never changed; a layer is a copy in a temporary file, which every other
//! function reads as if it were the original. See `docs/parity/custom-data.md`.

use personafix_core::engine::books::OtherBook;
use personafix_core::model::{character::CharacterBase, edition::Edition, house_rules::HouseRules};
use serde::Serialize;
use serde_json::Value;
use sqlx::{Executor, SqliteConnection, SqlitePool};
use tempfile::TempDir;

use crate::{
    DataResult,
    catalog::{CatalogItem, UNSELECTED, everything, listed, read},
    metatypes::{self, Race},
};

/// One difference from the original catalogue.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Adds an entry, or replaces the one with its kind and id where it stands.
    Put(CatalogItem),
    Remove {
        kind: String,
        id: String,
    },
}

/// A copy of the game data with changes. The file goes when this does.
#[derive(Debug)]
pub struct Layer {
    pub pool: SqlitePool,
    _folder: TempDir,
}

/// The book every table uses.
pub fn core_book(edition: Edition) -> String {
    edition.to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Book {
    pub code: String,
    pub name: String,
    /// It can't be left out.
    pub core: bool,
}

/// The books of an edition, by name.
pub async fn books(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<Book>> {
    books_with(pool, edition, &[]).await
}

/// Those there are after changes.
pub async fn books_with(
    pool: &SqlitePool,
    edition: Edition,
    changes: &[Change],
) -> DataResult<Vec<Book>> {
    let kind = "books/books";
    let mut all = listed(pool, edition, kind).await?;
    for change in changes {
        let (of, id) = match change {
            Change::Put(item) => (&item.kind, &item.id),
            Change::Remove { kind, id } => (kind, id),
        };
        if of == kind {
            all.retain(|b| b.id != *id);
        }
        if let Change::Put(item) = change
            && of == kind
        {
            all.push(item.clone());
        }
    }
    let mut books: Vec<Book> = all
        .into_iter()
        .filter(|b| b.data.get("hide").is_none())
        .filter_map(|b| {
            let code = b.data["code"].as_str()?.to_string();
            Some(Book {
                core: code == core_book(edition),
                name: b.name,
                code,
            })
        })
        .collect();
    books.sort_by(|a, b| b.core.cmp(&a.core).then(a.name.cmp(&b.name)));
    Ok(books)
}

impl Layer {
    pub async fn new(
        original: &SqlitePool,
        edition: Edition,
        changes: &[Change],
        house: &HouseRules,
    ) -> DataResult<Layer> {
        let folder = tempfile::Builder::new().prefix("personafix-").tempdir()?;
        let path = folder.path().join("game_data.db");
        // SQLite fills an empty file, but may not make one for a read-only original.
        std::fs::File::create_new(&path)?;
        let file = path.to_string_lossy();
        sqlx::query("VACUUM INTO ?")
            .bind(&*file)
            .execute(original)
            .await?;
        let pool = SqlitePool::connect(&format!("sqlite:{file}?mode=rw")).await?;
        let mut db = pool.begin().await?;
        for change in changes {
            apply(&mut db, edition, change).await?;
        }
        if house.books.is_some() {
            mark(&mut db, edition, house).await?;
        }
        db.commit().await?;
        Ok(Layer {
            pool,
            _folder: folder,
        })
    }

    /// Closes it and only then deletes its file: whoever still reads it can finish that, and
    /// Windows can't delete a file that is open.
    pub fn leave(self) {
        tokio::spawn(async move { self.pool.close().await });
    }
}

pub(crate) async fn apply(
    db: &mut SqliteConnection,
    edition: Edition,
    change: &Change,
) -> DataResult<()> {
    match change {
        // An upsert keeps the row, and with it its place in the list.
        Change::Put(item) => {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (edition, kind, id) DO UPDATE SET \
                 name = excluded.name, category = excluded.category, source = excluded.source, \
                 page = excluded.page, data_json = excluded.data_json",
            )
            .bind(edition.to_string())
            .bind(&item.kind)
            .bind(&item.id)
            .bind(&item.name)
            .bind(&item.category)
            .bind(&item.source)
            .bind(&item.page)
            .bind(item.data.to_string())
            .execute(db)
            .await?
        }
        Change::Remove { kind, id } => {
            sqlx::query("DELETE FROM catalog WHERE edition = ? AND kind = ? AND id = ?")
                .bind(edition.to_string())
                .bind(kind)
                .bind(id)
                .execute(db)
                .await?
        }
    };
    Ok(())
}

/// Entries inside another that have a book of their own.
const NESTED: [(&str, &str); 3] = [
    ("metatypes/metatypes", "/metavariants/metavariant"),
    ("critters/metatypes", "/metavariants/metavariant"),
    ("lifemodules/modules", "/versions/version"),
];

/// The book of tables that name none, by where their rules are.
pub(crate) fn unnamed_book(edition: Edition, kind: &str) -> &'static str {
    let parts = kind.strip_prefix("lifestyles/");
    match (edition, parts) {
        (_, None | Some("lifestyles" | "qualities")) => "",
        // Runner's Companion has the rules for building a lifestyle.
        (Edition::SR4, Some(_)) => "RC",
        _ => "",
    }
}

/// Marks what is in books that aren't in use.
async fn mark(db: &mut SqliteConnection, edition: Edition, house: &HouseRules) -> DataResult<()> {
    let core = core_book(edition);
    let out = |code: &str| code != core && !house.uses_book(code);
    let rows: Vec<(i64, String, String, String, String)> = sqlx::query_as(
        "SELECT rowid, kind, name, source, data_json FROM catalog WHERE edition = ? \
         AND kind <> 'books/books' AND (source <> '' OR kind = 'lifemodules/modules' OR kind LIKE 'lifestyles/%')",
    )
    .bind(edition.to_string())
    .fetch_all(&mut *db)
    .await?;
    for (row, kind, name, mut source, json) in rows {
        if source.is_empty() {
            source = unnamed_book(edition, &kind).to_string();
        }
        let nested = NESTED.iter().find(|(of, _)| *of == kind);
        let unselected = out(&source);
        if !unselected && nested.is_none() {
            continue;
        }
        let mut data = read(&name, &json)?;
        let mut marked = unselected;
        if unselected {
            data[UNSELECTED] = Value::Bool(true);
        }
        let inner = nested.and_then(|(_, path)| data.pointer_mut(path));
        let inner = match inner {
            Some(Value::Array(all)) => all.as_mut_slice(),
            Some(one) => std::slice::from_mut(one),
            None => &mut [],
        };
        for entry in inner {
            if out(entry["source"].as_str().unwrap_or_default()) {
                entry[UNSELECTED] = Value::Bool(true);
                marked = true;
            }
        }
        if marked {
            let query = sqlx::query("UPDATE catalog SET data_json = ? WHERE rowid = ?")
                .bind(data.to_string())
                .bind(row);
            db.execute(query).await?;
        }
    }
    Ok(())
}

/// A metatype and skills from books that aren't in use, for which only the game data knows the book.
pub async fn others(pool: &SqlitePool, base: &CharacterBase) -> DataResult<Vec<OtherBook>> {
    let house = base.build.as_ref().map(|b| &b.house);
    let Some(house) = house.filter(|h| h.books.is_some()) else {
        return Ok(vec![]);
    };
    let edition = base.edition;
    let metatype = base.metatype.name();
    let variant = base.racial_limits.as_ref();
    let variant = variant.and_then(|l| l.metavariant.as_deref());
    let source = metatypes::source(pool, edition, Race::of(base)).await?;
    let mut out = vec![OtherBook {
        name: variant.unwrap_or(metatype).to_string(),
        source: source.unwrap_or_default(),
    }];
    let skills = everything(pool, edition, "skills/skills").await?;
    let has = |name: &str| base.skills.iter().any(|s| s.name == name);
    let skills = skills.into_iter().filter(|s| has(&s.name));
    out.extend(skills.map(|s| OtherBook {
        name: s.name,
        source: s.source,
    }));
    out.retain(|o| o.source != core_book(edition) && !house.uses_book(&o.source));
    Ok(out)
}

#[cfg(test)]
mod tests;
