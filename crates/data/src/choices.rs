//! What the player can pick for something that asks, such as the skill of a reflex recorder.

use personafix_core::{
    engine::{ai::PROGRAM, magic::TRADITION, pools::SkillFacts, resonance},
    model::{edition::Edition, magic::SpellCategory, said::k},
};
use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult, arms, critter, grants, magic,
    shop::{self, needs_choice},
    skills,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Pick {
    pub options: Vec<String>,
    /// Anything else can be written too.
    pub open: bool,
    /// Several picks that are written after each other, "BOD, WIL", instead of one of `options`.
    pub parts: Vec<Vec<String>>,
    /// One of the character's contacts first, and then what else there is to pick.
    pub contact: bool,
    /// It can also be left without.
    pub optional: bool,
    /// What it is called when nothing is picked. Empty: ammunition, which is plain rounds then.
    pub without: &'static str,
}

const ATTRIBUTES: [&str; 11] = [
    "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "MAG", "RES",
];

/// Repeated elements arrive as arrays, single ones bare.
fn each(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None => vec![],
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
    }
}

/// A comma-separated list. SR4's data misspells the vehicle category.
fn listed(node: &Value, field: &str) -> Vec<String> {
    let text = node.get(field).and_then(Value::as_str).unwrap_or_default();
    let parts = text.split(',').map(str::trim).filter(|s| !s.is_empty());
    parts.map(|s| s.replace("Vechicle", "Vehicle")).collect()
}

fn attributes(node: &Value) -> Vec<String> {
    let named = |field| -> Vec<&str> {
        let list = each(node.get(field)).into_iter();
        list.filter_map(Value::as_str).collect()
    };
    let (only, not) = (named("attribute"), named("excludeattribute"));
    let fits = |code: &&&str| (only.is_empty() || only.contains(code)) && !not.contains(code);
    let all = ATTRIBUTES.iter().filter(fits);
    all.map(|code| code.to_string()).collect()
}

fn skill_fits(node: &Value, skill: &SkillFacts) -> bool {
    let mut categories = listed(node, "@skillcategory");
    let more = node.pointer("/skillcategories/category");
    categories.extend(
        each(more)
            .into_iter()
            .filter_map(Value::as_str)
            .map(str::to_string),
    );
    let within = |list: Vec<String>, value: &String| list.is_empty() || list.contains(value);
    !skill.knowledge
        && !skill.exotic
        && within(categories, &skill.category)
        && within(listed(node, "@skillgroup"), &skill.group)
        && within(listed(node, "@limittoskill"), &skill.name)
        && within(listed(node, "@limittoattribute"), &skill.attribute)
        && !listed(node, "@excludecategory").contains(&skill.category)
        && !listed(node, "@excludeskill").contains(&skill.name)
}

/// Weapon categories that ammunition is sold for. None: it isn't ammunition, or fits only one
/// kind of weapon.
async fn ammunition(pool: &SqlitePool, edition: Edition, data: &Value) -> DataResult<Option<Pick>> {
    let field = |v: &Value, name: &str| v[name].as_str().unwrap_or_default().to_string();
    let takes = &data["ammoforweapontype"];
    let sr4 = edition == Edition::SR4;
    let rounds =
        field(data, "category") == "Ammunition" && field(data, "name").starts_with("Ammo:");
    // SR5 marks what fits one weapon with an attribute, which makes it an object.
    if (sr4 && !rounds) || (!sr4 && !takes.is_string()) {
        return Ok(None);
    }
    let facts = arms::facts(pool, edition, &[]).await?;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog
         WHERE edition = ? AND kind = 'weapons/weapons' ORDER BY rowid",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let mut options = BTreeSet::new();
    for (name, json) in rows {
        let weapon: Value =
            serde_json::from_str(&json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))?;
        let category = field(&weapon, "category");
        let own = ["requireammo", "weapontype"].map(|f| field(&weapon, f));
        let named = |v: &String| !matches!(v.to_lowercase().as_str(), "" | "true" | "false");
        let kind = match own.into_iter().find(named) {
            None => facts.weapon_types.get(&category).cloned(),
            kind => kind,
        };
        let holds = !matches!(field(&weapon, "ammo").as_str(), "" | "0" | "-");
        let fits = match sr4 {
            true => holds && field(&weapon, "type") == "Ranged" && category != "Gear",
            false => holds && kind.as_deref() == takes.as_str(),
        };
        if fits {
            options.insert(match field(&weapon, "ammocategory") {
                sold_for if sold_for.is_empty() => category,
                sold_for => sold_for,
            });
        }
    }
    Ok(Some(Pick {
        options: options.into_iter().collect(),
        open: false,
        ..Default::default()
    }))
}

