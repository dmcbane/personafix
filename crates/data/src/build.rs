//! Character-creation presets ("Standard", "Sum-to-Ten", …) from the game-data catalogue.

use std::collections::BTreeMap;

use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    edition::Edition,
    house_rules::{CustomRef, HouseRules},
    magic::MagicTradition,
    priority::PriorityLevel,
    sr5_talents::Sr5Talent,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, preset_rules};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildPreset {
    pub settings: BuildSettings,
    /// House rules this preset changes from "Standard" that personafix doesn't apply.
    pub ignored: Vec<String>,
}

/// Settings that personafix uses, or that don't change any rule.
const APPLIED: [&str; 15] = [
    "customdatadirectorynames",
    "id",
    "name",
    "gameplayoptionname",
    "books",
    "buildmethod",
    "buildpoints",
    "sumtoten",
    "priorityarray",
    "prioritytable",
    "qualitykarmalimit",
    "contactpointsexpression",
    "nuyenmaxbp",
    "availability",
    "limbcount",
];

/// Build methods the rules engine can check.
const SUPPORTED: [BuildMethod; 5] = [
    BuildMethod::BuildPoints,
    BuildMethod::Priority,
    BuildMethod::SumToTen,
    BuildMethod::Karma,
    BuildMethod::LifeModules,
];

/// The presets that can be used for a new character. An edition without any in the data gets its
/// standard method.
pub async fn presets(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<BuildPreset>> {
    if edition == Edition::SR6 {
        return crate::sr6::presets(pool).await;
    }
    let settings = load(pool, edition, "settings/settings").await?;
    let priorities = load(pool, edition, "priorities/priorities").await?;
    let tables = resource_tables(&priorities)?;
    let talents = sr5_talents(pool, edition, &priorities).await?;
    let mut presets = Vec::new();
    for item in &settings {
        // Custom data can leave out a table, and with it those that use it.
        if !tables.contains_key(text(item, "settings", "prioritytable")?) {
            continue;
        }
        let mut preset = from_item(item, settings.first(), &tables)?;
        preset.settings.sr5_talents = talents.clone();
        if SUPPORTED.contains(&preset.settings.method) {
            presets.push(preset);
        }
    }
    if presets.is_empty() {
        presets.extend(
            std::iter::once(BuildSettings::standard(edition))
                .chain((edition == Edition::SR4).then(BuildSettings::sr4_karma))
                .map(|settings| BuildPreset {
                    settings,
                    ignored: vec![],
                }),
        );
    }
    if edition == Edition::SR4 {
        for item in load(pool, edition, SR4_PRIORITIES).await? {
            presets.push(sr4_priorities(&item)?);
        }
    }
    Ok(presets)
}

/// Tables of priorities for SR4. They are only in the data that someone entered from their book.
const SR4_PRIORITIES: &str = "priorities/sr4";

/// The data of SR4 has all its numbers as text.
fn as_numbers(value: &Value) -> Value {
    match value {
        Value::String(s) => s.parse::<i64>().map_or(value.clone(), Value::from),
        Value::Array(all) => all.iter().map(as_numbers).collect(),
        Value::Object(all) => all
            .iter()
            .map(|(k, v)| (k.clone(), as_numbers(v)))
            .collect(),
        _ => value.clone(),
    }
}

fn sr4_priorities(item: &Value) -> DataResult<BuildPreset> {
    let name = text(item, SR4_PRIORITIES, "name")?;
    let bad = |e: serde_json::Error| DataError::Invalid(format!("{SR4_PRIORITIES} {name}: {e}"));
    let read = |field: &str| item.get(field).map_or(Value::Null, as_numbers);
    let mut table = read("table");
    if let Some(talents) = table["talents"].as_object_mut() {
        for one in talents.values_mut().filter(|t| t.is_object()) {
            *one = Value::Array(vec![one.take()]);
        }
    }
    Ok(BuildPreset {
        settings: BuildSettings {
            name: name.to_string(),
            method: BuildMethod::Priority,
            points: 0,
            priority_array: PriorityLevel::ALL.to_vec(),
            resources: serde_json::from_value(read("nuyen")).map_err(bad)?,
            sr4: Some(serde_json::from_value(table).map_err(bad)?),
            rules: match read("rules") {
                Value::Null => BTreeMap::new(),
                rules => serde_json::from_value(rules).map_err(bad)?,
            },
            ..BuildSettings::standard(Edition::SR4)
        },
        ignored: vec![],
    })
}

/// Nuyen per priority for a priority table ("Prime Runner") or for the presets of a gameplay
/// option ("Street Scum"). None: the data has neither.
pub async fn resources(
    pool: &SqlitePool,
    edition: Edition,
    name: &str,
) -> DataResult<Option<BTreeMap<PriorityLevel, i64>>> {
    let mut tables = resource_tables(&load(pool, edition, "priorities/priorities").await?)?;
    if let Some(table) = tables.remove(name) {
        return Ok(Some(table));
    }
    let settings = load(pool, edition, "settings/settings").await?;
    let Some(preset) = settings
        .iter()
        .find(|s| s.get("gameplayoptionname").and_then(Value::as_str) == Some(name))
    else {
        return Ok(None);
    };
    Ok(tables.remove(text(preset, name, "prioritytable")?))
}

pub(crate) async fn load(
    pool: &SqlitePool,
    edition: Edition,
    kind: &str,
) -> DataResult<Vec<Value>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = ? AND kind = ? ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(kind)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|(json,)| {
            serde_json::from_str(json).map_err(|e| DataError::Invalid(format!("{kind}: {e}")))
        })
        .collect()
}

