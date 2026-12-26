//! Making entries: which fields a kind has, what to start from, and whether the result works.

use std::collections::{BTreeMap, HashMap};

use personafix_core::engine::bonus_guide::{Meaning, average, needs};
use personafix_core::model::edition::Edition;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use super::{BLOCKS, one, words};
use crate::{
    DataError, DataResult,
    catalog::{CatalogItem, everything, identify, text},
    critters::{self, CritterOrder},
    custom::{self, Draft, Entry, IS_ID, Own, Report, meant, tried, unmarked},
    layer::{Change, Layer},
    shop::{self, Order},
};

/// What the values of a field look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    Text,
    /// Only as a number in the data.
    Number,
    /// true or false.
    Truth,
    /// It is there or it isn't.
    Flag,
    /// Several words or numbers. In SR4 and SR5 a single one stands without a list.
    List,
    /// Fields of its own.
    More,
}

/// A field that entries of a kind have.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shaped {
    pub name: String,
    pub label: String,
    pub holds: Holds,
    /// Every entry has it.
    pub always: bool,
    /// How many of a hundred entries have it.
    pub share: usize,
    /// What others have there. All there is, if it is only a few things.
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    pub label: String,
    /// Its entries are just words.
    pub words: bool,
    pub fields: Vec<Shaped>,
}

const FEW: usize = 40;
const SOME: usize = 5;
/// Not learned: they have their own place in the form.
const OWN: [&str; 7] = [
    "id",
    "name",
    "required",
    "forbidden",
    "effects",
    "bonuses",
    "play",
];

fn holds(all: &[&Value]) -> Holds {
    let every = |is: fn(&Value) -> bool| all.iter().all(|v| is(v));
    let single = |v: &Value| !v.is_object() && !v.is_array();
    let lists = |v: &&&Value| v.as_array().is_some_and(|l| l.iter().all(single));
    let (listed, other) = (
        all.iter().filter(lists).count(),
        all.iter().filter(|v| single(v)).count(),
    );
    if listed + other < all.len() {
        Holds::More
    } else if listed > 0 {
        Holds::List
    } else if every(|v| v == "") {
        Holds::Flag
    } else if every(Value::is_boolean) {
        Holds::Truth
    } else if every(Value::is_number) {
        Holds::Number
    } else {
        Holds::Text
    }
}

fn by_field(all: &[CatalogItem]) -> BTreeMap<&str, Vec<&Value>> {
    let mut out: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    let fields = all.iter().filter_map(|i| i.data.as_object()).flatten();
    for (name, value) in fields {
        out.entry(name).or_default().push(value);
    }
    out
}

/// The values from the most common to the rarest.
fn common(all: &[&Value]) -> Vec<Value> {
    let mut count: HashMap<String, (usize, &Value)> = HashMap::new();
    for value in all {
        count.entry(value.to_string()).or_insert((0, value)).0 += 1;
    }
    let mut all: Vec<_> = count.into_iter().collect();
    all.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    all.into_iter().map(|(_, (_, v))| v.clone()).collect()
}

fn word(value: &Value) -> String {
    value.as_str().map_or(value.to_string(), str::to_string)
}

fn joined(value: &Value) -> String {
    match value {
        Value::Array(all) => all.iter().map(word).collect::<Vec<_>>().join(", "),
        one => word(one),
    }
}

/// Learns from what there is.
pub async fn shape(pool: &SqlitePool, edition: Edition, kind: &str) -> DataResult<Shape> {
    let all = everything(pool, edition, kind).await?;
    let blocks = BLOCKS.map(|(b, _)| b);
    let mut fields = vec![];
    for (name, values) in by_field(&all) {
        if name.starts_with(['@', '$']) || OWN.contains(&name) || blocks.contains(&name) {
            continue;
        }
        let holds = holds(&values);
        let mut examples: Vec<String> = match holds {
            Holds::Text | Holds::Number => common(&values).iter().map(word).collect(),
            Holds::List => common(&values).iter().map(joined).collect(),
            _ => vec![],
        };
        examples.retain(|e| !e.is_empty());
        if examples.len() > FEW {
            examples.truncate(SOME);
        }
        fields.push(Shaped {
            label: words::field(name),
            name: name.to_string(),
            holds,
            always: values.len() == all.len(),
            share: values.len() * 100 / all.len().max(1),
            examples,
        });
    }
    fields.sort_by(|a, b| b.share.cmp(&a.share).then(a.label.cmp(&b.label)));
    Ok(Shape {
        label: words::kind(kind),
        words: !all.is_empty() && all.iter().all(|i| i.data.is_string()),
        fields,
    })
}

