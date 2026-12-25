//! Powers of critters: those that come with a metatype, a quality or a metamagic, and those a
//! character can take.

use personafix_core::engine::{
    critter::{self, POWER},
    requirements::{Facts, check},
    sheet,
};
use personafix_core::model::{
    character::CharacterDraft, edition::Edition, items::OwnedItem, qualities::GRANTED,
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, metatypes,
    shop::{self, text},
};

/// A power something brings.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub id: String,
    pub name: String,
    pub rating: i32,
    pub choice: String,
}

fn many(node: &Value) -> Vec<&Value> {
    match node {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn named(node: &Value) -> &str {
    node.as_str().unwrap_or_else(|| text(node, "$text"))
}

/// `<power rating="1" select="Hearing">`. A number that is selected is a rating.
fn wanted(node: &Value, id: String) -> Wanted {
    let select = text(node, "@select");
    let number = |key: &str| text(node, key).parse::<i32>().ok();
    let selected = number("@select");
    Wanted {
        id,
        name: named(node).to_string(),
        rating: number("@rating").or(selected).unwrap_or(0),
        choice: match selected {
            Some(_) => String::new(),
            None => select.to_string(),
        },
    }
}

/// How the player sees one of the powers to choose from.
fn label(node: &Value) -> String {
    match text(node, "@select") {
        "" => named(node).to_string(),
        select => format!("{} ({select})", named(node)),
    }
}

/// The powers a quality leaves to choose from.
pub(crate) fn optional(bonus: &Value) -> Vec<String> {
    let all = many(&bonus["optionalpowers"]["optionalpower"]);
    all.into_iter().map(label).collect()
}

/// What a `<bonus>` brings, with what the player chose for it.
fn from_bonus(source: &str, bonus: &Value, choice: &str, out: &mut Vec<Wanted>) {
    let always = many(&bonus["critterpowers"]["power"]);
    let options = many(&bonus["optionalpowers"]["optionalpower"]);
    // Chummer's files say only the name of the one chosen.
    let is = |name: &str| choice == name || choice.ends_with(&format!(", {name}"));
    let picked = options.iter().find(|o| is(&label(o)));
    let picked = picked.or_else(|| options.iter().find(|o| is(named(o))));
    for (n, node) in always.into_iter().chain(picked.copied()).enumerate() {
        out.push(wanted(node, format!("{GRANTED}{source}:power{n}")));
    }
}

/// The powers the character's metatype and qualities bring. A drug's come and go with it.
pub async fn brought(pool: &SqlitePool, character: &CharacterDraft) -> DataResult<Vec<Wanted>> {
    let mut out = vec![];
    let edition = character.edition;
    match edition {
        Edition::SR4 | Edition::SR5 => {}
        Edition::SR6 => return Ok(out),
    }
    if let Some(limits) = &character.racial_limits {
        let kin = limits.metavariant.as_deref();
        let powers = metatypes::powers(pool, edition, limits.metatype.name(), kin).await?;
        for (n, node) in powers.iter().enumerate() {
            out.push(wanted(node, format!("{GRANTED}metatype:power{n}")));
        }
    }
    for q in &character.qualities {
        if let Some(data) = &q.data {
            from_bonus(&q.id, &data["bonus"], &q.choice, &mut out);
        }
    }
    for item in &character.items {
        if item.file() == "metamagic" {
            from_bonus(&item.id, &item.data["bonus"], &item.choice, &mut out);
        }
    }
    Ok(out)
}

/// Those the character doesn't have. What the game data doesn't know is noted.
pub(crate) async fn missing(
    pool: &SqlitePool,
    character: &CharacterDraft,
    wanted: Vec<Wanted>,
    notes: &mut Vec<String>,
) -> DataResult<Vec<OwnedItem>> {
    let mut out: Vec<OwnedItem> = vec![];
    for want in wanted {
        let same = |i: &OwnedItem| {
            let alike = i.name == want.name && (i.choice == want.choice || want.rating > 0);
            i.id == want.id || (i.kind == POWER && alike)
        };
        if character.items.iter().chain(&out).any(same) {
            continue;
        }
        let data = match shop::describe(pool, character.edition, POWER, &want.name).await {
            Ok(entry) => entry.data,
            Err(DataError::Invalid(problem)) => {
                notes.push(problem);
                continue;
            }
            Err(e) => return Err(e),
        };
        out.push(OwnedItem {
            id: want.id,
            kind: POWER.to_string(),
            catalog_id: text(&data, "id").to_string(),
            name: want.name,
            rating: want.rating,
            choice: want.choice,
            data,
            ..Default::default()
        });
    }
    Ok(out)
}

/// The powers a drug's bonus names, for [`personafix_core::engine::critter`].
pub(crate) async fn of_drug(
    pool: &SqlitePool,
    edition: Edition,
    bonus: &Value,
) -> DataResult<Vec<Value>> {
    let mut out = vec![];
    for node in many(&bonus["critterpowers"]["power"]) {
        let Wanted {
            name,
            rating,
            choice,
            ..
        } = wanted(node, String::new());
        let mut power = shop::entry(pool, edition, POWER, &name).await?.1;
        // Nobody is asked what a drug's power is for: it works on whatever the drug says.
        if let (true, Some(bonus)) = (choice.is_empty(), power["bonus"].as_object_mut()) {
            bonus.remove("selecttext");
        }
        out.push(json!({"power": power, "rating": rating, "choice": choice}));
    }
    Ok(out)
}

/// A power the character could take.
#[derive(Debug, Clone, Serialize)]
pub struct PowerOffer {
    /// Catalogue id, as some share a name.
    pub id: String,
    pub name: String,
    pub category: String,
    pub karma: i32,
    /// For SR4 free spirits.
    pub points: Option<f64>,
    /// Why it can't be taken. Empty: it can.
    pub blocked: Vec<String>,
}

pub async fn offers(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<PowerOffer>> {
    let edition = draft.edition;
    let base = draft.as_base();
    let effects = sheet::compute(&base, draft.racial_limits.as_ref()).effects;
    if !critter::is_open(&effects) {
        return Ok(vec![]);
    }
    let categories = critter::categories(&effects);
    let prices = points(pool, draft).await?;
    let facts = Facts::from_draft(draft, draft.essence().essence.as_f64());
    let mut out = vec![];
    for (listing, data) in shop::catalogue(pool, edition, POWER).await? {
        let fits = categories.is_empty() || categories.contains(&listing.category);
        // Echoes and what emergent characters have are learned elsewhere.
        let elsewhere = matches!(listing.category.as_str(), "Echoes" | "Emergent");
        let price = prices.iter().find(|(name, _)| *name == listing.name);
        if !fits || elsewhere || (!prices.is_empty() && price.is_none()) {
            continue;
        }
        let mut blocked = check(&data, "critterpower", &facts).blocked;
        // Some are for one strain only.
        if let Some(strain) = data.pointer("/required/parentdetails/name") {
            let strain = strain.as_str().unwrap_or_default();
            let is = |q: &str| q.strip_prefix("Infected: ") == Some(strain);
            if !draft.qualities.iter().any(|q| is(&q.name)) {
                blocked.push(format!("Needs {strain}"));
            }
        }
        out.push(PowerOffer {
            karma: critter::karma(&data, edition),
            points: price.map(|(_, cost)| *cost),
            id: listing.id,
            name: listing.name,
            category: listing.category,
            blocked,
        });
    }
    Ok(out)
}

/// What each power costs a free spirit. Empty: it isn't one.
async fn points(pool: &SqlitePool, draft: &CharacterDraft) -> DataResult<Vec<(String, f64)>> {
    match draft.edition {
        Edition::SR4 => {}
        Edition::SR5 | Edition::SR6 => return Ok(vec![]),
    }
    let metatype = draft.metatype.name();
    if metatype != "Free Spirit" {
        return Ok(vec![]);
    }
    let data = shop::entry(pool, draft.edition, "metatypes/metatypes", metatype).await?;
    let all = many(&data.1["optionalpowers"]["power"]).into_iter();
    all.map(|node| {
        let cost = text(node, "@cost");
        let price = cost
            .parse()
            .map_err(|_| DataError::Invalid(format!("{}: it costs '{cost}'", named(node))))?;
        Ok((named(node).to_string(), price))
    })
    .collect()
}

/// Puts with a power what it costs a free spirit.
pub(crate) async fn price(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    data: &mut Value,
) -> DataResult<()> {
    let prices = points(pool, draft).await?;
    let mine = prices.iter().find(|(name, _)| name == text(data, "name"));
    if let Some((_, cost)) = mine {
        data["points"] = Value::from(cost.to_string());
    }
    Ok(())
}
