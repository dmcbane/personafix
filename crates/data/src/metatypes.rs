//! Metatypes and metavariants from the game-data catalogue.

use personafix_core::engine::movement::Rates;
use personafix_core::model::said;
use personafix_core::model::{
    attributes::{Animal, Metatype, PriorityGrant, RacialLimits},
    character::CharacterBase,
    critter::Critter,
    edition::Edition,
    said::k,
};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{DataError, DataResult, catalog, critters};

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
    let priorities = catalog::listed(pool, edition, "priorities/priorities").await?;
    let priorities: Vec<Value> = priorities.into_iter().map(|p| p.data).collect();
    let mut options = Vec::new();
    let shown = catalog::listed(pool, edition, "metatypes/metatypes").await?;
    // Custom data has some that are only there for something else.
    let shown = shown.iter().filter(|m| m.data.get("hide").is_none());
    for item in shown {
        options.extend(from_item(&item.name, &item.data, &priorities, edition)?);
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
    let variants = many(data.pointer("/metavariants/metavariant")).into_iter();
    for variant in variants.filter(|v| catalog::is_offered(v)) {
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

/// The code of the book that has it. None: it isn't in the game data.
pub(crate) async fn source(
    pool: &SqlitePool,
    edition: Edition,
    race: Race<'_>,
) -> DataResult<Option<String>> {
    let found = find(pool, edition, race).await?;
    Ok(found.map(|data| field(&data, "source").unwrap_or_default().to_string()))
}

/// A metatype's entry, or its metavariant's. None: it isn't in the game data.
async fn find(pool: &SqlitePool, edition: Edition, race: Race<'_>) -> DataResult<Option<Value>> {
    let found = with_variant(pool, edition, race).await?;
    Ok(match (found, race.metavariant) {
        (Some((_, own)), Some(_)) => own,
        (found, _) => found.map(|(data, _)| data),
    })
}

/// Which entry a character was made from.
#[derive(Debug, Clone, Copy)]
pub struct Race<'a> {
    pub metatype: &'a str,
    pub metavariant: Option<&'a str>,
    pub critter: Option<&'a Critter>,
}

impl<'a> Race<'a> {
    pub fn of(base: &'a CharacterBase) -> Self {
        let plain = Race {
            metatype: base.metatype.name(),
            metavariant: None,
            critter: None,
        };
        base.racial_limits.as_ref().map_or(plain, Race::from)
    }
}

impl<'a> From<&'a RacialLimits> for Race<'a> {
    fn from(limits: &'a RacialLimits) -> Self {
        Race {
            metatype: limits.metatype.name(),
            metavariant: limits.metavariant.as_deref(),
            critter: limits.critter.as_ref(),
        }
    }
}

/// The entries of a metatype and its metavariant.
pub(crate) async fn with_variant(
    pool: &SqlitePool,
    edition: Edition,
    race: Race<'_>,
) -> DataResult<Option<(Value, Option<Value>)>> {
    let Race {
        metatype,
        metavariant,
        critter,
    } = race;
    // Some critters are called the same as each other, or as a metatype for players.
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = ? AND name = ? \
         AND (kind = 'critters/metatypes' OR (kind = 'metatypes/metatypes' AND NOT ?)) \
         ORDER BY kind DESC, id != ?, rowid",
    )
    .bind(edition.to_string())
    .bind(metatype)
    .bind(critter.is_some())
    .bind(critter.map_or("", |c| c.catalog_id.as_str()))
    .fetch_optional(pool)
    .await?;
    let Some((json,)) = row else { return Ok(None) };
    let data: Value =
        serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{metatype}: {e}")))?;
    let variants = many(data.pointer("/metavariants/metavariant"));
    let found = variants
        .into_iter()
        .find(|v| metavariant.is_some() && field(v, "name") == metavariant)
        .cloned();
    Ok(Some((data, found)))
}

/// How fast a metatype moves, once for each form it has. Empty: the rules don't say, as for A.I.s.
pub async fn rates(pool: &SqlitePool, edition: Edition, race: Race<'_>) -> DataResult<Vec<Rates>> {
    let metatype = race.metatype;
    let vessel = match race.critter.map(|c| c.vessel.as_str()) {
        None | Some("") => None,
        Some(name) => Some(critters::vessel(pool, edition, name).await?),
    };
    // Most vessels don't say, and SR5's materials say only that they don't move by themselves.
    let own = vessel.filter(|v| v.get("movement").is_some());
    let found = match own {
        Some(vessel) => Some((vessel, None)),
        None => with_variant(pool, edition, race).await?,
    };
    let Some((data, variant)) = found else {
        return Err(say!(
            "How fast it moves: {name} isn't in the game data",
            name = said::name("metatypes/metatypes", metatype)
        )
        .into());
    };
    // Few metavariants say; the rest move like their metatype.
    let own = variant.as_ref();
    let get = |key: &str| own.and_then(|v| v.get(key)).or_else(|| data.get(key));
    let result = match edition {
        Edition::SR4 => sr4_rates(get("movement").and_then(Value::as_str).unwrap_or("")),
        Edition::SR5 => sr5_rates(["walk", "run", "sprint"].map(get)),
        Edition::SR6 => Ok(vec![]),
    };
    result.map_err(|text| DataError::Invalid(format!("{metatype}: movement is '{text}'")))
}

