//! Metatypes and metavariants from the game-data catalogue.

use personafix_core::model::{
    attributes::{Metatype, PriorityGrant, RacialLimits},
    edition::Edition,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult};

/// A metatype or metavariant that can be chosen for a new character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetatypeOption {
    pub limits: RacialLimits,
    pub source: String,
    pub page: String,
    /// Names of the qualities it comes with.
    pub qualities: Vec<String>,
}

/// Every choice in an edition, each metatype followed by its metavariants.
pub async fn list(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<MetatypeOption>> {
    if edition == Edition::SR6 {
        return crate::sr6::metatypes(pool).await;
    }
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog \
         WHERE edition = ? AND kind = 'metatypes/metatypes' ORDER BY rowid",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let heritage: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog \
         WHERE edition = ? AND kind = 'priorities/priorities' ORDER BY rowid",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let priorities: Vec<Value> = heritage
        .iter()
        .map(|(json,)| serde_json::from_str(json))
        .collect::<Result<_, _>>()
        .map_err(|e| DataError::Invalid(format!("priority table: {e}")))?;
    let mut options = Vec::new();
    for (name, json) in rows {
        let data: Value = serde_json::from_str(&json)
            .map_err(|e| DataError::Invalid(format!("metatype '{name}': {e}")))?;
        options.extend(from_item(&name, &data, &priorities, edition)?);
    }
    Ok(options)
}

/// One metatype's catalogue entry, plus an option for each of its metavariants.
pub fn from_item(
    name: &str,
    data: &Value,
    priorities: &[Value],
    edition: Edition,
) -> DataResult<Vec<MetatypeOption>> {
    let mut options = vec![option(name, None, data, data, edition)?];
    for variant in many(data.pointer("/metavariants/metavariant")) {
        let variant_name = field(variant, "name")
            .ok_or_else(|| DataError::Invalid(format!("unnamed metavariant of {name}")))?;
        options.push(option(name, Some(variant_name), variant, data, edition)?);
    }
    for option in &mut options {
        let variant = option.limits.metavariant.as_deref();
        option.limits.priority = grants(name, variant, priorities)?;
    }
    Ok(options)
}

/// What a metatype or metavariant gets at each priority that allows it.
fn grants(
    name: &str,
    metavariant: Option<&str>,
    priorities: &[Value],
) -> DataResult<Vec<PriorityGrant>> {
    let mut grants = Vec::new();
    for entry in priorities
        .iter()
        .filter(|p| field(p, "category") == Some("Heritage"))
    {
        let named = |list: Vec<&Value>, wanted: &str| {
            list.into_iter()
                .find(|m| field(m, "name") == Some(wanted))
                .cloned()
        };
        let row =
            named(many(entry.pointer("/metatypes/metatype")), name).and_then(
                |m| match metavariant {
                    None => Some(m),
                    Some(v) => named(many(m.pointer("/metavariants/metavariant")), v),
                },
            );
        let Some(row) = row else { continue };
        let number = |key: &str| {
            let text = field(&row, key).unwrap_or("0");
            text.parse()
                .map_err(|_| DataError::Invalid(format!("{name}: priority {key} is '{text}'")))
        };
        let level = field(entry, "value").unwrap_or_default();
        grants.push(PriorityGrant {
            level: serde_json::from_value(Value::from(level))
                .map_err(|_| DataError::Invalid(format!("unknown priority '{level}'")))?,
            special_points: number("value")?,
            karma: number("karma")?,
        });
    }
    Ok(grants)
}

fn bonus_of(data: &Value) -> Option<Value> {
    data.get("bonus").filter(|b| b.is_object()).cloned()
}

/// A metatype's or metavariant's own entry. None: it isn't in the game data.
async fn find(
    pool: &SqlitePool,
    edition: Edition,
    metatype: &str,
    metavariant: Option<&str>,
) -> DataResult<Option<Value>> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = ? AND name = ? \
         AND kind IN ('metatypes/metatypes', 'critters/metatypes') ORDER BY kind DESC",
    )
    .bind(edition.to_string())
    .bind(metatype)
    .fetch_optional(pool)
    .await?;
    let Some((json,)) = row else { return Ok(None) };
    let data: Value =
        serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{metatype}: {e}")))?;
    let Some(variant) = metavariant else {
        return Ok(Some(data));
    };
    let variants = many(data.pointer("/metavariants/metavariant"));
    let found = variants
        .into_iter()
        .find(|v| field(v, "name") == Some(variant));
    Ok(found.cloned())
}

