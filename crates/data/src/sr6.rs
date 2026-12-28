//! SR6 entries of the catalogue, whose fields are described in `docs/parity/sr6-data.md`.

use std::collections::BTreeMap;

use personafix_core::{
    engine::{pools::SkillFacts, sr6::ATTRIBUTES, sr6_arts::data::rules, sr6_gear::data::rules_of},
    model::{
        attributes::{Metatype, PriorityGrant, RacialLimits},
        build::{BuildMethod, BuildSettings},
        character::CharacterDraft,
        edition::Edition,
        magic::MagicTradition,
        priority::PriorityLevel,
        qualities::{GRANTED, Quality, QualityType},
        said::{self, Said},
        sr6::{Sr6Priorities, Sr6Talent},
        sr6_methods::Sr6Method,
    },
    say,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    build::BuildPreset,
    catalog::is_offered,
    metatypes::MetatypeOption,
    sr6_arts::{self, Named},
    sr6_critters,
    sr6_levels::at_level,
    sr6_life::life_path,
    sr6_methods::point_buy,
};

const QUALITIES: &str = "qualities/qualities";
/// Each is one more thing to pick for the quality that its `optionOf` names.
const OPTIONS: &str = "qualities/options";
const METATYPES: &str = "metatypes/metatypes";
/// Offered when the book gives no highest level.
const LEVELS: i64 = 10;

/// Everything of a kind, also what is in books that aren't in use.
pub(crate) async fn load(pool: &SqlitePool, kind: &str) -> DataResult<Vec<Value>> {
    let mut all = rows(pool, kind).await?;
    if kind == QUALITIES {
        add_options(&mut all, &rows(pool, OPTIONS).await?)?;
    }
    Ok(all)
}

/// The same without those of books that aren't in use.
pub(crate) async fn offered(pool: &SqlitePool, kind: &str) -> DataResult<Vec<Value>> {
    let mut all = rows(pool, kind).await?;
    if kind == QUALITIES {
        let mut options = rows(pool, OPTIONS).await?;
        options.retain(is_offered);
        add_options(&mut all, &options)?;
    }
    all.retain(is_offered);
    Ok(all)
}

async fn rows(pool: &SqlitePool, kind: &str) -> DataResult<Vec<Value>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ? ORDER BY rowid",
    )
    .bind(kind)
    .fetch_all(pool)
    .await?;
    let read = |(json,): &(String,)| {
        serde_json::from_str(json).map_err(|e| DataError::Invalid(format!("{kind}: {e}")))
    };
    rows.iter().map(read).collect()
}

/// Books can add to what there is to pick for a quality of another one.
fn add_options(qualities: &mut [Value], options: &[Value]) -> DataResult<()> {
    for option in options {
        let of = qualities.iter_mut().find(|q| q["id"] == option["optionOf"]);
        let picks = of.and_then(|q| q.pointer_mut("/rules/pick/options")?.as_array_mut());
        let picks = picks.ok_or_else(|| wrong(option, "optionOf"))?;
        picks.push(option["name"].clone());
    }
    Ok(())
}

/// A quality that a character has, with all that there is to pick for it in any book.
pub(crate) async fn with_options(pool: &SqlitePool, mut quality: Value) -> DataResult<Value> {
    let mut options = rows(pool, OPTIONS).await?;
    options.retain(|o| o["optionOf"] == quality["id"]);
    add_options(std::slice::from_mut(&mut quality), &options)?;
    Ok(quality)
}

pub(crate) fn text<'a>(item: &'a Value, field: &str) -> &'a str {
    item[field].as_str().unwrap_or_default()
}

pub(crate) fn wrong(item: &Value, field: &str) -> DataError {
    let (name, value) = (text(item, "name"), &item[field]);
    DataError::Invalid(format!("{name}: {field} is {value}"))
}

/// A number, or text that is one.
pub(crate) fn number<T: TryFrom<i64>>(item: &Value, field: &str) -> DataResult<T> {
    let value = &item[field];
    let value = value.as_i64().or_else(|| value.as_str()?.parse().ok());
    let value = value.and_then(|v| T::try_from(v).ok());
    value.ok_or_else(|| wrong(item, field))
}

fn level(item: &Value, field: &str) -> DataResult<PriorityLevel> {
    serde_json::from_value(item[field].clone()).map_err(|_| wrong(item, field))
}

// -- Priorities --

fn traditions(name: &str) -> Option<Vec<MagicTradition>> {
    use MagicTradition::*;
    match name {
        "Full" => Some(vec![Magician]),
        "Aspected" => Some(vec![AspectedSorcery, AspectedConjuring, AspectedEnchanting]),
        "Mystic Adept" => Some(vec![MysticAdept]),
        "Adept" => Some(vec![Adept]),
        "Technomancer" => Some(vec![Technomancer]),
        "Mundane" => Some(vec![]),
        _ => None,
    }
}

pub(crate) fn talents(row: &Value) -> DataResult<Vec<Sr6Talent>> {
    let options = row["talentOptions"].as_array();
    let mut talents = vec![];
    for option in options.ok_or_else(|| wrong(row, "talentOptions"))? {
        for tradition in traditions(text(option, "name")).ok_or_else(|| wrong(option, "name"))? {
            let rating = number(option, "rating")?;
            talents.push(Sr6Talent { tradition, rating });
        }
    }
    Ok(talents)
}