/// What the priorities give the talents that aren't in the core rulebook.
pub async fn talents(pool: &SqlitePool) -> DataResult<Vec<Sr5Talent>> {
    let edition = Edition::SR5;
    let priorities = load(pool, edition, "priorities/priorities").await?;
    sr5_talents(pool, edition, &priorities).await
}

async fn sr5_talents(
    pool: &SqlitePool,
    edition: Edition,
    priorities: &[Value],
) -> DataResult<Vec<Sr5Talent>> {
    let mut out = vec![];
    if edition != Edition::SR5 {
        return Ok(out);
    }
    let of_talent = |p: &&Value| p.get("category").and_then(Value::as_str) == Some("Talent");
    for row in priorities.iter().filter(of_talent) {
        let level = level(text(row, "priorities", "value")?)?;
        for one in all(row.pointer("/talents/talent")) {
            let name = text(one, "priorities", "value")?;
            let Some(tradition) = MagicTradition::of_quality(name) else {
                continue;
            };
            let source: Option<(String,)> = sqlx::query_as(
                "SELECT source FROM catalog \
                 WHERE edition = 'SR5' AND kind = 'qualities/qualities' AND name = ?",
            )
            .bind(name)
            .fetch_optional(pool)
            .await?;
            // Without its quality, custom data has taken it out.
            let Some((source,)) = source else {
                continue;
            };
            let small = |field: &str| match one.get(field) {
                None => Ok(0),
                Some(_) => number::<u8>(one, name, field),
            };
            let names = |list: &str| {
                let names = all(one.pointer(list)).into_iter();
                names.map(|n| n.as_str().unwrap_or_default().to_string())
            };
            let groups: Vec<_> = names("/skillgroupchoices/skillgroup").collect();
            let skills: Vec<_> = names("/skillchoices/skill").collect();
            let (count, rating) = match groups.is_empty() {
                true => ("skillqty", "skillval"),
                false => ("skillgroupqty", "skillgroupval"),
            };
            out.push(Sr5Talent {
                level,
                tradition,
                magic: small("magic")?,
                source,
                count: small(count)?.into(),
                rating: small(rating)?,
                groups,
                skills,
            });
        }
    }
    Ok(out)
}

/// One or several of the same.
fn all(node: Option<&Value>) -> Vec<&Value> {
    match node {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    }
}