/// What a metatype gives besides attributes. None: nothing, or it isn't in the game data.
pub async fn bonus(
    pool: &SqlitePool,
    edition: Edition,
    metatype: &str,
    metavariant: Option<&str>,
) -> DataResult<Option<Value>> {
    let entry = find(pool, edition, metatype, metavariant).await?;
    Ok(entry.as_ref().and_then(bonus_of))
}

/// The qualities a metatype comes with, and what is picked for each.
pub async fn qualities(
    pool: &SqlitePool,
    edition: Edition,
    metatype: &str,
    metavariant: Option<&str>,
) -> DataResult<Vec<(String, String)>> {
    let entry = find(pool, edition, metatype, metavariant).await?;
    let all = entry.as_ref().map(racial).unwrap_or_default();
    let named = all.into_iter().filter_map(|q| {
        let name = q.as_str().or_else(|| field(q, "$text"))?;
        Some((
            name.to_string(),
            field(q, "@select").unwrap_or_default().to_string(),
        ))
    });
    Ok(named.collect())
}

fn racial(data: &Value) -> Vec<&Value> {
    ["positive", "negative"]
        .iter()
        .flat_map(|sign| many(data.pointer(&format!("/qualities/{sign}/quality"))))
        .collect()
}

/// SR4 metavariants leave out the limits they share with their metatype, hence `parent`.
fn option(
    name: &str,
    metavariant: Option<&str>,
    data: &Value,
    parent: &Value,
    edition: Edition,
) -> DataResult<MetatypeOption> {
    let label = metavariant.map_or(name.to_string(), |v| format!("{name} ({v})"));
    let get = |key: &str| field(data, key).or_else(|| field(parent, key));
    let number = |key: &str| -> DataResult<u8> {
        let text = get(key).unwrap_or_default();
        text.parse()
            .map_err(|_| DataError::Invalid(format!("{label}: {key} is '{text}'")))
    };
    let range = |code: &str| -> DataResult<(u8, u8)> {
        Ok((
            number(&format!("{code}min"))?,
            number(&format!("{code}max"))?,
        ))
    };
    let cost_key = if edition == Edition::SR4 {
        "bp"
    } else {
        "karma"
    };
    let cost = field(data, cost_key).unwrap_or_default();
    Ok(MetatypeOption {
        limits: RacialLimits {
            metatype: Metatype::from(name),
            edition,
            body: range("bod")?,
            agility: range("agi")?,
            reaction: range("rea")?,
            strength: range("str")?,
            willpower: range("wil")?,
            logic: range("log")?,
            intuition: range("int")?,
            charisma: range("cha")?,
            edge: range("edg")?,
            metavariant: metavariant.map(str::to_string),
            category: field(parent, "category").unwrap_or_default().to_string(),
            priority: vec![],
            bonus: bonus_of(data),
            cost: cost
                .parse()
                .map_err(|_| DataError::Invalid(format!("{label}: {cost_key} is '{cost}'")))?,
        },
        source: get("source").unwrap_or_default().to_string(),
        page: get("page").unwrap_or_default().to_string(),
        qualities: racial(data)
            .into_iter()
            .filter_map(|q| q.as_str().or_else(|| field(q, "$text")))
            .map(str::to_string)
            .collect(),
    })
}