/// The ways to build a character, with priorities first. Empty: the books' tables aren't in the
/// game data.
pub async fn presets(pool: &SqlitePool) -> DataResult<Vec<BuildPreset>> {
    let rows = load(pool, "priorities/priorities").await?;
    let mut table = Sr6Priorities::default();
    let mut resources = BTreeMap::new();
    for row in &rows {
        let level = level(row, "value")?;
        match text(row, "category") {
            "Heritage" => {}
            "Attributes" => {
                let points = number(row, "attributePoints")?;
                table.attribute_points.insert(level, points);
            }
            "Skills" => {
                table
                    .skill_points
                    .insert(level, number(row, "skillPoints")?);
            }
            "Talent" => {
                table.talents.insert(level, talents(row)?);
            }
            "Resources" => {
                resources.insert(level, number(row, "nuyen")?);
            }
            _ => return Err(wrong(row, "category")),
        }
    }
    let columns = [
        table.attribute_points.len(),
        table.skill_points.len(),
        table.talents.len(),
        resources.len(),
    ];
    if columns.iter().all(|c| *c == 0) {
        return Ok(vec![]);
    }
    if columns.iter().any(|c| *c != PriorityLevel::ALL.len()) {
        let problem = "the SR6 priority table has gaps".to_string();
        return Err(DataError::Invalid(problem));
    }
    let settings = BuildSettings {
        name: "Priority".to_string(),
        resources,
        sr6: Some(table),
        ..BuildSettings::standard(Edition::SR6)
    };
    let mut all = vec![settings];
    for item in &offered(pool, "creation/methods").await? {
        all.extend(method(item, &all[0])?);
    }
    let usual = all.clone();
    for item in &offered(pool, "creation/levels").await? {
        all.extend(at_level(item, &usual)?);
    }
    let preset = |settings| BuildPreset {
        settings,
        ignored: vec![],
    };
    Ok(all.into_iter().map(preset).collect())
}

/// None: this game data doesn't have what the app needs for it yet.
fn method(item: &Value, priority: &BuildSettings) -> DataResult<Option<BuildSettings>> {
    let name = text(item, "name").to_string();
    if let Some(values) = item.get("pointsByPriority") {
        for level in PriorityLevel::ALL {
            if values[format!("{level:?}")] != level.value() {
                return Err(wrong(item, "pointsByPriority"));
            }
        }
        return Ok(Some(BuildSettings {
            name,
            method: BuildMethod::SumToTen,
            sum_to_ten: number(item, "points")?,
            ..priority.clone()
        }));
    }
    if item.get("talentOptions").is_none() {
        return Ok(None);
    }
    let (method, rules, points) = match item.get("lifePath") {
        Some(_) => {
            let rules = Sr6Method::LifePath(life_path(item)?);
            (BuildMethod::LifeModules, rules, priority.points)
        }
        None => {
            let rules = Sr6Method::PointBuy(point_buy(item)?);
            let points = number(item, "customizationKarma")?;
            (BuildMethod::PointBuy, rules, points)
        }
    };
    Ok(Some(BuildSettings {
        name,
        method,
        points,
        priority_array: vec![],
        resources: BTreeMap::new(),
        sr6: None,
        sr6_method: Some(rules),
        ..priority.clone()
    }))
}

// -- Metatypes --

/// Core metatypes are listed under each letter; the others have a number for each letter.
fn grants(item: &Value, heritage: &[Value], karma: i32) -> DataResult<Vec<PriorityGrant>> {
    let own = item["adjustmentPoints"].as_object();
    let mut grants = vec![];
    for row in heritage {
        let level = level(row, "value")?;
        let points = match own {
            Some(own) => {
                let points = own.get(text(row, "value")).cloned().unwrap_or(Value::Null);
                match points.is_null() {
                    true => None,
                    false => Some(number(
                        &json!({"name": item["name"], "points": points}),
                        "points",
                    )?),
                }
            }
            None => {
                let names = row["metatypeNames"].as_array();
                let names = names.ok_or_else(|| wrong(row, "metatypeNames"))?;
                let listed = names.contains(&item["name"]);
                listed
                    .then(|| number(row, "adjustmentPoints"))
                    .transpose()?
            }
        };
        grants.extend(points.map(|special_points| PriorityGrant {
            level,
            special_points,
            karma,
        }));
    }
    Ok(grants)
}

fn range(item: &Value, code: &str) -> DataResult<(u8, u8)> {
    let range = &item["attributes"][code];
    let bound = |field| number(range, field).map_err(|_| wrong(item, "attributes"));
    Ok((bound("min")?, bound("max")?))
}

/// What a level of the species' own traits adds to a limit. They are printed for its variation
/// with the most levels.
fn per_level(item: &Value, qualities: &[Value], code: &str) -> i64 {
    if item["attributesAdjusted"] != true {
        return 0;
    }
    let racial = item["racialQualities"].as_array().into_iter().flatten();
    let own = racial.filter_map(|r| qualities.iter().find(|q| q["id"] == r["qualityId"]));
    let own = own.filter(|q| q["perLevel"] == true);
    let maxima = own.filter_map(|q| q["effects"]["maxima"].as_object());
    let raised = maxima
        .flatten()
        .filter(|(field, _)| field.starts_with(code));
    raised.filter_map(|(_, more)| more.as_i64()).sum()
}