pub(crate) type ResourceTables = BTreeMap<String, BTreeMap<PriorityLevel, i64>>;

pub(crate) fn resource_tables(priorities: &[Value]) -> DataResult<ResourceTables> {
    let mut tables = ResourceTables::new();
    for row in priorities
        .iter()
        .filter(|p| p.get("category").and_then(Value::as_str) == Some("Resources"))
    {
        let name = text(row, "priorities", "prioritytable")?;
        let level = level(text(row, name, "value")?)?;
        let nuyen = number(row, name, "resources")?;
        tables
            .entry(name.to_string())
            .or_default()
            .insert(level, nuyen);
    }
    Ok(tables)
}

pub(crate) fn from_item(
    item: &Value,
    standard: Option<&Value>,
    tables: &ResourceTables,
) -> DataResult<BuildPreset> {
    let name = text(item, "settings", "name")?;
    let method = method(text(item, name, "buildmethod")?)?;
    let table = text(item, name, "prioritytable")?;
    let contacts = text(item, name, "contactpointsexpression")?;
    let mut before = preset_rules::CONTACTS.into_iter();
    let contact_multiplier = before
        .find_map(|b| contacts.strip_prefix(b))
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| DataError::Invalid(format!("{name}: contact points are '{contacts}'")))?;
    let house = HouseRules {
        name: name.to_string(),
        books: books(item, name)?,
        data: folders(item),
        ..Default::default()
    };
    let settings = BuildSettings {
        name: name.to_string(),
        method,
        points: number(item, name, "buildpoints")?,
        sum_to_ten: number(item, name, "sumtoten")?,
        priority_array: text(item, name, "priorityarray")?
            .chars()
            .map(|c| level(&c.to_string()))
            .collect::<Result<_, _>>()?,
        quality_limit: number(item, name, "qualitykarmalimit")?,
        contact_multiplier,
        max_nuyen_karma: number(item, name, "nuyenmaxbp")?,
        max_availability: number(item, name, "availability")?,
        limb_count: number(item, name, "limbcount")?,
        resources: tables
            .get(table)
            .cloned()
            .ok_or_else(|| DataError::Invalid(format!("{name}: no priority table '{table}'")))?,
        sr4: None,
        sr5_talents: vec![],
        sr6: None,
        sr6_method: None,
        house,
        rules: preset_rules::read(item, name)?,
        sr6_level: None,
    };
    let ignored = standard.map_or(vec![], |standard| unapplied(item, standard));
    Ok(BuildPreset { settings, ignored })
}

/// What it changes from the standard preset that isn't applied, worded for display.
pub(crate) fn unapplied(item: &Value, standard: &Value) -> Vec<String> {
    let Some(fields) = item.as_object() else {
        return vec![];
    };
    let changed = fields
        .iter()
        .filter(|(k, v)| !APPLIED.contains(&k.as_str()) && standard.get(k) != Some(v))
        .map(|(k, _)| k.clone())
        .filter(|k| !preset_rules::applies(k) && k != "karmacost");
    changed
        .chain(preset_rules::unused_prices(item, standard))
        .filter_map(|k| preset_rules::unused(&k))
        .collect()
}

/// The codes of the books it uses. None: it doesn't say, so all of them.
pub(crate) fn books(item: &Value, name: &str) -> DataResult<Option<Vec<String>>> {
    let books = match item.pointer("/books/book") {
        None => return Ok(None),
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    };
    let code = |b: &Value| b.as_str().map(str::to_string);
    let codes: Option<Vec<String>> = books.into_iter().map(code).collect();
    let codes = codes.ok_or_else(|| DataError::Invalid(format!("{name}: books are unreadable")))?;
    Ok(Some(codes))
}