/// A new entry with the fields that most of its kind have, each with what is usual there.
pub async fn blank(pool: &SqlitePool, edition: Edition, kind: &str, id: &str) -> DataResult<Value> {
    let all = everything(pool, edition, kind).await?;
    if !all.is_empty() && all.iter().all(|i| i.data.is_string()) {
        return Ok(json!(""));
    }
    let mut out = Map::new();
    out.insert("id".to_string(), json!(id));
    out.insert("name".to_string(), json!(""));
    for (name, values) in by_field(&all) {
        let own = OWN.contains(&name) || BLOCKS.iter().any(|(b, _)| *b == name);
        let shown = matches!(name, "source" | "page" | "effectInProse");
        // Some of SR6 have the words of the book beside the number.
        let printed = name.ends_with("Text");
        let usual = match holds(&values) {
            Holds::More => values.len() == all.len(),
            _ => values.len() * 4 >= all.len() * 3 && !printed,
        };
        if !usual || own || shown || name.starts_with(['@', '$']) {
            continue;
        }
        if let Some(most) = common(&values).into_iter().next() {
            out.insert(name.to_string(), most);
        }
    }
    Ok(Value::Object(out))
}

/// A new entry made from another. It isn't of a book.
pub fn copied(mut data: Value, id: &str) -> Value {
    if let Some(fields) = data.as_object_mut() {
        fields.remove("source");
        fields.remove("page");
        fields.insert("id".to_string(), json!(id));
    }
    data
}

/// The entry of the game data that an entry of a folder changes, and the entry without the marks
/// that say so.
pub async fn opened(
    pool: &SqlitePool,
    edition: Edition,
    entry: &Entry,
) -> DataResult<(Option<CatalogItem>, Value)> {
    let old = match entry.adds {
        true => None,
        false => meant(pool, edition, &entry.kind, &entry.data).await?,
    };
    let mut data = entry.data.clone();
    unmarked(&mut data);
    Ok((old, data))
}

/// A changed entry in the form in which a folder finds the one it is for. SR4's have no ids, and
/// some of them share a name.
async fn marked(
    pool: &SqlitePool,
    edition: Edition,
    old: &CatalogItem,
    data: &Value,
) -> DataResult<Value> {
    let is_old = async |data: &Value| -> DataResult<bool> {
        let found = meant(pool, edition, &old.kind, data).await?;
        Ok(found.is_some_and(|f| f.id == old.id))
    };
    let mut data = data.clone();
    if is_old(&data).await? {
        return Ok(data);
    }
    if text(&old.data, "id").is_empty() && text(&data, "name") != old.name {
        return Err(DataError::Invalid(
            "The entries of this kind are known by their names, so this one keeps its name. \
             Make a new one from it instead."
                .to_string(),
        ));
    }
    let same: Vec<String> = (old.data.as_object().into_iter().flatten())
        .filter(|(field, value)| {
            let plain = value.as_str().is_some_and(|v| !v.is_empty());
            plain && *field != "id" && data.get(field) == Some(value)
        })
        .map(|(field, _)| field.clone())
        .collect();
    for field in same {
        data[&field] = json!({"$text": data[&field], format!("@{IS_ID}"): "True"});
        if is_old(&data).await? {
            return Ok(data);
        }
    }
    Err(DataError::Invalid(
        "The game data has several of this name, and nothing that you left as it was tells them \
         apart. Make a new one instead."
            .to_string(),
    ))
}

/// How an entry does.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Checked {
    /// Why it can't be kept.
    pub stops: Vec<String>,
    /// What the player should know.
    pub notes: Vec<String>,
    pub needs: Vec<String>,
    pub meaning: Meaning,
    /// As a shop would have it. "": it isn't sold by itself.
    pub price: String,
}

/// An entry that is being written.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Work {
    pub folder: String,
    /// What it takes the place of in the folder.
    #[serde(default)]
    pub was: Option<Entry>,
    pub kind: String,
    /// The id of the entry of the game data that it changes. None: it is a new one.
    #[serde(default)]
    pub changes: Option<String>,
    pub data: Value,
}

/// An entry with everything around it, tried out.
pub struct Tried {
    pub checked: Checked,
    /// The game data with it. None: it can't be kept.
    pub with: Option<With>,
}

pub struct With {
    pub draft: Draft,
    pub layer: Layer,
    pub item: CatalogItem,
}

async fn written(pool: &SqlitePool, edition: Edition, work: &Work) -> DataResult<Entry> {
    let gone = || DataError::Invalid("The entry it changes isn't there anymore".to_string());
    let data = match &work.changes {
        None => work.data.clone(),
        Some(id) => {
            let old = one(pool, edition, &work.kind, id).await?.ok_or_else(gone)?;
            marked(pool, edition, &old, &work.data).await?
        }
    };
    Ok(Entry {
        file: work.was.as_ref().map_or(String::new(), |w| w.file.clone()),
        kind: work.kind.clone(),
        adds: work.changes.is_none(),
        data,
    })
}

