//! A table's own data: folders with files in the formats of both Chummers, and entries as JSON.
//! They become [`Change`]s for a [`crate::layer::Layer`]. See `docs/parity/custom-data.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use personafix_core::engine::requirements::Facts;
use personafix_core::model::{edition::Edition, house_rules::HouseRules, said::Said};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

mod amend;
pub(crate) mod folder;
mod own;
mod path;

pub use folder::{Folder, find, read};
pub use own::{About, Bundle, Draft, Entry, Own};

use crate::{
    DataError, DataResult, actions, build,
    catalog::{CatalogItem, entry, everything, identify, read as read_json, text},
    drugs,
    layer::{self, Change, Layer},
    life_modules, martial_arts, matrix, metatypes, people, shop, skills, sr6, sr6_arts, sr6_edge,
    sr6_life, sr6_matrix, sr6_objects,
    xml::Node,
};
pub(crate) use amend::IS_ID;
use amend::{Amending, is_true, stripped};
use folder::{Content, Does, File};
use path::{Work, short};

/// Steps and bytes that the files of one folder may cost.
const WORK: usize = 400_000_000;
const ROOM: usize = 100_000_000;
/// Folders that are added together may cost this many times as much as one.
const TOGETHER: usize = 3;
/// Steps that reading a value from the game data for a file, and writing it back, count for.
const REBUILD: usize = 60;
/// The same for comparing an entry with another.
const COMPARE: usize = 5;
/// Bytes in the name of a group of entries, which each of them has.
const LONGEST_NAME: usize = 100;
/// More are only counted.
const MOST_TOLD: usize = 100;

/// How the files of one folder went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Kept")]
pub struct Report {
    /// Entries added and replaced, and changes made to entries.
    pub applied: usize,
    /// What couldn't be used, in words.
    pub problems: Vec<Said>,
    /// What found nothing to do, such as a change to an entry that isn't there.
    pub idle: Vec<Said>,
    /// Why the folder can't be used at all.
    pub refused: Option<Said>,
}

/// A report in the file of the player's folders, where older versions had plain texts.
#[derive(Deserialize)]
struct Kept {
    applied: usize,
    problems: Vec<KeptText>,
    idle: Vec<KeptText>,
    refused: Option<KeptText>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum KeptText {
    Said(Said),
    Plain(String),
}

impl From<KeptText> for Said {
    fn from(kept: KeptText) -> Said {
        match kept {
            KeptText::Said(said) => said,
            KeptText::Plain(text) => Said::untranslated(text),
        }
    }
}

impl From<Kept> for Report {
    fn from(kept: Kept) -> Report {
        let all = |texts: Vec<KeptText>| texts.into_iter().map(Said::from).collect();
        Report {
            applied: kept.applied,
            problems: all(kept.problems),
            idle: all(kept.idle),
            refused: kept.refused.map(Said::from),
        }
    }
}

/// An entry of the catalogue, or a new one.
struct Row {
    kind: String,
    /// Which it is of those that were there.
    old: Option<usize>,
    data: Value,
}

/// One data file while folders change it.
struct Table {
    before: Vec<CatalogItem>,
    rows: Vec<Row>,
}

impl Table {
    async fn load(pool: &SqlitePool, edition: Edition, about: &str) -> DataResult<Table> {
        let found: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT kind, id, name, data_json FROM catalog \
             WHERE edition = ? AND substr(kind, 1, length(?2)) = ?2 ORDER BY rowid",
        )
        .bind(edition.to_string())
        .bind(format!("{about}/"))
        .fetch_all(pool)
        .await?;
        let mut before = vec![];
        for (kind, id, name, json) in found {
            let data = read_json(&name, &json)?;
            before.push(entry(&kind, id, name, data));
        }
        let rows = before.iter().enumerate().map(|(i, item)| Row {
            kind: item.kind.clone(),
            old: Some(i),
            data: item.data.clone(),
        });
        Ok(Table {
            rows: rows.collect(),
            before,
        })
    }