/// The custom data it uses, in order. It names a folder, or the id and version of one.
pub(crate) fn folders(item: &Value) -> Vec<CustomRef> {
    let list = "/customdatadirectorynames/customdatadirectoryname";
    let all = match item.pointer(list) {
        Some(Value::Array(all)) => all.iter().collect(),
        one => one.into_iter().collect::<Vec<_>>(),
    };
    let field = |f: &Value, key: &str| f[key].as_str().unwrap_or_default().to_string();
    let on = all.into_iter().filter(|f| field(f, "enabled") != "False");
    let mut on: Vec<_> = on.collect();
    on.sort_by_key(|f| field(f, "order").parse::<i32>().unwrap_or(i32::MAX));
    let mut out: Vec<CustomRef> = vec![];
    for folder in on {
        let text = field(folder, "directoryname");
        let (id, version) = text.split_once('>').unwrap_or((&text, ""));
        if !id.is_empty() && !out.iter().any(|f| f.id == id) {
            out.push(CustomRef {
                id: id.to_string(),
                name: id.to_string(),
                version: version.to_string(),
                print: String::new(),
            });
        }
    }
    out
}

/// A build method as Chummer names it.
pub fn method(name: &str) -> DataResult<BuildMethod> {
    match name {
        "BP" => Ok(BuildMethod::BuildPoints),
        "Priority" => Ok(BuildMethod::Priority),
        "SumtoTen" => Ok(BuildMethod::SumToTen),
        "Karma" => Ok(BuildMethod::Karma),
        "LifeModule" => Ok(BuildMethod::LifeModules),
        _ => Err(DataError::Invalid(format!("unknown build method '{name}'"))),
    }
}

fn level(name: &str) -> DataResult<PriorityLevel> {
    serde_json::from_value(Value::from(name))
        .map_err(|_| DataError::Invalid(format!("unknown priority '{name}'")))
}

fn text<'a>(item: &'a Value, name: &str, field: &str) -> DataResult<&'a str> {
    item.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::Invalid(format!("{name}: no {field}")))
}

