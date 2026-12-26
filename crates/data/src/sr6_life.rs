//! The modules of an SR6 life path.

use personafix_core::{
    engine::sr6::{ATTRIBUTES, SPECIAL},
    model::{
        qualities::QualityType,
        sr6_life::{
            LifeAny, LifeChoice, LifeNeed, LifeOption, LifePathModule, LifePick, Sr6LifePath,
        },
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataResult,
    catalog::is_offered,
    sr6::{load, skills, talents, text, wrong},
};

/// The numbers of the method.
pub fn life_path(item: &Value) -> DataResult<Sr6LifePath> {
    let mut rules = item["lifePath"].clone();
    if !rules.is_object() {
        return Err(wrong(item, "lifePath"));
    }
    rules["talents"] = json!([]);
    let rules = Sr6LifePath::deserialize(&rules).map_err(|e| wrong(item, &e.to_string()))?;
    Ok(Sr6LifePath {
        talents: talents(item)?,
        ..rules
    })
}

/// Every module, with its choices in a form the rules can check.
pub async fn modules(pool: &SqlitePool) -> DataResult<Vec<LifePathModule>> {
    let skills: Vec<String> = skills(pool).await?.into_iter().map(|s| s.name).collect();
    let items = load(pool, "lifemodules/modules").await?;
    let all: DataResult<Vec<LifePathModule>> = items.iter().map(|i| module(i, &skills)).collect();
    let all = all?;
    for (m, item) in all.iter().zip(&items) {
        let known = |name: &String| all.iter().any(|other| other.name == *name);
        if !m.preceded_by.iter().all(known) {
            return Err(wrong(item, "precededBy"));
        }
    }
    let modules = all.into_iter().zip(&items);
    let offered = modules.filter(|(_, item)| is_offered(item));
    Ok(offered.map(|(module, _)| module).collect())
}

/// A list of words. Without the field, none.
fn list(item: &Value, field: &str) -> DataResult<Vec<String>> {
    match item.get(field) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(value) => Vec::deserialize(value).map_err(|_| wrong(item, field)),
    }
}

/// A number that can be left out.
fn few<T: TryFrom<i64> + Default>(item: &Value, field: &str) -> DataResult<T> {
    match item.get(field) {
        None | Some(Value::Null) => Ok(T::default()),
        Some(_) => crate::sr6::number(item, field),
    }
}

fn module(item: &Value, skills: &[String]) -> DataResult<LifePathModule> {
    let requires = match text(item, "requires") {
        "" => None,
        "Awakened" => Some(LifeNeed::Awakened),
        "Emerged" => Some(LifeNeed::Emerged),
        "Adepts" => Some(LifeNeed::Adept),
        _ => return Err(wrong(item, "requires")),
    };
    let event = match text(item, "category") {
        "Career" => false,
        "Event" => true,
        _ => return Err(wrong(item, "category")),
    };
    let choices = match item.get("choices") {
        None => vec![],
        Some(Value::Array(all)) => {
            let all = all.iter().map(|c| choice(c, skills));
            let all: Option<Vec<LifeChoice>> = all.collect();
            all.ok_or_else(|| wrong(item, "choices"))?
        }
        Some(_) => return Err(wrong(item, "choices")),
    };
    let quality_types = list(item, "mayAcquireQuality")?.into_iter();
    let quality_types = quality_types.map(|name| match name.as_str() {
        "Positive" => Ok(QualityType::Positive),
        "Negative" => Ok(QualityType::Negative),
        _ => Err(wrong(item, "mayAcquireQuality")),
    });
    let suggestions = list(item, "knowledgeSkillSuggestions")?.into_iter();
    // Some only say what else is possible: a language, or anything of a kind.
    let suggestions = suggestions.filter(|s| !s.contains("language skill"));
    let suggestions = suggestions.filter(|s| !s.starts_with("any "));
    Ok(LifePathModule {
        id: text(item, "id").to_string(),
        name: text(item, "name").to_string(),
        source: text(item, "source").to_string(),
        page: text(item, "page").to_string(),
        event,
        requires,
        preceded_by: list(item, "precededBy")?,
        choices,
        nuyen: few(item, "nuyen")?,
        contact_points: few(item, "contactPoints")?,
        contact_types: list(item, "contactTypes")?,
        knowledge: few(item, "knowledgeSkills")?,
        languages: few(item, "languageRanks")?,
        knowledge_optional: item["knowledgeOptional"] == true,
        knowledge_suggestions: suggestions.collect(),
        alignments: list(item, "alignments")?,
        quality_types: quality_types.collect::<DataResult<_>>()?,
        quality_needed: item["needsQuality"] == true,
        martial_arts: item["martialArts"] == true,
        quality_path: text(item, "qualityPath").to_string(),
    })
}