    /// The one of this kind that an entry of a file is about.
    fn find(&self, kind: &str, data: &Value, work: &mut Work) -> Result<Option<usize>, String> {
        let mut rows = self.rows.iter().enumerate().filter(|(_, r)| r.kind == kind);
        let same = |field: &str, wanted: &str, other: &Value| {
            said(other, field).eq_ignore_ascii_case(wanted)
        };
        let id = text(data, "id");
        let marked: Vec<(&str, String)> = data
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| {
                let mark = v.get(format!("@{}", amend::IS_ID));
                mark.and_then(Value::as_str).is_some_and(is_true)
            })
            .map(|(field, _)| (field.as_str(), text(data, field)))
            .collect();
        let each = COMPARE * (1 + marked.len());
        work.spend(self.rows.len().saturating_mul(each))?;
        let found = if data.is_string() {
            rows.find(|(_, r)| r.data == *data)
        } else if !id.is_empty() {
            rows.find(|(_, r)| same("id", &id, &r.data))
        } else {
            let name = text(data, "name");
            if name.is_empty() && marked.is_empty() {
                return Ok(None);
            }
            rows.find(|(_, r)| {
                (name.is_empty() || said(&r.data, "name") == name)
                    && marked.iter().all(|(f, v)| said(&r.data, f) == v)
            })
        };
        Ok(found.map(|(i, _)| i))
    }

    /// An entry of a file that adds or replaces.
    fn take(
        &mut self,
        does: Does,
        container: &str,
        about: &str,
        mut data: Value,
        work: &mut Work,
        report: &mut Report,
    ) -> Result<(), String> {
        let kind = format!("{about}/{container}");
        let Some((name, _)) = identify(&kind, &data) else {
            report.problem(say!("{list}: an entry has no name", list = container));
            return Ok(());
        };
        let name = short(&name);
        let found = self.find(&kind, &data, work)?;
        unmarked(&mut data);
        match (does, found) {
            (Does::Add, Some(_)) => {
                let told = say!("{list}: {name} is there already", list = container, name);
                report.idle.push(told);
            }
            (Does::Add, None) => {
                self.rows.push(Row {
                    kind,
                    old: None,
                    data,
                });
                report.applied += 1;
            }
            (_, Some(i)) => {
                self.rows[i].data = data;
                report.applied += 1;
            }
            (_, None) => {
                let told = say!(
                    "{list}: there is no {name} to replace",
                    list = container,
                    name
                );
                report.idle.push(told);
            }
        }
        Ok(())
    }

    fn amend(
        &mut self,
        about: &str,
        changes: &Node,
        work: &mut Work,
        room: &mut Work,
        report: &mut Report,
    ) -> Result<(), String> {
        let mut containers: Vec<(String, Node)> = vec![];
        let mut places: HashMap<&str, usize> = HashMap::new();
        for (i, row) in self.rows.iter().enumerate() {
            let tag = &row.kind[about.len() + 1..];
            let at = *places.entry(tag).or_insert_with(|| {
                containers.push((tag.to_string(), Node::default()));
                containers.len() - 1
            });
            work.spend(weight(&row.data))?;
            let mut node = Node::from_json(&row.data);
            node.row = Some(i);
            containers[at].1.children.push((String::new(), node));
        }
        let mut root = Node {
            children: containers,
            ..Node::default()
        };
        let mut amending = Amending::new(&mut root, work, room);
        amending.file(changes)?;
        report.applied += amending.applied;
        report.problems.append(&mut amending.problems);
        report.idle.append(&mut amending.idle);
        for (tag, _) in &root.children {
            allowed(tag)?;
        }
        let old = |node: &Node| node.row.and_then(|i| self.rows[i].old);
        self.rows = root
            .children
            .iter()
            .flat_map(|(tag, container)| {
                container.children.iter().map(move |(_, node)| (tag, node))
            })
            .map(|(tag, node)| Row {
                kind: format!("{about}/{tag}"),
                old: old(node),
                data: node.to_json(),
            })
            .collect();
        Ok(())
    }

    fn changes(self, work: &mut Work) -> Result<Vec<Change>, String> {
        let mut out = vec![];
        let mut kept = HashSet::new();
        let ids = self.before.iter().map(|i| (i.kind.clone(), i.id.clone()));
        let mut used: HashSet<(String, String)> = ids.collect();
        // Up to where the numbers after an id are taken.
        let mut numbers: HashMap<(String, String), usize> = HashMap::new();
        for row in self.rows {
            let old = row.old.map(|i| (i, &self.before[i]));
            if let Some((i, old)) = old
                && old.data == row.data
            {
                kept.insert(i);
                continue;
            }
            let Some((name, base)) = identify(&row.kind, &row.data) else {
                continue; // It lost its name, and with it its place.
            };
            // With another id of its own it is another entry.
            let same = old.filter(|(_, old)| text(&old.data, "id") == text(&row.data, "id"));
            let id = match same {
                Some((i, old)) => {
                    kept.insert(i);
                    old.id.clone()
                }
                None => {
                    let mut id = base.clone();
                    let n = numbers.entry((row.kind.clone(), base.clone())).or_insert(1);
                    if *n > 1 {
                        id = format!("{base}~{n}");
                    }
                    work.spend(1 + id.len())?;
                    while !used.insert((row.kind.clone(), id.clone())) {
                        *n += 1;
                        id = format!("{base}~{n}");
                        work.spend(1 + id.len())?;
                    }
                    id
                }
            };
            out.push(Change::Put(entry(&row.kind, id, name, row.data)));
        }
        let gone = self.before.into_iter().enumerate();
        let gone = gone.filter(|(i, _)| !kept.contains(i));
        out.extend(gone.map(|(_, item)| Change::Remove {
            kind: item.kind,
            id: item.id,
        }));
        Ok(out)
    }
}