/// "8/20, Swim 4". The error is what can't be read.
pub fn sr4_rates(movement: &str) -> Result<Vec<Rates>, String> {
    if matches!(movement, "Special" | "") {
        return Ok(vec![]);
    }
    let mut out = Rates::default();
    for part in movement.split(',').map(str::trim) {
        let (way, numbers) = match part.split_once(' ') {
            // A wheel of a creature rolls on the ground.
            None => (0, part),
            Some(("Roll", numbers)) => (0, numbers),
            Some(("Swim", numbers)) => (1, numbers),
            Some(("Fly", numbers)) => (2, numbers),
            Some(_) => return Err(part.to_string()),
        };
        let mut numbers = numbers.split('/').map(str::parse::<f64>);
        let mut next = || numbers.next().unwrap_or(Ok(0.0));
        out.walk[way] = next().map_err(|_| part.to_string())?;
        out.run[way] = next().map_err(|_| part.to_string())?;
    }
    Ok(vec![out])
}

/// Walking, running and sprinting, each "ground/swim/fly". Shapeshifters have a second set.
fn sr5_rates(speeds: [Option<&Value>; 3]) -> Result<Vec<Rates>, String> {
    let set = |key: &str| -> Result<Option<Rates>, String> {
        let mut read = [[0.0; 3]; 3];
        for (numbers, speed) in read.iter_mut().zip(speeds) {
            let plain = speed.and_then(Value::as_str).filter(|_| key == "$text");
            let Some(text) = plain.or_else(|| field(speed?, key)) else {
                return Ok(None);
            };
            for (n, one) in text.split('/').take(3).enumerate() {
                numbers[n] = one.trim().parse().map_err(|_| text.to_string())?;
            }
        }
        let [walk, run, sprint] = read;
        Ok(Some(Rates {
            walk,
            run,
            sprint,
            ..Default::default()
        }))
    };
    let named = |rates: Rates, form: &str| Rates {
        form: form.to_string(),
        ..rates
    };
    Ok(match (set("$text")?, set("@alt")?) {
        (Some(own), Some(other)) => vec![
            named(own, k("Animal form")),
            named(other, k("Metahuman form")),
        ],
        (own, _) => own.into_iter().collect(),
    })
}

/// What a metatype gives besides attributes. None: nothing, or it isn't in the game data.
pub async fn bonus(
    pool: &SqlitePool,
    edition: Edition,
    race: Race<'_>,
) -> DataResult<Option<Value>> {
    let entry = find(pool, edition, race).await?;
    Ok(entry.as_ref().and_then(bonus_of))
}