/// One for each price: some metavariants come in several variations.
fn options(
    item: &Value,
    heritage: &[Value],
    qualities: &[Value],
) -> DataResult<Vec<MetatypeOption>> {
    let name = text(item, "name");
    let of = item["metatypeOf"].as_str();
    let prices = match item["karmaByOption"].as_array() {
        Some(all) => {
            let price = |p: &Value| number(&json!({"name": name, "karma": p}), "karma");
            all.iter().map(price).collect::<DataResult<Vec<i32>>>()?
        }
        None => vec![number(item, "karma")?],
    };
    let several = prices.len() > 1;
    let racial = item["racialQualities"].as_array().into_iter().flatten();
    let racial: Vec<String> = racial.map(|q| text(q, "text").to_string()).collect();
    let variations = prices.len();
    let option = |(at, karma): (usize, i32)| {
        let less = variations - 1 - at;
        let range = |item: &Value, code: &str| -> DataResult<(u8, u8)> {
            let (least, most) = range(item, code)?;
            let own = per_level(item, qualities, code).saturating_mul(less as i64);
            let most = i64::from(most).saturating_sub(own).clamp(1, 255);
            Ok((least, most as u8))
        };
        let label = match several {
            true => format!("{name} ({karma} karma)"),
            false => name.to_string(),
        };

        Ok(MetatypeOption {
            limits: RacialLimits {
                most_initiative: None,
                animal: None,
                metatype: Metatype::from(of.unwrap_or(&label)),
                metavariant: of.map(|_| label.clone()),
                edition: Edition::SR6,
                body: range(item, "bod")?,
                agility: range(item, "agi")?,
                reaction: range(item, "rea")?,
                strength: range(item, "str")?,
                willpower: range(item, "wil")?,
                logic: range(item, "log")?,
                intuition: range(item, "int")?,
                charisma: range(item, "cha")?,
                edge: range(item, "edg")?,
                category: text(item, "category").to_string(),
                cost: karma,
                priority: grants(item, heritage, karma)?,
                // Metasapients have a range for Magic too.
                bonus: match item["attributes"].get("mag") {
                    Some(_) => Some(json!({"magic": range(item, "mag")?})),
                    None => None,
                },
                critter: None,
                depth: None,
            },
            source: text(item, "source").to_string(),
            page: text(item, "page").to_string(),
            qualities: racial.clone(),
        })
    };
    prices.into_iter().enumerate().map(option).collect()
}

/// Every metatype and metavariant that can be chosen.
pub async fn metatypes(pool: &SqlitePool) -> DataResult<Vec<MetatypeOption>> {
    let mut heritage = load(pool, "priorities/priorities").await?;
    heritage.retain(|p| p["category"] == "Heritage");
    let items = offered(pool, METATYPES).await?;
    let qualities = load(pool, QUALITIES).await?;
    let offered = items.iter().filter(|i| i["notInBook"] != true);
    let mut all = vec![];
    for item in offered {
        all.extend(options(item, &heritage, &qualities)?);
    }
    Ok(all)
}

// -- Skills --

pub async fn skills(pool: &SqlitePool) -> DataResult<Vec<SkillFacts>> {
    let items = load(pool, "skills/skills").await?;
    let offered = items.iter().filter(|i| i["notInBook"] != true);
    let fact = |item: &Value| {
        let untrained = item["untrained"].as_bool();
        let suggested = item["specializations"].as_array().into_iter().flatten();
        let suggested = suggested.filter_map(Value::as_str).map(str::to_string);
        Ok(SkillFacts {
            name: text(item, "name").to_string(),
            attribute: text(item, "attribute").to_string(),
            category: text(item, "category").to_string(),
            defaults: untrained.ok_or_else(|| wrong(item, "untrained"))?,
            // Core p. 95: each weapon is a specialization.
            exotic: text(item, "name").starts_with("Exotic"),
            specializations: suggested.collect(),
            ..Default::default()
        })
    };
    offered.map(fact).collect()
}

// -- Qualities --

/// A quality to choose, with what still has to be decided about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityOffer {
    /// Without its cost and level, which come from the price chosen.
    pub quality: Quality,
    pub prices: Vec<QualityPrice>,
    pub ask: Option<Ask>,
    /// Of the Infected: one of these powers is free.
    #[serde(default)]
    pub powers: Vec<Named>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QualityPrice {
    /// Empty if there is only one.
    pub label: String,
    pub karma: i32,
    pub level: u8,
}

/// What the player has to name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub what: String,
    /// Empty: anything.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct QualityList {
    pub offers: Vec<QualityOffer>,
    pub unavailable: Vec<Unavailable>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unavailable {
    pub name: String,
    pub reason: Said,
}

/// "Fear (Animal)" is a quality called "Fear" for which an animal has to be named.
pub(crate) fn split_name(printed: &str) -> (String, Option<String>) {
    let Some((before, rest)) = printed.split_once('(') else {
        return (printed.to_string(), None);
    };
    let Some((inside, after)) = rest.split_once(')') else {
        return (printed.to_string(), None);
    };
    let name = format!("{} {}", before.trim(), after.trim());
    // "Fear (Animal, Severity)": the price says how severe it is.
    let what = inside.split(',').next().unwrap_or(inside).trim();
    (name.trim().to_string(), Some(what.to_string()))
}

pub(crate) fn quality(item: &Value) -> Quality {
    let printed = text(item, "name");
    let name = match item["rules"]["variant"] == true {
        true => printed.to_string(),
        false => split_name(printed).0,
    };
    Quality {
        id: text(item, "id").to_string(),
        name,
        quality_type: match text(item, "category") {
            "Negative" => QualityType::Negative,
            _ => QualityType::Positive,
        },
        source: text(item, "source").to_string(),
        page: text(item, "page").to_string(),
        data: Some(item.clone()),
        ..Default::default()
    }
}