/// Steps that making an element of it, and this of the element again, count for.
fn weight(data: &Value) -> usize {
    REBUILD
        + match data {
            Value::String(text) => text.len(),
            Value::Array(all) => all.iter().map(weight).sum(),
            Value::Object(all) => all.iter().map(|(k, v)| k.len() + weight(v)).sum(),
            _ => 0,
        }
}

/// The same as [`text`], without a copy.
fn said<'a>(data: &'a Value, field: &str) -> &'a str {
    let value = &data[field];
    let value = if value.is_object() {
        &value["$text"]
    } else {
        value
    };
    value.as_str().unwrap_or_default()
}

fn allowed(container: &str) -> Result<(), String> {
    match container.len() > LONGEST_NAME {
        true => Err(format!("{} is too long for a name", short(container))),
        false => Ok(()),
    }
}

impl Report {
    fn problem(&mut self, text: Said) {
        self.problems.push(text);
    }

    /// Takes over what happened in one of its files.
    fn file(&mut self, name: &str, of_file: Report) {
        self.applied += of_file.applied;
        let named = |all: Vec<Said>| {
            let all = all.into_iter();
            all.map(|what| say!("{file}: {what}", file = name, what))
        };
        self.problems.extend(named(of_file.problems));
        self.idle.extend(named(of_file.idle));
    }

    fn shorten(&mut self) {
        for all in [&mut self.problems, &mut self.idle] {
            let more = all.len().saturating_sub(MOST_TOLD);
            if more > 0 {
                all.truncate(MOST_TOLD);
                all.push(say!("and {n} more", n = more));
            }
        }
    }
}

/// Entries of an XML file without what is only there to find others.
fn plain(node: &Node, does: Does) -> Value {
    match does {
        // Marks say which entry is meant.
        Does::Replace => node.to_json(),
        _ => stripped(node).to_json(),
    }
}

/// Takes the marks off again once the entry is found.
pub(crate) fn unmarked(data: &mut Value) {
    let Value::Object(fields) = data else { return };
    for value in fields.values_mut() {
        let Value::Object(inner) = value else {
            continue;
        };
        if inner.remove(&format!("@{}", amend::IS_ID)).is_some() {
            let only_text = inner.keys().all(|k| k == "$text");
            if only_text {
                *value = inner.remove("$text").unwrap_or_else(|| "".into());
            }
        }
    }
}

/// Entries by their container.
fn entries(file: &File) -> Result<Vec<(String, Value)>, String> {
    let mut out = vec![];
    match &file.content {
        Content::Xml(root) => {
            for (container, node) in &root.children {
                allowed(container)?;
                let all = node.children.iter();
                out.extend(all.map(|(_, n)| (container.clone(), plain(n, file.does))));
            }
        }
        Content::Json(Value::Object(containers)) => {
            for (container, all) in containers {
                allowed(container)?;
                let Value::Array(all) = all else {
                    return Err(format!("{container} has to be a list of entries"));
                };
                out.extend(all.iter().map(|e| (container.clone(), e.clone())));
            }
        }
        Content::Json(_) => {
            return Err("it has to be an object with a list for each group of entries".to_string());
        }
    }
    Ok(out)
}

/// Steps and bytes that may still be spent.
struct Budget {
    work: Work,
    room: Work,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            work: Work(WORK),
            room: Work(ROOM),
        }
    }
}

/// What folders change in an edition's game data, one after the other, and how each of them went.
pub async fn changes(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[Folder],
) -> DataResult<(Vec<Change>, Vec<Report>)> {
    let mut budgets = folders
        .iter()
        .map(|_| Budget::default())
        .collect::<Vec<_>>();
    changes_within(pool, edition, folders, &mut budgets).await
}