fn field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn many(v: Option<&Value>) -> Vec<&Value> {
    match v {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
        None => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Filter, load_dir, xml_to_json};
    use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
    use std::path::Path;

    const LIMITS: &str = "<bodmin>1</bodmin><bodmax>6</bodmax><agimin>2</agimin><agimax>7</agimax>\
        <reamin>1</reamin><reamax>6</reamax><strmin>1</strmin><strmax>6</strmax>\
        <wilmin>1</wilmin><wilmax>6</wilmax><logmin>1</logmin><logmax>6</logmax>\
        <intmin>1</intmin><intmax>6</intmax><chamin>3</chamin><chamax>8</chamax>\
        <edgmin>1</edgmin><edgmax>6</edgmax>";

    #[test]
    fn metavariants_inherit_limits_but_not_cost() {
        let xml = format!(
            "<metatype><name>Elf</name><category>Metahuman</category><bp>30</bp>{LIMITS}\
             <metavariants><metavariant><name>Dryad</name><bp>45</bp><agimax>9</agimax>\
             <qualities><positive><quality>Glamour</quality></positive></qualities>\
             </metavariant></metavariants></metatype>"
        );
        let options = from_item("Elf", &xml_to_json(&xml).unwrap(), &[], Edition::SR4).unwrap();
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].limits.cost, 30);
        let dryad = &options[1];
        assert_eq!(dryad.limits.metavariant.as_deref(), Some("Dryad"));
        assert_eq!(dryad.limits.cost, 45);
        assert_eq!(dryad.limits.agility, (2, 9));
        assert_eq!(dryad.limits.charisma, (3, 8));
        assert_eq!(dryad.qualities, ["Glamour"]);
    }

    #[test]
    fn missing_limits_are_an_error() {
        let data = xml_to_json("<metatype><name>X</name><bp>0</bp></metatype>").unwrap();
        let err = from_item("X", &data, &[], Edition::SR4)
            .unwrap_err()
            .to_string();
        assert!(err.contains("bodmin"), "{err}");
    }

    #[test]
    #[ignore = "requires vendor data; run with: cargo test -- --ignored"]
    fn game_data_agrees_with_built_in_metatypes() {
        let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor");
        let editions: [(&str, Edition, &dyn CharacterRules, usize); 2] = [
            ("ChummerGenSR4/bin/data", Edition::SR4, &SR4Rules, 80),
            ("chummer5a/Chummer/data", Edition::SR5, &SR5Rules, 250),
        ];
        let mut different = Vec::new();
        for (dir, edition, rules, at_least) in editions {
            let catalog = load_dir(&vendor.join(dir), Filter::Everything).unwrap();
            let priorities: Vec<_> = catalog
                .items
                .iter()
                .filter(|i| i.kind == "priorities/priorities")
                .map(|i| i.data.clone())
                .collect();
            let options: Vec<_> = catalog
                .items
                .iter()
                .filter(|i| i.kind == "metatypes/metatypes")
                .flat_map(|i| from_item(&i.name, &i.data, &priorities, edition).unwrap())
                .collect();
            assert!(options.len() >= at_least, "{edition}: {}", options.len());
            for metatype in Metatype::CORE {
                let built_in = rules.racial_limits(&metatype).unwrap();
                let found = options
                    .iter()
                    .find(|o| o.limits.metatype == metatype && o.limits.metavariant.is_none())
                    .unwrap();
                // The built-in ones are only for characters saved without limits, and have none of
                // the bonuses.
                let mut limits = found.limits.clone();
                limits.bonus = None;
                if limits != built_in {
                    different.push(format!("data {limits:?}\n  built in {built_in:?}"));
                }
            }
            if edition == Edition::SR5 {
                let wakyambi = options
                    .iter()
                    .find(|o| {
                        o.limits.metatype == Metatype::Elf
                            && o.limits.metavariant.as_deref() == Some("Wakyambi")
                    })
                    .unwrap();
                let first = wakyambi.limits.priority[0];
                assert_eq!((first.special_points, first.karma), (8, 12));
            }
        }
        assert!(different.is_empty(), "{}", different.join("\n"));
    }
}
