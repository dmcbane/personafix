//! Character-creation presets ("Standard", "Sum-to-Ten", …) from the game-data catalogue.

use std::collections::BTreeMap;

use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    edition::Edition,
    house_rules::HouseRules,
    priority::PriorityLevel,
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
const APPLIED: [&str; 14] = [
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
    let tables = resource_tables(&load(pool, edition, "priorities/priorities").await?)?;
    let mut presets = Vec::new();
    for item in &settings {
        // Custom data can leave out a table, and with it those that use it.
        if !tables.contains_key(text(item, "settings", "prioritytable")?) {
            continue;
        }
        let preset = from_item(item, settings.first(), &tables)?;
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
    Ok(presets)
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

async fn load(pool: &SqlitePool, edition: Edition, kind: &str) -> DataResult<Vec<Value>> {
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

type ResourceTables = BTreeMap<String, BTreeMap<PriorityLevel, i64>>;

fn resource_tables(priorities: &[Value]) -> DataResult<ResourceTables> {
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

fn from_item(
    item: &Value,
    standard: Option<&Value>,
    tables: &ResourceTables,
) -> DataResult<BuildPreset> {
    let name = text(item, "settings", "name")?;
    let method = method(text(item, name, "buildmethod")?)?;
    let table = text(item, name, "prioritytable")?;
    let contacts = text(item, name, "contactpointsexpression")?;
    let contact_multiplier = contacts
        .strip_prefix("{CHAUnaug} * ")
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| DataError::Invalid(format!("{name}: contact points are '{contacts}'")))?;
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
        sr6: None,
        sr6_method: None,
        house: HouseRules::default(),
        rules: preset_rules::read(item, name)?,
        sr6_level: None,
    };
    let ignored = match (item.as_object(), standard) {
        (Some(fields), Some(standard)) => fields
            .iter()
            .filter(|(k, v)| !APPLIED.contains(&k.as_str()) && standard.get(k) != Some(v))
            .filter(|(k, _)| !preset_rules::applies(k) && *k != "karmacost")
            .map(|(k, _)| k.clone())
            .chain(preset_rules::unused_prices(item, standard))
            .filter_map(|k| preset_rules::unused(&k))
            .collect(),
        _ => vec![],
    };
    Ok(BuildPreset { settings, ignored })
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
            "excludelimbslot": "skull", "dronemods": "True"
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
        assert_eq!(s.rules, [(Rule::SkullCounts, 0)].into());
        assert_eq!(preset.ignored, ["drones modified by their own rules"]);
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

    #[tokio::test]
    #[ignore = "needs game_data.db"]
    async fn every_priority_preset_in_the_data_loads() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
        let pool = SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
            .await
            .unwrap();
        let sr5 = presets(&pool, Edition::SR5).await.unwrap();
        assert_eq!(sr5[0].settings, BuildSettings::standard(Edition::SR5));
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