/// Each folder has its own budget. Making the changes is part of it when there is only one.
async fn changes_within(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[Folder],
    budgets: &mut [Budget],
) -> DataResult<(Vec<Change>, Vec<Report>)> {
    let known: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT substr(kind, 1, instr(kind, '/') - 1) FROM catalog WHERE edition = ?",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let known: HashSet<String> = known.into_iter().map(|(k,)| k).collect();
    let mut tables: BTreeMap<String, Table> = BTreeMap::new();
    let mut reports = vec![];
    for (folder, budget) in folders.iter().zip(budgets.iter_mut()) {
        let mut report = Report::default();
        let Budget { work, room } = budget;
        for file in &folder.files {
            let mut of_file = Report::default();
            if !known.contains(&file.about) {
                report.problem(say!(
                    "{file}: the game data has no file called {name}",
                    file = &file.name,
                    name = &file.about
                ));
                continue;
            }
            if edition == Edition::SR6 && matches!(file.content, Content::Xml(_)) {
                report.problem(say!("{file}: SR6 only takes JSON files", file = &file.name));
                continue;
            }
            if !tables.contains_key(&file.about) {
                let table = Table::load(pool, edition, &file.about).await?;
                tables.insert(file.about.clone(), table);
            }
            let table = tables.get_mut(&file.about).expect("it was loaded just now");
            let done = match (&file.content, file.does) {
                (Content::Xml(root), Does::Amend) => {
                    table.amend(&file.about, root, work, room, &mut of_file)
                }
                _ => entries(file).and_then(|all| {
                    for (container, data) in all {
                        let to = &mut of_file;
                        table.take(file.does, &container, &file.about, data, work, to)?;
                    }
                    Ok(())
                }),
            };
            if let Err(e) = done {
                of_file.problem(Said::untranslated(e));
            }
            report.file(&file.name, of_file);
        }
        report.shorten();
        reports.push(report);
    }
    let mut out = vec![];
    let mut of_all = Work(WORK);
    let work = match budgets {
        [one] => &mut one.work,
        _ => &mut of_all,
    };
    for table in tables.into_values() {
        out.extend(table.changes(work).map_err(DataError::Invalid)?);
    }
    Ok((out, reports))
}

/// Whether each folder can be used on its own, and how that goes. All of them together may take
/// only a few times as long as one.
pub async fn check_all(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[Folder],
) -> DataResult<Vec<Report>> {
    let mut budget = Budget {
        work: Work(TOGETHER * WORK),
        room: Work(TOGETHER * ROOM),
    };
    check_within(pool, edition, folders, &mut budget).await
}

async fn check_within(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[Folder],
    budget: &mut Budget,
) -> DataResult<Vec<Report>> {
    let mut reports = vec![];
    for folder in folders {
        let (work, room) = (WORK.min(budget.work.0), ROOM.min(budget.room.0));
        let mut own = Budget {
            work: Work(work),
            room: Work(room),
        };
        let report = checked(pool, edition, folder, &mut own).await;
        let less = (work < WORK && own.work.0 == 0) || (room < ROOM && own.room.0 == 0);
        if folders.len() > 1 && less {
            return Err(folder::too_much());
        }
        budget.work.0 -= work - own.work.0;
        budget.room.0 -= room - own.room.0;
        reports.push(match report {
            Ok(report) => report,
            Err(e) => {
                let what = e.problem()?;
                return Err(say!("{file}: {what}", file = &folder.name, what).into());
            }
        });
    }
    Ok(reports)
}

/// Whether a folder can be used on its own, and how that goes. Its entries are read the way the
/// app reads them, so that one that makes no sense isn't found out in the middle of a game.
pub async fn check(pool: &SqlitePool, edition: Edition, folder: &Folder) -> DataResult<Report> {
    checked(pool, edition, folder, &mut Budget::default()).await
}

async fn checked(
    pool: &SqlitePool,
    edition: Edition,
    folder: &Folder,
    budget: &mut Budget,
) -> DataResult<Report> {
    let (report, layer, _) = tried_within(pool, edition, folder, budget).await?;
    layer.pool.close().await;
    Ok(report)
}

/// The same with the game data as the folder makes it, and what it changes.
pub(crate) async fn tried(
    pool: &SqlitePool,
    edition: Edition,
    folder: &Folder,
) -> DataResult<(Report, Layer, Vec<Change>)> {
    tried_within(pool, edition, folder, &mut Budget::default()).await
}