/// Prices of a quality whose cost depends on what it is about and how severe it is.
fn combined_prices(item: &Value) -> DataResult<Vec<QualityPrice>> {
    let most: i32 = number(item, "karmaTo")?;
    let modifiers = |field: &str| -> DataResult<Vec<(String, i32)>> {
        let all = item[field].as_object().ok_or_else(|| wrong(item, field))?;
        let all = all.iter().map(|(label, value)| {
            let value = value.as_i64().ok_or_else(|| wrong(item, field))?;
            Ok((label.clone(), value as i32))
        });
        all.collect()
    };
    let severities = modifiers("severityKarmaModifier")?;
    let mut prices = vec![];
    for (allergen, less) in modifiers("allergenKarmaModifier")? {
        for (severity, more) in &severities {
            prices.push(QualityPrice {
                label: format!("{allergen}, {severity}"),
                karma: most + less + more,
                level: 0,
            });
        }
    }
    prices.sort_by_key(|p| p.karma);
    Ok(prices)
}

/// None: the book gives no fixed price.
pub(crate) fn prices(item: &Value) -> DataResult<Option<Vec<QualityPrice>>> {
    if item.get("severityKarmaModifier").is_some() {
        return combined_prices(item).map(Some);
    }
    // The corrections can list prices for each way to have it.
    if let Some(all) = item.get("prices") {
        let price = |p: &Value| {
            Ok(QualityPrice {
                label: text(p, "label").to_string(),
                karma: number(p, "karma")?,
                level: 0,
            })
        };
        let all = all.as_array().ok_or_else(|| wrong(item, "prices"))?;
        return all.iter().map(price).collect::<DataResult<_>>().map(Some);
    }
    if item.get("karma").is_none() || item.get("karmaVaries").is_some() {
        return Ok(None);
    }
    let karma: i32 = number(item, "karma")?;
    if item["perLevel"] == true {
        let bound = |field: &str, usual| match item.get(field) {
            Some(_) => number(item, field),
            None => Ok(usual),
        };
        let levels = bound("minLevel", 1)?..=bound("maxLevel", LEVELS)?;
        let price = |level: i64| QualityPrice {
            label: format!("level {level}"),
            karma: karma * level as i32,
            level: level as u8,
        };
        return Ok(Some(levels.map(price).collect()));
    }
    Ok(Some(vec![QualityPrice {
        karma,
        ..Default::default()
    }]))
}

/// What can be chosen, and what can't with the reason.
pub async fn qualities(pool: &SqlitePool) -> DataResult<QualityList> {
    let skills = skills(pool).await?.into_iter().map(|s| s.name);
    let skills: Vec<String> = skills.collect();
    let attributes: Vec<String> = ATTRIBUTES.iter().map(|a| a.2.to_string()).collect();
    let mut list = QualityList::default();
    for item in &offered(pool, QUALITIES).await? {
        if item["notInBook"] == true || item["isGroup"] == true {
            continue;
        }
        let place = say!(
            "{source} p. {page}",
            source = text(item, "source"),
            page = text(item, "page")
        );
        let quality = quality(item);
        let missing = sr6_arts::unavailable(&quality)?;
        let own = rules(&quality)?;
        let prices = match missing {
            // The rest of an infection's price depends on the character.
            None if own.infection.is_some() => Some(vec![QualityPrice {
                karma: number(item, "karma")?,
                ..Default::default()
            }]),
            None if own.pays_later => Some(vec![QualityPrice::default()]),
            None => prices(item)?,
            Some(_) => None,
        };
        let Some(prices) = prices else {
            let reason =
                missing.unwrap_or_else(|| say!("it has no fixed price, see {place}", place));
            list.unavailable.push(Unavailable {
                name: text(item, "name").to_string(),
                reason,
            });
            continue;
        };
        let said = rules_of(item, text(item, "name"))?;
        let usual = |what: &str| match what.to_lowercase().as_str() {
            "skill" => skills.clone(),
            "attribute" => attributes.clone(),
            _ => own.answers.clone(),
        };
        let ask = match said.pick {
            Some(pick) => Some(Ask {
                options: match pick.options.is_empty() {
                    true => usual(&pick.what),
                    false => pick.options,
                },
                what: pick.what,
            }),
            None => sr6_arts::asked(item)?
                .filter(|_| !said.variant)
                .map(|what| Ask {
                    options: usual(&what),
                    what,
                }),
        };
        list.offers.push(QualityOffer {
            powers: sr6_arts::free_powers(pool, &quality).await?,
            quality,
            prices,
            ask,
        });
    }
    list.offers.extend(sr6_arts::collectives(pool).await?);
    list.offers.extend(sr6_arts::powers(pool).await?);
    list.offers
        .sort_by(|a, b| a.quality.name.cmp(&b.quality.name));
    Ok(list)
}

// -- What comes with a metatype --

/// "Iron, Mild" as what it is about and which kind of the quality it is.
fn with_kind(entry: &Value, detail: &str) -> (String, String) {
    let states = entry.pointer("/play/states").and_then(Value::as_array);
    let knows = |kind: &str| states.is_some_and(|all| all.iter().any(|s| s["option"] == kind));
    match detail.rsplit_once(", ") {
        // One printing has another word for it.
        Some((about, "Medium")) if knows("Moderate") => (about.into(), "Moderate".into()),
        Some((about, kind)) if knows(kind) => (about.into(), kind.into()),
        _ => (detail.to_string(), String::new()),
    }
}