/// None: something in it isn't known.
fn choice(data: &Value, skills: &[String]) -> Option<LifeChoice> {
    let options = data["options"].as_array()?;
    let options = options.iter().map(|o| option(o.as_str()?, skills));
    let options: Vec<(LifeOption, bool)> = options.collect::<Option<_>>()?;
    Some(LifeChoice {
        choose: u8::try_from(data["choose"].as_u64()?).ok()?,
        bonus: i32::try_from(data["bonus"].as_i64()?).ok()?,
        other: options.iter().any(|(_, other)| *other),
        options: options.into_iter().map(|(o, _)| o).collect(),
    })
}

/// The option, and whether it has to be another than what the module already raises.
fn option(printed: &str, skills: &[String]) -> Option<(LifeOption, bool)> {
    // The rules know who has Magic or Resonance.
    let name = match printed.split_once(" (") {
        Some((name, "Awakened only)" | "Emerged only)")) => name,
        _ => printed,
    };
    let mut named = ATTRIBUTES.iter().chain(&SPECIAL);
    if let Some(known) = named.find(|a| a.2 == name) {
        let field = known.0.to_string();
        return Some((LifeOption::Pick(LifePick::Attribute(field)), false));
    }
    if skills.iter().any(|s| s == name) {
        return Some((LifeOption::Pick(LifePick::Skill(name.to_string())), false));
    }
    if let Some(amount) = name.strip_suffix(" nuyen") {
        let amount = amount.strip_prefix('+')?.replace(',', "").parse().ok()?;
        return Some((LifeOption::Pick(LifePick::Nuyen(amount)), false));
    }
    if name == "tradition attribute" {
        return Some((LifeOption::Any(LifeAny::Drain), false));
    }
    let mut kind = name;
    let mut other = false;
    for (start, another) in [
        ("any other ", true),
        ("any one ", false),
        ("any ", false),
        ("an ", false),
    ] {
        if let Some(rest) = kind.strip_prefix(start) {
            (kind, other) = (rest, other || another);
        }
    }
    let any = match kind {
        "skill" => LifeAny::Skill,
        "attribute" => LifeAny::Attribute,
        "special attribute" => LifeAny::Special,
        "physical attribute" => LifeAny::Physical,
        "mental attribute" => LifeAny::Mental,
        _ => return None,
    };
    Some((LifeOption::Any(any), other))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(options: &[&str]) -> Option<LifeChoice> {
        let data = json!({"choose": 1, "bonus": 2, "options": options});
        choice(&data, &["Dig".to_string()])
    }

    fn any(kind: LifeAny) -> LifeOption {
        LifeOption::Any(kind)
    }

    #[test]
    fn reads_what_can_be_chosen() {
        let found = read(&["Body", "Magic (Awakened only)", "Dig", "+7,500 nuyen"]).unwrap();
        let attribute = |name: &str| LifeOption::Pick(LifePick::Attribute(name.to_string()));
        assert_eq!(
            found.options,
            [
                attribute("body"),
                attribute("magic"),
                LifeOption::Pick(LifePick::Skill("Dig".to_string())),
                LifeOption::Pick(LifePick::Nuyen(7_500)),
            ]
        );
        let found = read(&["an attribute", "special attribute"]).unwrap();
        assert_eq!(
            found.options,
            [any(LifeAny::Attribute), any(LifeAny::Special)]
        );
        let found = read(&["any other skill", "attribute"]).unwrap();
        assert!(found.other);
        assert_eq!(
            found.options,
            [any(LifeAny::Skill), any(LifeAny::Attribute)]
        );
        assert_eq!(
            read(&["tradition attribute"]).unwrap().options,
            [any(LifeAny::Drain)]
        );
    }

    #[test]
    fn what_it_does_not_know_is_an_error() {
        assert_eq!(read(&["Body", "Luck"]), None);
        let item = |extra: Value| {
            let mut item = json!({"name": "Miner", "category": "Career"});
            for (key, value) in extra.as_object().unwrap() {
                item[key] = value.clone();
            }
            module(&item, &[])
        };
        assert!(item(json!({})).is_ok());
        for extra in [
            json!({"requires": "Moles"}),
            json!({"category": "Job"}),
            json!({"nuyen": "much"}),
            json!({"mayAcquireQuality": ["Odd"]}),
            json!({"choices": [{"choose": 1, "bonus": 1, "options": ["Luck"]}]}),
        ] {
            assert!(item(extra.clone()).is_err(), "{extra}");
        }
    }

    #[test]
    fn suggestions_leave_out_what_is_said_anyway() {
        let item = json!({"name": "Miner", "category": "Event", "knowledgeSkills": 1,
            "knowledgeSkillSuggestions": ["Ores", "any gem", "some language skill"]});
        let m = module(&item, &[]).unwrap();
        assert_eq!(m.knowledge_suggestions, ["Ores"]);
        assert!(m.event && m.knowledge == 1);
    }
}