/// Reads the folder with the entry in it the way the app would. `before`: how the folder did
/// without it.
pub async fn check(
    pool: &SqlitePool,
    edition: Edition,
    own: &Own,
    before: &Report,
    work: &Work,
) -> DataResult<Tried> {
    let mut out = Checked::default();
    let refused = |mut checked: Checked, e: DataError| match e {
        DataError::Invalid(problem) => {
            checked.stops.push(problem);
            Ok(Tried {
                checked,
                with: None,
            })
        }
        e => Err(e),
    };
    let entry = match written(pool, edition, work).await {
        Ok(entry) => entry,
        Err(e) => return refused(out, e),
    };
    let draft = match own.draft(&work.folder, work.was.as_ref(), Some(&entry)) {
        Ok(draft) => draft,
        Err(e) => return refused(out, e),
    };
    let (report, layer, changes) = tried(pool, edition, &draft.folder).await?;
    let new = |all: &[String], known: &[String]| -> Vec<String> {
        let all = all.iter().filter(|p| !known.contains(p));
        all.cloned().collect()
    };
    out.stops.extend(new(&report.idle, &before.idle));
    if report.refused != before.refused {
        out.stops.extend(report.refused);
    }
    out.notes.extend(new(&report.problems, &before.problems));

    let mut plain = entry.data.clone();
    unmarked(&mut plain);
    let (name, _) = identify(&work.kind, &plain).unwrap_or_default();
    let same = |other: &&CatalogItem| other.name.eq_ignore_ascii_case(&name);
    if entry.adds {
        let all = everything(&layer.pool, edition, &work.kind).await?;
        if all.iter().filter(same).count() > 1 {
            // The app looks many things up by name.
            out.stops.push(format!(
                "There is another {name} already. Give it a name of its own."
            ));
        }
    }
    out.meaning = super::meaning(&work.kind, edition, &plain);
    out.needs = needs::told(&plain, &work.kind, edition).0;
    let item = changes.into_iter().find_map(|c| match c {
        Change::Put(item) if item.kind == work.kind && item.data == plain => Some(item),
        _ => None,
    });
    let Some(item) = item.filter(|_| out.stops.is_empty()) else {
        layer.pool.close().await;
        if out.stops.is_empty() {
            out.stops.push("Nothing is changed yet".to_string());
        }
        return Ok(Tried {
            checked: out,
            with: None,
        });
    };
    priced(&layer, edition, &item, &mut out).await?;
    alive(&layer, edition, &item, &mut out).await?;
    Ok(Tried {
        checked: out,
        with: Some(With { draft, layer, item }),
    })
}

/// Kinds that a shop sells as they are.
const SOLD: [&str; 7] = [
    "weapons/weapons",
    "armor/armors",
    "gear/gears",
    "cyberware/cyberwares",
    "bioware/biowares",
    "drugs/drugs",
    "vehicles/vehicles",
];

/// Makes a character of a critter or spirit, as somebody who picks it would.
async fn alive(
    layer: &Layer,
    edition: Edition,
    item: &CatalogItem,
    out: &mut Checked,
) -> DataResult<()> {
    let all = match critters::list(&layer.pool, edition).await {
        Err(DataError::Invalid(problem)) => {
            out.stops.push(problem);
            return Ok(());
        }
        all => all?,
    };
    let kinds = [critters::KIND, "traditions/spirits"];
    let one = all.into_iter().find(|c| c.id == item.id);
    let Some(critter) = one.filter(|_| kinds.contains(&item.kind.as_str())) else {
        return Ok(());
    };
    let order = CritterOrder {
        id: critter.id,
        force: critter.most.min(3),
        ..Default::default()
    };
    match critters::build(&layer.pool, edition, &order).await {
        Ok((_, left_out)) => out.notes.extend(left_out),
        Err(DataError::Invalid(problem)) => out.stops.push(problem),
        Err(e) => return Err(e),
    }
    Ok(())
}

async fn priced(
    layer: &Layer,
    edition: Edition,
    item: &CatalogItem,
    out: &mut Checked,
) -> DataResult<()> {
    if !SOLD.contains(&item.kind.as_str()) || item.data.get("hide").is_some() {
        return Ok(());
    }
    let order = Order {
        id: item.id.clone(),
        career: true,
        ..Order::of(&item.kind, &item.name)
    };
    let mut n = 0;
    let mut id = || {
        n += 1;
        n.to_string()
    };
    let buyer = average(edition).as_draft();
    match shop::offer(&layer.pool, &buyer, &order, None, &mut id).await {
        Ok(offer) => {
            let essence = match offer.essence {
                0 => String::new(),
                e => format!(", Essence {}", f64::from(e) / 100.0),
            };
            let availability = match offer.availability.as_str() {
                "" => String::new(),
                a => format!(", availability {a}"),
            };
            out.price = format!("{} nuyen{availability}{essence}", offer.cost);
            out.notes.extend(offer.notes);
        }
        Err(DataError::Invalid(problem)) => out.notes.push(problem),
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Takes an entry out of a folder, if the rest can do without it.
pub async fn without(
    pool: &SqlitePool,
    edition: Edition,
    own: &Own,
    folder: &str,
    entry: &Entry,
) -> DataResult<()> {
    let draft = own.draft(folder, Some(entry), None)?;
    let report = custom::check(pool, edition, &draft.folder).await?;
    if let Some(why) = report.refused {
        return Err(DataError::Invalid(format!(
            "The rest of the folder needs it: {why}"
        )));
    }
    draft.keep()
}

#[cfg(test)]
mod tests;