async fn tried_within(
    pool: &SqlitePool,
    edition: Edition,
    folder: &Folder,
    budget: &mut Budget,
) -> DataResult<(Report, Layer, Vec<Change>)> {
    let one = std::slice::from_ref(folder);
    let budgets = std::slice::from_mut(budget);
    let (changes, mut reports) = changes_within(pool, edition, one, budgets).await?;
    let mut report = reports.remove(0);
    report
        .problems
        .splice(0..0, folder.problems.iter().cloned());
    let layer = Layer::new(pool, edition, &changes, &HouseRules::default()).await?;
    let books = everything(&layer.pool, edition, "books/books").await?;
    let books: HashSet<String> = books.iter().map(|b| text(&b.data, "code")).collect();
    let cited = changes.iter().filter_map(|c| match c {
        Change::Put(item) if !item.source.is_empty() => Some(item.source.as_str()),
        _ => None,
    });
    let unknown: BTreeSet<&str> = cited.filter(|c| !books.contains(*c)).collect();
    report
        .problems
        .extend(unknown.iter().take(MOST_TOLD).map(|code| {
            let code = short(code);
            say!(
                "no book is called {code}: when books are chosen, its entries are left out",
                code
            )
        }));
    report.refused = match read_all(&layer.pool, edition).await {
        Ok(()) => None,
        Err(e) => Some(e.problem()?),
    };
    if report.refused.is_none() && edition == Edition::SR5 {
        let left = build::presets(&layer.pool, edition).await?;
        for preset in build::presets(pool, edition).await? {
            let name = &preset.settings.name;
            if !left.iter().any(|p| p.settings.name == *name) {
                let told = say!(
                    "{name}: this way of making a character isn't offered with it",
                    name = personafix_core::model::said::name("settings/settings", name)
                );
                report.problems.push(told);
            }
        }
    }
    Ok((report, layer, changes))
}

/// The entry of the game data that one of a file is about.
pub(crate) async fn meant(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
    data: &Value,
) -> DataResult<Option<CatalogItem>> {
    let about = kind.split('/').next().unwrap_or_default();
    let mut table = Table::load(pool, edition, about).await?;
    let found = table.find(kind, data, &mut Work(WORK));
    let at = found.map_err(DataError::Invalid)?;
    let at = at.and_then(|i| table.rows[i].old);
    Ok(at.map(|i| table.before.swap_remove(i)))
}

/// Everything that is read for a whole list at once.
async fn read_all(pool: &SqlitePool, edition: Edition) -> DataResult<()> {
    layer::books(pool, edition).await?;
    if edition == Edition::SR6 {
        sr6::presets(pool).await?;
        sr6::metatypes(pool).await?;
        sr6::skills(pool).await?;
        sr6::qualities(pool).await?;
        sr6_arts::powers(pool).await?;
        sr6_arts::collectives(pool).await?;
        sr6_edge::uses(pool).await?;
        sr6_life::modules(pool).await?;
        sr6_matrix::facts(pool).await?;
        sr6_matrix::resonance(pool).await?;
        sr6_objects::kinds(pool).await?;
    } else {
        build::presets(pool, edition).await?;
        metatypes::list(pool, edition).await?;
        skills::facts(pool, edition).await?;
        martial_arts::list(pool, edition).await?;
        matrix::facts(pool, edition).await?;
        actions::listed(pool, edition).await?;
        shop::grades(pool, edition).await?;
        people::bands(pool, edition).await?;
        people::suggestions(pool, edition).await?;
    }
    if edition == Edition::SR5 {
        life_modules::list(pool, &Facts::default()).await?;
        drugs::lab(pool, edition).await?;
    }
    Ok(())
}

/// Folders among these that need another one, or don't go together.
pub fn clashes(folders: &[Folder]) -> Vec<Said> {
    let mut out = vec![];
    for folder in folders {
        let there = |o: &folder::Other| folders.iter().any(|f| f.id != folder.id && o.is(f));
        let needs = folder.needs.iter().filter(|o| !there(o));
        out.extend(
            needs.map(|o| say!("{name} needs {other}", name = &folder.name, other = &o.name)),
        );
        let not_with = folder.not_with.iter().filter(|o| there(o));
        out.extend(not_with.map(|o| {
            say!(
                "{name} can't be used with {other}",
                name = &folder.name,
                other = &o.name
            )
        }));
    }
    out
}

#[cfg(test)]
mod tests;