/// The qualities a metatype comes with, and what is picked for each.
pub async fn qualities(
    pool: &SqlitePool,
    edition: Edition,
    race: Race<'_>,
) -> DataResult<Vec<(String, String)>> {
    let entry = find(pool, edition, race).await?;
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

/// Powers of critters it has: a metavariant's are on top of its metatype's.
pub(crate) async fn powers(
    pool: &SqlitePool,
    edition: Edition,
    race: Race<'_>,
) -> DataResult<Vec<Value>> {
    let Some((data, own)) = with_variant(pool, edition, race).await? else {
        return Ok(vec![]);
    };
    // SR5's critters repeat them in each variant.
    let data = match (&own, race.critter, edition) {
        (Some(_), Some(_), Edition::SR5) => None,
        _ => Some(data),
    };
    let both = [data, own].into_iter().flatten();
    let powers = |d: Value| -> Vec<Value> {
        let all = many(d.pointer("/powers/power")).into_iter();
        all.cloned().collect()
    };
    Ok(both.flat_map(powers).collect())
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
    // Shapeshifters: the entry is the animal, and its metavariants are what it turns into. The
    // table has Edge once (Run Faster p. 103).
    let shapeshifter = edition == Edition::SR5 && field(parent, "category") == Some("Shapeshifter");
    let two = shapeshifter && metavariant.is_some();
    let own = |code: &str| -> DataResult<(u8, u8)> {
        let end = |end: &str| {
            let text = field(parent, &format!("{code}{end}")).unwrap_or_default();
            let wrong = |_| DataError::Invalid(format!("{name}: {code}{end} is '{text}'"));
            text.parse().map_err(wrong)
        };
        Ok((end("min")?, end("max")?))
    };
    let animal = match two {
        true => Some(Animal {
            limits: [
                own("bod")?,
                own("agi")?,
                own("rea")?,
                own("str")?,
                own("wil")?,
                own("log")?,
                own("int")?,
                own("cha")?,
            ],
            attributes: None,
        }),
        false => None,
    };
    let cost_key = if edition == Edition::SR4 {
        "bp"
    } else {
        "karma"
    };
    let cost = field(data, cost_key).unwrap_or_default();
    Ok(MetatypeOption {
        limits: RacialLimits {
            most_initiative: match edition {
                Edition::SR4 => critters::most_initiative(get, 0)?,
                _ => None,
            },
            animal,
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
            edge: if two { own("edg")? } else { range("edg")? },
            metavariant: metavariant.map(str::to_string),
            category: field(parent, "category").unwrap_or_default().to_string(),
            priority: vec![],
            bonus: bonus_of(data),
            cost: cost
                .parse()
                .map_err(|_| DataError::Invalid(format!("{label}: {cost_key} is '{cost}'")))?,
            critter: None,
            depth: match get("depmax") {
                None | Some("0") => None,
                Some(_) => Some(range("dep")?),
            },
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

pub(crate) fn field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

pub(crate) fn many(v: Option<&Value>) -> Vec<&Value> {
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
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn movement_is_read_in_every_form() {
        let sr4 = &sr4_rates("3/6, Fly 18/80").unwrap()[0];
        assert_eq!((sr4.walk, sr4.run), ([3.0, 0.0, 18.0], [6.0, 0.0, 80.0]));
        assert_eq!(sr4_rates("8/20, Swim 4").unwrap()[0].walk[1], 4.0);
        assert!(sr4_rates("Special").unwrap().is_empty());
        assert_eq!(sr4_rates("Roll 3/20").unwrap()[0].run[0], 20.0);
        assert_eq!(sr4_rates("Dig 3/20").unwrap_err(), "Dig 3/20");

        let wolf = json!({ "$text": "1/1/0", "@alt": "2/1/0" });
        let both = sr5_rates([Some(&wolf); 3]).unwrap();
        let read: Vec<_> = both.iter().map(|r| (r.form.as_str(), r.walk[0])).collect();
        assert_eq!(read, [("Animal form", 1.0), ("Metahuman form", 2.0)]);
        let plain = json!("0.5/1/2");
        assert_eq!(
            sr5_rates([Some(&plain); 3]).unwrap()[0].sprint,
            [0.5, 1.0, 2.0]
        );
        assert!(sr5_rates([None; 3]).unwrap().is_empty());
    }

    const LIMITS: &str = "<bodmin>1</bodmin><bodmax>6</bodmax><agimin>2</agimin><agimax>7</agimax>\
        <reamin>1</reamin><reamax>6</reamax><strmin>1</strmin><strmax>6</strmax>\
        <wilmin>1</wilmin><wilmax>6</wilmax><logmin>1</logmin><logmax>6</logmax>\
        <intmin>1</intmin><intmax>6</intmax><chamin>3</chamin><chamax>8</chamax>\
        <edgmin>1</edgmin><edgmax>6</edgmax>";

    #[test]
    fn a_shapeshifter_has_the_edge_and_the_attributes_of_the_animal() {
        let xml = format!(
            "<metatype><name>Shapeshifter: Test</name><category>Shapeshifter</category>\
             <karma>9</karma>{LIMITS}<metavariants><metavariant><name>Human</name><karma>9</karma>\
             <agimin>1</agimin><agimax>6</agimax><edgmin>2</edgmin><edgmax>7</edgmax>\
             </metavariant></metavariants></metatype>"
        );
        let data = xml_to_json(&xml).unwrap();
        let options = from_item("Shapeshifter: Test", &data, &[], Edition::SR5).unwrap();
        assert_eq!(options[0].limits.animal, None);
        let limits = &options[1].limits;
        assert_eq!((limits.agility, limits.edge), ((1, 6), (1, 6)));
        let animal = limits.animal.as_ref().unwrap();
        assert_eq!((animal.limits[1], animal.limits[7]), ((2, 7), (3, 8)));
        assert_eq!(animal.attributes, None);
    }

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