/// "10/20/+4", or as another metatype.
fn is_pace(detail: &str) -> bool {
    detail.starts_with(|c: char| c.is_ascii_digit()) || detail.starts_with("as ")
}

/// "Kick: DV 3S, 10/—/—/—/—" as a weapon.
fn natural_weapon(item: &Value, printed: &str) -> Option<Value> {
    let (name, rest) = printed.split_once(": DV ")?;
    let (damage, ratings) = rest.split_once(", ")?;
    let kind = damage.chars().last().filter(|c| matches!(c, 'P' | 'S'))?;
    let value: i32 = damage.trim_end_matches(kind).parse().ok()?;
    let ratings = ratings.split('/').map(|r| match r {
        "—" => Some(Value::Null),
        r => Some(r.parse::<i32>().ok()?.into()),
    });
    let ratings = ratings.collect::<Option<Vec<Value>>>()?;
    (ratings.len() == 5).then(|| {
        json!({
            "name": name, "category": "Close Combat", "damageValue": value,
            "damageType": kind.to_string(), "attackRatings": ratings,
            "source": text(item, "source"), "page": text(item, "page"),
            "rules": {"skill": "Close Combat", "specialization": "Unarmed Combat"},
        })
    })
}

/// Gives the draft the qualities of its metatype instead of those it had from one. Returns notes
/// for the player.
pub async fn settle(pool: &SqlitePool, draft: &mut CharacterDraft) -> DataResult<Vec<Said>> {
    let start = format!("{GRANTED}metatype:");
    let own = std::mem::take(&mut draft.qualities).into_iter();
    let own: Vec<Quality> = own.filter(|q| !q.id.starts_with(&start)).collect();
    let mut notes = vec![];
    let limits = draft.racial_limits.as_ref();
    let variant = limits.and_then(|l| l.metavariant.as_deref());
    let name = variant.unwrap_or(draft.metatype.name());
    let items = load(pool, METATYPES).await?;
    // A variation's label has its price added.
    let plain = name.split(" (").next().unwrap_or(name);
    let critter = match limits.and_then(|l| l.critter.as_ref()) {
        Some(critter) => sr6_critters::entry(pool, critter).await?,
        None => None,
    };
    let named = |name: &str| items.iter().find(|i| i["name"] == name);
    let item = critter
        .as_ref()
        .or_else(|| named(name))
        .or_else(|| named(plain));
    let Some(item) = item else {
        draft.qualities = own;
        return Ok(vec![say!(
            "{name}: the game data doesn't have it",
            name = said::name(METATYPES, name)
        )]);
    };
    let place = say!(
        "{source} p. {page}",
        source = text(item, "source"),
        page = text(item, "page")
    );
    if item["attributesAdjusted"] == true {
        notes.push(say!(
            "{name}: the limits are printed for its largest variation; less is worked out, see {place}",
            name = said::name(METATYPES, name),
            place
        ));
    }
    let powers = load(pool, "critterpowers/powers").await?;
    let qualities = load(pool, QUALITIES).await?;
    let cost = limits.map(|l| i64::from(l.cost));
    let prices = item["karmaByOption"].as_array().into_iter().flatten();
    let variation = prices.map(Value::as_i64).position(|p| p == cost);
    let variation = u8::try_from(variation.unwrap_or(0)).unwrap_or(0);
    let racial = item["racialQualities"].as_array().into_iter().flatten();
    for (i, racial) in racial.enumerate() {
        let find = |all: &[Value], field: &str| {
            let id = racial.get(field)?;
            all.iter().find(|e| e["id"] == *id).cloned()
        };
        let entry = find(&qualities, "qualityId");
        // A pace isn't the power to change someone's.
        let detail = text(racial, "detail");
        let pace = text(racial, "name") == "Movement" && is_pace(detail);
        let entry = entry.or_else(|| find(&powers, "powerId")).filter(|_| !pace);
        let mut entry = entry.unwrap_or_else(|| {
            // The book names it, but describes it nowhere the app knows of.
            json!({
                "name": text(racial, "name"), "effectInProse": true,
                "source": text(item, "source"), "page": text(item, "page"),
            })
        });
        for field in ["play", "tests", "weapon", "rules"] {
            if let Some(own) = racial.get(field) {
                entry[field] = own.clone();
            }
        }
        if pace {
            entry["play"] = json!({"lines": [{"at": ["Movement"], "text": detail}]});
        }
        if racial["name"] == "Natural Weapon" && detail.contains(": DV") {
            let weapon = natural_weapon(item, detail);
            entry["weapon"] = weapon.ok_or_else(|| wrong(racial, "detail"))?;
        }
        let level = match racial.get("level") {
            Some(_) => number(racial, "level")?,
            // Without a number, one that has levels is meant at its first.
            None if entry["perLevel"] != true => 0,
            None => variation + 1,
        };
        // Such as "1, or 2": the variation says which.
        let detail = match entry["perLevel"] == true && item["karmaByOption"].is_array() {
            true => "",
            false => text(racial, "detail"),
        };
        let (choice, option) = match text(racial, "option") {
            "" => with_kind(&entry, detail),
            option => (detail.to_string(), option.to_string()),
        };
        draft.qualities.push(Quality {
            id: format!("{start}{i}"),
            level,
            choice,
            option,
            free: true,
            ..quality(&entry)
        });
    }
    draft.qualities.extend(own);
    let metatype = draft.metatype.name();
    let talent = draft.magic_tradition;
    notes.extend(sr6_arts::settle(pool, &mut draft.qualities, metatype, talent).await?);
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use personafix_core::engine::sr6_traits;

    use super::*;
    use crate::{catalog, sr6_refresh::refresh};

    /// Invented entries with invented numbers.
    async fn game() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        let mut items = vec![];
        for (value, n) in [("A", 5), ("B", 4), ("C", 3), ("D", 2), ("E", 1)] {
            let row = |category: &str, more: Value| {
                let mut row = json!({"name": format!("{value} {category}"), "value": value, "category": category});
                row.as_object_mut()
                    .unwrap()
                    .extend(more.as_object().unwrap().clone());
                ("priorities/priorities", row)
            };
            let core: &[&str] = if n < 4 { &["Mole"] } else { &[] };
            items.push(row(
                "Heritage",
                json!({"adjustmentPoints": n * 11, "metatypeNames": core}),
            ));
            items.push(row("Attributes", json!({"attributePoints": n * 7})));
            items.push(row("Skills", json!({"skillPoints": n * 13})));
            items.push(row("Resources", json!({"nuyen": n * 111})));
            let talents = match n {
                1 => json!([{"name": "Mundane"}]),
                _ => json!([
                    {"name": "Full", "attribute": "MAG", "rating": n},
                    {"name": "Aspected", "attribute": "MAG", "rating": n + 1},
                ]),
            };
            items.push(row("Talent", json!({"talentOptions": talents})));
        }
        let mut attributes = json!({});
        for code in [
            "bod", "agi", "rea", "str", "wil", "log", "int", "cha", "edg",
        ] {
            attributes[code] = json!({"min": 1, "max": 6});
        }
        attributes["bod"]["max"] = json!(9);
        let mole = json!({
            "name": "Mole", "category": "Metahuman", "source": "XX", "page": "3", "karma": "0",
            "attributes": attributes,
            "racialQualities": [
                {"text": "Tough Fur 2", "name": "Tough Fur", "level": 2, "qualityId": "fur"},
                {"text": "Dig", "name": "Dig", "powerId": "dig"},
                {"text": "Squint (Sun)", "name": "Squint", "detail": "Sun", "unresolved": true},
            ],
        });
        let mut star = mole.clone();
        for (field, value) in [
            ("name", json!("Starnose")),
            ("metatypeOf", json!("Mole")),
            ("karma", json!("3")),
            ("karmaByOption", json!([3, 7])),
            ("attributesAdjusted", json!(true)),
            (
                "adjustmentPoints",
                json!({"A": 9, "B": null, "C": 2, "D": null, "E": null}),
            ),
        ] {
            star[field] = value;
        }
        items.extend([(METATYPES, mole), (METATYPES, star)]);
        items.push(("critterpowers/powers", json!({"id": "dig", "name": "Dig"})));
        items.push(("skills/skills", json!({"name": "Burrow", "attribute": "STR", "untrained": true, "specializations": ["Clay"]})));
        items.push((
            "skills/skills",
            json!({"name": "Exotic Paws", "attribute": "AGI", "untrained": false}),
        ));
        for q in [
            json!({"id": "fur", "name": "Tough Fur", "category": "Positive", "karma": "3", "perLevel": true, "minLevel": 1, "maxLevel": 4, "effectInProse": true}),
            json!({"id": "nose", "name": "Good Nose (Skill)", "category": "Positive", "karma": "9"}),
            json!({"id": "fear", "name": "Fear (Animal, Severity)", "category": "Negative", "karmaFrom": -1, "karmaTo": -9,
                "allergenKarmaModifier": {"Owl": 0, "Cat": 4}, "severityKarmaModifier": {"Bad": 0, "Mild": 3}}),
            json!({"id": "odd", "name": "Odd", "category": "Positive", "karmaMissing": true, "source": "XX", "page": "8"}),
            json!({"id": "horns", "name": "Horns", "category": "Positive", "karma": "2", "metagenic": true}),
            json!({"id": "fork", "name": "Fork", "category": "Positive", "karma": "2", "notInBook": true}),
        ] {
            items.push((QUALITIES, q));
        }
        for (i, (kind, data)) in items.into_iter().enumerate() {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '', ?)",
            )
            .bind(kind)
            .bind(i.to_string())
            .bind(text(&data, "name"))
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        pool
    }

    #[tokio::test]
    async fn reads_the_priority_table() {
        let presets = crate::build::presets(&game().await, Edition::SR6).await;
        let settings = presets.unwrap().remove(0).settings;
        let table = settings.sr6.unwrap();
        assert_eq!(table.attribute_points[&PriorityLevel::B], 28);
        assert_eq!(table.skill_points[&PriorityLevel::E], 13);
        assert_eq!(settings.resources[&PriorityLevel::A], 555);
        let talent = |t| table.talent(PriorityLevel::C, t);
        assert_eq!(talent(MagicTradition::Magician), Some(3));
        assert_eq!(talent(MagicTradition::AspectedConjuring), Some(4));
        assert_eq!(talent(MagicTradition::Adept), None);
        assert!(table.talents[&PriorityLevel::E].is_empty());
    }

    #[tokio::test]
    async fn other_methods_change_what_differs_from_priorities() {
        let priority = presets(&game().await).await.unwrap().remove(0).settings;
        let values = json!({"A": 4, "B": 3, "C": 2, "D": 1, "E": 0});
        let mut item = json!({"name": "Sums", "points": 7, "pointsByPriority": values});
        let sums = method(&item, &priority).unwrap().unwrap();
        assert_eq!((sums.method, sums.sum_to_ten), (BuildMethod::SumToTen, 7));
        assert_eq!(sums.sr6, priority.sr6);
        item["pointsByPriority"]["B"] = json!(5);
        assert!(method(&item, &priority).is_err());
        let broken = json!({"name": "Lives", "lifePath": {"modules": 3}, "talentOptions": []});
        assert!(method(&broken, &priority).is_err());
        // Read from the book, but without what a correction adds.
        let old = json!({"name": "Barter", "characterPoints": 7});
        assert_eq!(method(&old, &priority).unwrap(), None);
    }

    #[tokio::test]
    async fn without_the_books_there_is_no_way_to_build() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        let presets = crate::build::presets(&pool, Edition::SR6).await.unwrap();
        assert!(presets.is_empty());
    }

    #[tokio::test]
    async fn metatypes_know_their_priorities() {
        let game = game().await;
        let all = crate::metatypes::list(&game, Edition::SR6);
        let all = all.await.unwrap();
        let points = |i: usize| {
            let grants = all[i].limits.priority.iter();
            let grants = grants.map(|g| (g.level, g.special_points, g.karma));
            grants.collect::<Vec<_>>()
        };
        use PriorityLevel::{A, C, D, E};
        assert_eq!(points(0), [(C, 33, 0), (D, 22, 0), (E, 11, 0)]);
        assert_eq!(all[0].limits.body, (1, 9));
        assert_eq!(all.len(), 3);
        assert_eq!(points(1), [(A, 9, 3), (C, 2, 3)]);
        assert_eq!(points(2), [(A, 9, 7), (C, 2, 7)]);
        assert_eq!(all[2].limits.metatype, Metatype::from("Mole"));
        let name = all[2].limits.metavariant.as_deref();
        assert_eq!(name, Some("Starnose (7 karma)"));
    }

    #[tokio::test]
    async fn skills_say_if_they_work_untrained() {
        let game = game().await;
        let all = crate::skills::facts(&game, Edition::SR6);
        let all = all.await.unwrap();
        assert!(all[0].defaults && !all[0].exotic);
        assert!(!all[1].defaults && all[1].exotic);
        assert_eq!(all[0].specializations, ["Clay"]);
    }

    #[tokio::test]
    async fn qualities_list_every_price() {
        let list = qualities(&game().await).await.unwrap();
        let find = |name: &str| list.offers.iter().find(|o| o.quality.name == name).unwrap();
        let karma = |name: &str| {
            find(name)
                .prices
                .iter()
                .map(|p| p.karma)
                .collect::<Vec<_>>()
        };
        assert_eq!(karma("Tough Fur"), [3, 6, 9, 12]);
        assert_eq!(karma("Fear"), [-9, -6, -5, -2]);
        assert_eq!(find("Fear").ask.as_ref().unwrap().what, "Animal");
        let ask = find("Good Nose").ask.as_ref().unwrap();
        assert_eq!(ask.options, ["Burrow", "Exotic Paws"]);
        let missing: Vec<_> = list.unavailable.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(missing, ["Odd"]);
        assert!(list.unavailable[0].reason.contains("XX p. 8"));
        assert_eq!(list.offers.len(), 4);
    }

    #[tokio::test]
    async fn the_corrections_say_what_to_pick_and_pay() {
        let game = game().await;
        let entry = |id: &str, name: &str, more: Value| {
            let mut entry = json!({"id": id, "name": name, "category": "Positive",
                "source": "XX", "page": "4", "karma": "7"});
            let more = more.as_object().unwrap().clone();
            entry.as_object_mut().unwrap().extend(more);
            entry
        };
        for data in [
            entry("a", "Tunnel (Wet)", json!({"rules": {"variant": true}})),
            entry(
                "b",
                "Fond of",
                json!({"rules": {"pick": {"what": "food", "options": ["Worms", "Roots"]}}}),
            ),
            entry(
                "c",
                "Best",
                json!({"rules": {"pick": {"what": "attribute"}}}),
            ),
            entry(
                "d",
                "Spines",
                json!({"prices": [{"label": "soft", "karma": 2}, {"label": "hard", "karma": 9}]}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', 'qualities/qualities', ?, ?, '', '', '', ?)",
            )
            .bind(data["id"].as_str())
            .bind(data["name"].as_str())
            .bind(data.to_string())
            .execute(&game)
            .await
            .unwrap();
        }
        let list = qualities(&game).await.unwrap();
        let find = |name: &str| list.offers.iter().find(|o| o.quality.name == name).unwrap();
        assert_eq!(find("Tunnel (Wet)").ask, None);
        let food = find("Fond of").ask.clone().unwrap();
        assert_eq!((food.what.as_str(), food.options.len()), ("food", 2));
        assert_eq!(find("Best").ask.as_ref().unwrap().options.len(), 8);
        let prices = &find("Spines").prices;
        assert_eq!((prices[1].label.as_str(), prices[1].karma), ("hard", 9));
    }

    #[tokio::test]
    async fn a_book_can_add_to_what_there_is_to_pick() {
        let game = game().await;
        let add = async |kind: &str, data: Value| {
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', ?, ?, ?, '', '', '', ?)",
            )
            .bind(kind)
            .bind(data["id"].as_str())
            .bind(data["name"].as_str())
            .bind(data.to_string())
            .execute(&game)
            .await
            .unwrap();
        };
        let picks = json!({"pick": {"what": "food", "options": ["Worms"]}});
        let fond = json!({"id": "f", "name": "Fond of", "category": "Positive", "source": "XX",
            "page": "4", "karma": "7", "rules": picks});
        add("qualities/qualities", fond).await;
        let leaves = json!({"id": "l", "name": "Leaves", "source": "YY", "optionOf": "f"});
        add("qualities/options", leaves).await;
        // Of a book that isn't in use.
        let mud = json!({"id": "m", "name": "Mud", "source": "ZZ", "optionOf": "f",
            catalog::UNSELECTED: true});
        add("qualities/options", mud).await;

        let mut list = qualities(&game).await.unwrap();
        let at = |o: &QualityOffer| o.quality.name == "Fond of";
        let mut fond = list.offers.remove(list.offers.iter().position(at).unwrap());
        assert_eq!(fond.ask.unwrap().options, ["Worms", "Leaves"]);
        // The character's own copy knows of it as well.
        fond.quality.choice = "Leaves".to_string();
        assert!(sr6_traits::picks(std::slice::from_ref(&fond.quality)).is_empty());
        fond.quality.choice = "Mud".to_string();
        assert_eq!(
            sr6_traits::picks(std::slice::from_ref(&fond.quality)).len(),
            1
        );

        // Reopening the character doesn't lose it, not even when its book is no longer in use.
        for choice in ["Leaves", "Mud"] {
            let mut own = [fond.quality.clone()];
            own[0].choice = choice.to_string();
            own[0].data.as_mut().unwrap()["rules"]["pick"]["options"] = json!(["Worms"]);
            assert!(refresh(&game, &mut [], &mut own).await.unwrap());
            assert!(sr6_traits::picks(&own).is_empty(), "{choice}");
            assert!(!refresh(&game, &mut [], &mut own).await.unwrap());
        }

        let lost = json!({"id": "n", "name": "Lost", "source": "YY", "optionOf": "nobody"});
        add("qualities/options", lost).await;
        let error = qualities(&game).await.unwrap_err().to_string();
        assert!(error.contains("Lost"), "{error}");
    }

    #[tokio::test]
    async fn a_metatype_brings_its_qualities() {
        let game = game().await;
        let options = metatypes(&game).await.unwrap();
        let mut draft: CharacterDraft = serde_json::from_value(json!({
            "name": "", "edition": "SR6", "metatype": "Mole",
            "attributes": {"body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1,
                "logic": 1, "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
                "magic": null, "resonance": null},
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": null,
            "creation_points_spent": 0, "nuyen_spent": 0,
        }))
        .unwrap();
        draft.racial_limits = Some(options[0].limits.clone());
        draft.qualities.push(Quality {
            id: "own".to_string(),
            ..Default::default()
        });
        assert!(settle(&game, &mut draft).await.unwrap().is_empty());
        let labels =
            |d: &CharacterDraft| d.qualities.iter().map(Quality::label).collect::<Vec<_>>();
        let expected = ["Tough Fur (2)", "Dig", "Squint (Sun)", ""];
        assert_eq!(labels(&draft), expected);
        assert!(draft.qualities[..3].iter().all(|q| q.free));
        // Again, for a metavariant: nothing doubles.
        draft.racial_limits = Some(options[2].limits.clone());
        let notes = settle(&game, &mut draft).await.unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(labels(&draft), expected);
    }

    #[test]
    fn which_kind_of_a_quality_it_is_comes_after_what_it_is_about() {
        let entry = json!({"play": {"states": [{"option": "Loud"}, {"option": "Moderate"}]}});
        let read = |detail| with_kind(&entry, detail);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(read("Tin, Loud"), pair("Tin", "Loud"));
        assert_eq!(read("Tin, Medium"), pair("Tin", "Moderate"));
        assert_eq!(read("Tin, Zinc"), pair("Tin, Zinc", ""));
        assert_eq!(read("Tin"), pair("Tin", ""));
    }

    #[test]
    fn a_natural_weapon_is_read() {
        let read = |printed| natural_weapon(&json!({}), printed);
        let nose = read("Nose: DV 12S, 17/—/—/—/—").unwrap();
        assert_eq!(
            (&nose["damageValue"], &nose["damageType"]),
            (&json!(12), &json!("S"))
        );
        assert_eq!(nose["attackRatings"], json!([17, null, null, null, null]));
        for odd in [
            "Nose",
            "Nose: DV 12, 17/—",
            "Nose: DV XS, 1/2/3/4/5",
            "Nose: DV 1S, 1/2",
        ] {
            assert_eq!(read(odd), None);
        }
        assert!(is_pace("1/2/+3") && is_pace("as Mole") && !is_pace("Self"));
    }

    /// The limits are printed for the variation with the most levels.
    #[test]
    fn a_smaller_variation_has_smaller_limits() {
        let mut attributes = json!({});
        for code in [
            "bod", "agi", "rea", "str", "wil", "log", "int", "cha", "edg",
        ] {
            attributes[code] = json!({"min": 1, "max": 8});
        }
        let tails = json!({"id": "tails", "perLevel": true, "effects": {"maxima": {"body": 1}}});
        let newt = json!({"name": "Newt", "metatypeOf": "Mole", "karma": "3",
            "attributes": attributes, "karmaByOption": [3, 7], "attributesAdjusted": true,
            "adjustmentPoints": {}, "racialQualities": [{"name": "Tails", "qualityId": "tails"}]});
        let all = options(&newt, &[], &[tails]).unwrap();
        let most = |i: usize| (all[i].limits.body.1, all[i].limits.agility.1);
        assert_eq!((most(0), most(1)), ((7, 8), (8, 8)));
    }
}