fn number<T: std::str::FromStr>(item: &Value, name: &str, field: &str) -> DataResult<T> {
    let value = text(item, name, field)?;
    value
        .parse()
        .map_err(|_| DataError::Invalid(format!("{name}: {field} is '{value}'")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use PriorityLevel::{A, B, C, D, E};
    use personafix_core::model::rule_table::Rule;
    use serde_json::json;

    fn item() -> Value {
        json!({
            "name": "Mine", "buildmethod": "SumtoTen", "buildpoints": "35", "sumtoten": "14",
            "priorityarray": "BCDEE", "prioritytable": "Rich", "qualitykarmalimit": "30", "nuyenmaxbp": "10",
            "availability": "15",
            "contactpointsexpression": "{CHAUnaug} * 6", "limbcount": "5",
            "excludelimbslot": "skull", "dronemods": "True", "somethingnew": "True",
            "books": {"book": ["SR5", "RF"]},
            "customdatadirectorynames": {"customdatadirectoryname": [
                {"directoryname": "4b3a>2.0.0", "enabled": "True", "order": "1"},
                {"directoryname": "Ours", "enabled": "True", "order": "0"},
                {"directoryname": "Off", "enabled": "False", "order": "2"}
            ]}
        })
    }

    fn tables() -> ResourceTables {
        [("Rich".to_string(), [(A, 9), (E, 1)].into())].into()
    }

    #[test]
    fn a_preset_is_read_and_unapplied_rules_are_named() {
        let preset = from_item(
            &item(),
            Some(&json!({"excludelimbslot": "", "dronemods": "False"})),
            &tables(),
        )
        .unwrap();
        let s = preset.settings;
        assert_eq!(s.method, BuildMethod::SumToTen);
        assert_eq!((s.points, s.sum_to_ten, s.quality_limit), (35, 14, 30));
        assert_eq!(s.priority_array, [B, C, D, E, E]);
        assert_eq!((s.contact_multiplier, s.limb_count), (6, 5));
        assert_eq!(s.max_availability, 15);
        assert_eq!(s.resources[&A], 9);
        assert_eq!(
            s.rules,
            [(Rule::SkullCounts, 0), (Rule::DroneArmor, 0)].into()
        );
        assert_eq!(s.house.name, "Mine");
        assert_eq!(s.house.books.unwrap(), ["SR5", "RF"]);
        let data = s
            .house
            .data
            .iter()
            .map(|d| (d.id.as_str(), d.version.as_str()));
        assert_eq!(data.collect::<Vec<_>>(), [("Ours", ""), ("4b3a", "2.0.0")]);
        assert_eq!(preset.ignored, ["somethingnew"]);
    }

    #[test]
    fn values_that_cannot_be_read_are_errors() {
        for (field, value) in [
            ("buildmethod", "Dice"),
            ("sumtoten", "ten"),
            ("priorityarray", "ABCDX"),
            ("prioritytable", "Poor"),
            ("contactpointsexpression", "{LOG}"),
        ] {
            let mut item = item();
            item[field] = value.into();
            assert!(from_item(&item, None, &tables()).is_err(), "{field}");
        }
    }

    #[test]
    fn a_table_for_sr4_is_read_whole_or_not_at_all() {
        let mut item = json!({
            "name": "Ours", "nuyen": {"A": 900, "E": 1}, "rules": {"free_knowledge": 4},
            "table": {"heritage": {"A": {"Human": 9}}, "talents": {}, "attributes": {"A": 19},
                "skills": {"A": {"points": 33, "groups": 3}}, "contacts": {"A": 7}, "contactPoints": 4}
        });
        let read = sr4_priorities(&item).unwrap().settings;
        assert_eq!((read.method, read.points), (BuildMethod::Priority, 0));
        assert_eq!(read.resources[&A], 900);
        assert_eq!(read.rules, [(Rule::FreeKnowledge, 4)].into());
        assert_eq!(read.sr4.as_ref().unwrap().skills[&A].groups, 3);

        // As it comes back from a folder that changes it: all is text, and a list of one is none.
        item["table"]["talents"] = json!({"A": [{"tradition": "Adept", "rating": 4}]});
        let whole = sr4_priorities(&item).unwrap().settings;
        let back = json!({
            "name": "Ours", "nuyen": {"A": "900", "E": "1"}, "rules": {"free_knowledge": "4"},
            "table": {"heritage": {"A": {"Human": "9"}}, "talents": {"A": {"tradition": "Adept", "rating": "4"}},
                "attributes": {"A": "19"}, "skills": {"A": {"points": "33", "groups": "3"}},
                "contacts": {"A": "7"}, "contactPoints": "4"}
        });
        assert_eq!(sr4_priorities(&back).unwrap().settings, whole);
        item["table"]["skils"] = json!({});
        assert!(sr4_priorities(&item).is_err());
    }

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_priority_preset_in_the_data_loads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        let sr5 = presets(&pool, Edition::SR5).await.unwrap();
        let mut standard = BuildSettings::standard(Edition::SR5);
        standard.house = HouseRules {
            name: "Standard".to_string(),
            books: Some(vec!["SR5".to_string()]),
            ..Default::default()
        };
        // Their numbers are checked in tests/talents.rs.
        assert!(!sr5[0].settings.sr5_talents.is_empty());
        standard.sr5_talents = sr5[0].settings.sr5_talents.clone();
        assert_eq!(sr5[0].settings, standard);
        assert!(sr5[0].ignored.is_empty());
        let find = |name: &str| {
            let p = sr5.iter().find(|p| p.settings.name == name);
            p.unwrap_or_else(|| panic!("no {name}")).settings.clone()
        };
        assert_eq!(find("Sum-to-Ten Improved").sum_to_ten, 14);
        assert_eq!(find("High Life").priority_array, [A, A, B, C, C]);
        assert_eq!(find("Street Level").resources[&A], 75_000);
        assert_eq!(find("Prime Runner").contact_multiplier, 6);
        let sr4 = presets(&pool, Edition::SR4).await.unwrap();
        assert_eq!(sr4[0].settings.points, 400);
    }
}