async fn knowledge(pool: &SqlitePool, edition: Edition, node: &Value) -> DataResult<Pick> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, category FROM catalog
         WHERE edition = ? AND kind = 'skills/knowledgeskills' ORDER BY name",
    )
    .bind(edition.to_string())
    .fetch_all(pool)
    .await?;
    let categories = listed(node, "@skillcategory");
    let not = listed(node, "@excludecategory");
    let fits = |c: &String| (categories.is_empty() || categories.contains(c)) && !not.contains(c);
    let mut options = listed(node, "@limittoskill");
    if options.is_empty() {
        let rows = rows.into_iter().filter(|(_, category)| fits(category));
        options = rows.map(|(name, _)| name).collect();
    }
    Ok(Pick {
        options,
        open: true,
        ..Default::default()
    })
}

/// Matrix attributes are listed by a key such as "String_DataProcessing".
fn plain(name: String) -> String {
    let Some(key) = name.strip_prefix("String_") else {
        return name;
    };
    key.replace("DataProcessing", "Data Processing")
}

/// Every kind of sprite: those with an entry of their own, and those a stream names.
async fn sprites(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<String>> {
    let mut all: BTreeSet<String> = magic::names(pool, edition, resonance::SPRITE)
        .await?
        .into_iter()
        .collect();
    for (_, stream) in shop::catalogue(pool, edition, resonance::STREAM).await? {
        let named = each(stream["spirits"].get("spirit")).into_iter();
        all.extend(named.filter_map(Value::as_str).map(str::to_string));
    }
    Ok(all.into_iter().collect())
}

/// Names of the entries a text choice points to: "/chummer/weapons/weapon[type = 'Melee']".
async fn entries(pool: &SqlitePool, edition: Edition, node: &Value) -> DataResult<Vec<String>> {
    let field = |name| node.get(name).and_then(Value::as_str).unwrap_or_default();
    let file = field("@xml").trim_end_matches(".xml");
    let (path, filter) = field("@xpath")
        .split_once('[')
        .unwrap_or((field("@xpath"), ""));
    let filters = filter.trim_end_matches(']').split(" or ");
    let filters = filters.filter_map(|one| one.split_once('='));
    let filters = filters.map(|(f, v)| (f.trim(), v.trim().trim_matches(['\'', '"'])));
    let filters: Vec<_> = filters.collect();
    let Some(list) = path.split('/').nth(2).filter(|_| !file.is_empty()) else {
        return Ok(vec![]);
    };
    let all = shop::catalogue(pool, edition, &format!("{file}/{list}")).await?;
    let fits = |data: &Value| {
        let mut any = filters.iter();
        filters.is_empty() || any.any(|(field, value)| shop::text(data, field) == *value)
    };
    let fitting = all.into_iter().filter(|(_, data)| fits(data));
    let mut names: Vec<String> = fitting.map(|(listing, _)| plain(listing.name)).collect();
    names.dedup();
    Ok(names)
}

/// Reagents, foci and formulae can say which tradition or spell they are for, and don't need to.
async fn named_for(pool: &SqlitePool, edition: Edition, data: &Value) -> DataResult<Option<Pick>> {
    let bonus = &data["bonus"];
    let (options, without) = if bonus.get("selecttradition").is_some() {
        let options = magic::names(pool, edition, TRADITION).await?;
        (options, k("For any tradition"))
    } else if let Some(category) = bonus["selectspell"].get("@category") {
        let all = shop::catalogue(pool, edition, "spells/spells").await?;
        let fitting = all.into_iter().filter(|(_, d)| d["category"] == *category);
        let options = fitting.map(|(listing, _)| listing.name).collect();
        (options, k("For a spell not named"))
    } else {
        return Ok(None);
    };
    Ok(Some(Pick {
        options,
        optional: true,
        without,
        ..Default::default()
    }))
}

/// What can be picked for an item, quality or power. None: it doesn't ask.
pub async fn options(
    pool: &SqlitePool,
    edition: Edition,
    data: &Value,
) -> DataResult<Option<Pick>> {
    // A tradition of the player's own, which leaves its drain open.
    if data.get("spirits").is_some() && data["drain"] == "" {
        let options = magic::names(pool, edition, "traditions/drainattributes").await?;
        let open = options.is_empty();
        return Ok(Some(Pick {
            options,
            open,
            ..Default::default()
        }));
    }
    if data.get("selectside").is_some() || data["bonus"].get("selectside").is_some() {
        return Ok(Some(Pick {
            options: vec!["Left".to_string(), "Right".to_string()],
            open: false,
            ..Default::default()
        }));
    }
    // An SR4 Way that takes over the powers of another one.
    let lists = data.get("favoredpowers").and_then(Value::as_object);
    let others = lists.into_iter().flat_map(|l| l.keys());
    let others: Vec<String> = others.filter(|k| !k.is_empty()).cloned().collect();
    if !others.is_empty() {
        return Ok(Some(Pick {
            options: others,
            open: false,
            ..Default::default()
        }));
    }
    if let Some(pick) = named_for(pool, edition, data).await? {
        return Ok(Some(pick));
    }
    if !needs_choice(data, edition) {
        return ammunition(pool, edition, data).await;
    }
    // Bonuses to weapons ask in a tag of their own.
    let within = |bonus: &'static str| {
        let weapons = ["weaponskillaccuracy", "weaponcategorydv"].into_iter();
        let nodes = weapons.flat_map(move |tag| each(data[bonus].get(tag)));
        nodes.chain([&data[bonus]])
    };
    let asked = |tag: &str| {
        let bonuses = ["bonus", "wirelessbonus"].into_iter().flat_map(within);
        bonuses.map(|b| &b[tag]).find(|v| !v.is_null())
    };
    if asked("selectcontact").is_some() {
        return Ok(Some(Pick {
            contact: true,
            open: asked("selecttext").is_some(),
            ..Default::default()
        }));
    }
    if asked("selectinherentaiprogram").is_some() {
        let mut options = vec![];
        for (listing, data) in shop::catalogue(pool, edition, PROGRAM).await? {
            if matches!(
                data["category"].as_str(),
                Some("Common Programs" | "Hacking Programs")
            ) {
                options.push(listing.name);
            }
        }
        return Ok(Some(Pick {
            options,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectcategory") {
        let named = each(node.get("category")).into_iter();
        let options: Vec<_> = named
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        if !options.is_empty() {
            return Ok(Some(Pick {
                options,
                open: false,
                ..Default::default()
            }));
        }
    }
    if edition != Edition::SR4 && asked("blackmarketdiscount").is_some() {
        let kind = "options/blackmarketpipelinecategories";
        let options = magic::names(pool, edition, kind).await?;
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("dealerconnection") {
        let all = each(node.get("category")).into_iter();
        return Ok(Some(Pick {
            options: all.filter_map(Value::as_str).map(str::to_string).collect(),
            open: false,
            ..Default::default()
        }));
    }
    if asked("selectarmor").is_some() {
        let all = shop::catalogue(pool, edition, "armor/armors").await?;
        let fits = |data: &Value| {
            each(data["mods"].get("name"))
                .iter()
                .any(|n| *n == "Custom Fit")
        };
        let fitting = all.into_iter().filter(|(_, data)| fits(data));
        return Ok(Some(Pick {
            options: fitting.map(|(listing, _)| listing.name).collect(),
            ..Default::default()
        }));
    }
    if asked("selectlimit").is_some() {
        let options = ["Physical", "Mental", "Social"]
            .map(str::to_string)
            .to_vec();
        return Ok(Some(Pick {
            options,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectcyberware") {
        let all = shop::catalogue(pool, edition, "cyberware/cyberwares").await?;
        let only = shop::text(node, "category");
        let fitting = all
            .into_iter()
            .filter(|(l, _)| only.is_empty() || l.category == only);
        let mut options: Vec<String> = fitting.map(|(l, _)| l.name).collect();
        options.dedup();
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    let limit = asked("limitspellcategory").filter(|node| shop::text(node, "$text").is_empty());
    if let Some(node) = limit.filter(|node| node.as_str().is_none_or(str::is_empty)) {
        let mut options = magic::names(pool, edition, "spells/categories").await?;
        options.retain(|o| !listed(node, "@exclude").contains(o));
        if asked("limitspiritcategory").is_some_and(|node| node == "") {
            let spirits = magic::names(pool, edition, "traditions/spirits").await?;
            // Whoever is limited like this has no skill for those.
            options.retain(|o| o != "Enchantments");
            return Ok(Some(Pick {
                parts: vec![options, spirits],
                ..Default::default()
            }));
        }
        return Ok(Some(Pick {
            options,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectattribute") {
        let options = attributes(node);
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    let mut parts: Vec<Vec<String>> = vec![];
    if let Some(node) = asked("selectattributes") {
        let picks = each(node.get("selectattribute")).into_iter();
        parts.extend(picks.map(attributes));
    }
    if asked("optionalpowers").is_some() {
        parts.push(critter::optional(&data["bonus"]));
    }
    if asked("selectquality").is_some() {
        parts.extend(grants::quality_picks(&data["bonus"]));
    }
    if parts.len() == 1 {
        return Ok(Some(Pick {
            options: parts.remove(0),
            ..Default::default()
        }));
    }
    if !parts.is_empty() {
        return Ok(Some(Pick {
            parts,
            ..Default::default()
        }));
    }
    let skill = ["selectskill", "hardwires", "activesoft"];
    if let Some(node) = skill.iter().find_map(|tag| asked(tag)) {
        // SR4 writes "knowledgeskill" and SR5 can say "False".
        let known = ["@knowledgeskills", "@knowledgeskill"].iter();
        let mut known = known.filter_map(|k| node.get(k));
        if known.any(|v| v.as_str() != Some("False")) {
            return knowledge(pool, edition, node).await.map(Some);
        }
        let all = skills::facts(pool, edition).await?.into_iter();
        let options = all.filter(|s| skill_fits(node, s)).map(|s| s.name);
        return Ok(Some(Pick {
            options: options.collect(),
            open: false,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("skillsoft") {
        return knowledge(pool, edition, node).await.map(Some);
    }
    if asked("swapskillattribute").is_some() {
        let options = ["BOD", "AGI", "REA", "STR"].map(str::to_string).to_vec();
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    // Several entries unlock them all; one with commas is a pick.
    let unlocks = asked("unlockskills").and_then(Value::as_str);
    if let Some(list) = unlocks.filter(|list| list.contains(',')) {
        return Ok(Some(Pick {
            options: list.split(',').map(|o| o.trim().to_string()).collect(),
            open: false,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectexpertise") {
        let mut all = skills::facts(pool, edition).await?.into_iter();
        let skill = all.find(|s| Some(s.name.as_str()) == node["@limittoskill"].as_str());
        return Ok(Some(Pick {
            options: skill.map(|s| s.specializations).unwrap_or_default(),
            open: true,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectskillgroup").or(asked("skillgroupdisablechoice")) {
        let all = skills::facts(pool, edition).await?.into_iter();
        let fitting = all.filter(|s| !s.group.is_empty() && skill_fits(node, s));
        let mut options: Vec<String> = fitting.map(|s| s.group).collect();
        options.sort();
        options.dedup();
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("selectpowers") {
        let pick = each(node.get("selectpower"));
        let only = pick.first().map(|p| listed(p, "@limittopowers"));
        let mut options = only.unwrap_or_default();
        if options.is_empty() {
            options = magic::names(pool, edition, "powers/powers").await?;
        }
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    if asked("selectspell").is_some() {
        return Ok(Some(Pick {
            options: magic::names(pool, edition, "spells/spells").await?,
            open: false,
            ..Default::default()
        }));
    }
    if asked("spellcategorydrain").is_some() || asked("spellcategorydamage").is_some() {
        let options = SpellCategory::ALL[..5].iter();
        let options = options.map(|c| c.name().to_string()).collect();
        return Ok(Some(Pick {
            options,
            open: false,
            ..Default::default()
        }));
    }
    if let Some(node) = asked("addspirit").or(asked("limitspiritcategory")) {
        let options = magic::names(pool, edition, "traditions/spirits").await?;
        // Several are written as "Spirit of Air, Spirit of Fire".
        let open = node.as_array().is_some_and(|all| all.len() > 1);
        return Ok(Some(Pick {
            options,
            open,
            ..Default::default()
        }));
    }
    if asked("selectsprite").is_some() {
        return Ok(Some(Pick {
            options: sprites(pool, edition).await?,
            open: false,
            ..Default::default()
        }));
    }
    if asked("actiondicepool").is_some() {
        let all = magic::names(pool, edition, "actions/actions").await?;
        let rolled = |name: &String| resonance::action_skill(name).is_some();
        return Ok(Some(Pick {
            options: all.into_iter().filter(rolled).collect(),
            open: false,
            ..Default::default()
        }));
    }
    let options = match asked("selecttext") {
        Some(node) => entries(pool, edition, node).await?,
        None => vec![],
    };
    Ok(Some(Pick {
        options,
        open: true,
        ..Default::default()
    }))
}
