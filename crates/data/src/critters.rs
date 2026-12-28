//! Critters, spirits and sprites from the game-data catalogue, made into characters.

use personafix_core::engine::{
    changed,
    critter::{FREE_SPRITE, POWER},
    expr,
    pools::SkillFacts,
};
use personafix_core::model::said::{Said, k, name, word};
use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    build::{BuildMethod, BuildSettings},
    character::CharacterDraft,
    critter::{Critter, Owner},
    edition::Edition,
    items::OwnedItem,
    magic::{ComplexForm, MagicTradition},
    skills::{KnowledgeSkill, Skill, SkillGroup, Specialization},
};
use personafix_core::say;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{self, CatalogItem, unmarked},
    grants,
    metatypes::{self, field, many},
    presents,
    shop::{self, Order},
    skills, sr6_critters,
};

pub(crate) const KIND: &str = "critters/metatypes";
const MOST_FORCE: u8 = 100;
const MATERIALIZATION: &str = "Materialization";
const TAKES_OVER: [&str; 2] = ["Possession", "Inhabitation"];

/// Skills some entries have under another name.
const SPELLED: [(&str, &str); 6] = [
    ("Infilatration", "Infiltration"),
    ("Intimidatino", "Intimidation"),
    ("shadowing", "Shadowing"),
    ("Gymanstics", "Gymnastics"),
    ("Exotic Range Weapon", "Exotic Ranged Weapon"),
    ("Conjuration", "Conjuring"),
];

/// A critter that can be made into a character.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct CritterOption {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub page: String,
    /// Its kinds, such as "Ant". Empty: there is only one.
    pub variants: Vec<String>,
    /// What to ask for: "Force", "Level", or the dice to roll, such as "2D6". "": nothing.
    pub ask: String,
    /// The highest answer.
    pub most: u8,
    /// A spirit, which can possess instead of materializing.
    pub spirit: bool,
    pub sprite: bool,
    /// SR6: powers to choose from, one for so many points of Force. 0: as many as wanted.
    pub optional: Vec<String>,
    pub force_for_power: u8,
}

/// What the player asks for.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CritterOrder {
    pub id: String,
    pub variant: Option<String>,
    /// The answer to [`CritterOption::ask`].
    pub force: u8,
    /// "Possession" or "Inhabitation"; "": it materializes.
    pub possession: String,
    pub blood_spirit: bool,
    /// Name of a lifeless thing it is in.
    pub vessel: String,
    /// A sprite nobody has registered any more.
    pub free_sprite: bool,
    /// SR4: an ordinary animal that mutated.
    pub mutant: bool,
    /// SR6: which of [`CritterOption::optional`] it has.
    pub powers: Vec<String>,
    /// Name to look for if there is no `id`, as the owner's spirits have only that.
    pub name: String,
    pub owner: Option<Owner>,
}

/// "2D6" in "2D6+3".
fn dice(text: &str) -> Option<&str> {
    let d = text.find("D6")?;
    let count = text[..d]
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |n| n + 1);
    (count < d).then(|| &text[count..d + 2])
}

/// A number of an entry, such as "(F*2)+1". The error is the text.
fn number(formula: &str, force: u8) -> DataResult<i32> {
    let plain = match dice(formula) {
        Some(rolled) => formula.replace(rolled, "F"),
        None => formula.to_string(),
    };
    let value = expr::evaluate(&plain, &[("F", f64::from(force))]);
    let value =
        value.map_err(|_| DataError::Invalid(format!("'{formula}' can't be worked out")))?;
    Ok(value.round() as i32)
}

fn small(value: i32) -> u8 {
    value.clamp(0, i32::from(u8::MAX)) as u8
}

fn read(name: &str, json: &str) -> DataResult<Value> {
    serde_json::from_str(json).map_err(|e| DataError::Invalid(format!("{name}: {e}")))
}

fn spirit(data: &Value, edition: Edition) -> bool {
    let category = field(data, "category").unwrap_or_default();
    match edition {
        Edition::SR4 => category.ends_with("Spirits"),
        Edition::SR5 | Edition::SR6 => category == "Spirits",
    }
}

fn sprite(data: &Value) -> bool {
    field(data, "category").is_some_and(|c| c.ends_with("Sprites"))
}

fn ask(data: &Value) -> (String, u8) {
    let rolled = ["essmin", "magmin"].into_iter();
    let rolled = rolled.filter_map(|k| dice(field(data, k)?)).next();
    match rolled {
        Some(rolled) => {
            let count: u8 = rolled.trim_end_matches("D6").parse().unwrap_or(1);
            (rolled.to_string(), count.saturating_mul(6))
        }
        None if data.get("forceislevels").is_some() => (k("Level").to_string(), MOST_FORCE),
        None if data.get("forcecreature").is_some() => (k("Force").to_string(), MOST_FORCE),
        None => (String::new(), 0),
    }
}

pub async fn list(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<CritterOption>> {
    if edition == Edition::SR6 {
        return sr6_critters::list(pool).await;
    }
    let mut out = vec![];
    for CatalogItem { id, name, data, .. } in catalog::listed(pool, edition, KIND).await? {
        let text = |key: &str| field(&data, key).unwrap_or_default().to_string();
        let variants = many(data.pointer("/metavariants/metavariant")).into_iter();
        let (ask, most) = ask(&data);
        out.push(CritterOption {
            id,
            category: text("category"),
            source: text("source"),
            page: text("page"),
            variants: variants
                .filter(|v| catalog::is_offered(v))
                .filter_map(|v| field(v, "name").map(str::to_string))
                .collect(),
            ask,
            most,
            spirit: spirit(&data, edition),
            sprite: sprite(&data),
            name,
            ..Default::default()
        });
    }
    Ok(out)
}

/// The lifeless things a spirit can be in.
pub async fn vessels(pool: &SqlitePool, edition: Edition) -> DataResult<Vec<String>> {
    let all = catalog::listed(pool, edition, "vessels/metatypes").await?;
    Ok(all.into_iter().map(|v| v.name).collect())
}

pub(crate) async fn vessel(pool: &SqlitePool, edition: Edition, name: &str) -> DataResult<Value> {
    Ok(shop::entry(pool, edition, "vessels/metatypes", name)
        .await?
        .1)
}

/// A power with its numbers worked out: "DV (Force+2)P" is "DV (5+2)P" at Force 5.
fn at_force(node: &Value, force: u8) -> DataResult<Value> {
    let name = node.as_str().or_else(|| field(node, "$text"));
    let mut out = json!({"$text": name.unwrap_or_default()});
    if let Some(rating) = field(node, "@rating") {
        out["@rating"] = Value::from(number(rating, force)?.to_string());
    }
    if let Some(cost) = field(node, "@cost") {
        out["@cost"] = Value::from(cost);
    }
    if let Some(select) = field(node, "@select") {
        let mut select = select.replace("Force", &force.to_string());
        if select == "F" {
            select = force.to_string();
        }
        out["@select"] = Value::from(select.replace("(F+", &format!("({force}+")));
    }
    Ok(out)
}

/// The powers a critter comes with, for what was chosen when it was made.
pub(crate) async fn powers(
    pool: &SqlitePool,
    limits: &RacialLimits,
    critter: &Critter,
) -> DataResult<Vec<Value>> {
    let edition = limits.edition;
    let mut all = metatypes::powers(pool, edition, limits.into()).await?;
    fn is(node: &Value, name: &str) -> bool {
        node.as_str().or_else(|| field(node, "$text")) == Some(name)
    }
    if !critter.possession.is_empty() {
        all.retain(|p| !is(p, MATERIALIZATION));
        if !all.iter().any(|p| is(p, &critter.possession)) {
            all.push(json!({"$text": critter.possession}));
        }
    } else if edition == Edition::SR5 && limits.category == "Spirits" {
        let some = [MATERIALIZATION].into_iter().chain(TAKES_OVER);
        if !some.into_iter().any(|name| all.iter().any(|p| is(p, name))) {
            all.push(json!({"$text": MATERIALIZATION}));
        }
    }
    if limits.category == FREE_SPRITE {
        all.push(json!({"$text": "Denial"}));
    }
    if critter.blood_spirit {
        for name in ["Energy Drain", "Fear", "Evanescence"] {
            if !all.iter().any(|p| is(p, name)) {
                all.push(json!({"$text": name}));
            }
        }
        all.push(json!({"$text": "Natural Weapon", "@select": "DV ForceP, AP 0"}));
    }
    if !critter.vessel.is_empty() {
        let vessel = vessel(pool, edition, &critter.vessel).await?;
        all.extend(
            many(vessel.pointer("/powers/power"))
                .into_iter()
                .filter(|p| p.as_str() != Some(""))
                .cloned(),
        );
        let immune = |p: &Value| is(p, "Immunity") && field(p, "@select") == Some("Normal Weapons");
        if !all.iter().any(immune) {
            all.push(json!({"$text": "Immunity", "@select": "Normal Weapons"}));
        }
    }
    all.iter().map(|p| at_force(p, critter.force)).collect()
}

/// Powers it can have some of, with their numbers worked out.
pub(crate) async fn optional(
    pool: &SqlitePool,
    limits: &RacialLimits,
    critter: &Critter,
) -> DataResult<Vec<Value>> {
    let found = metatypes::with_variant(pool, limits.edition, limits.into()).await?;
    let Some((entry, own)) = found else {
        return Ok(vec![]);
    };
    let own = own.unwrap_or_else(|| entry.clone());
    let sr4 = many(entry.pointer("/optionalpowers/power")).into_iter();
    let sr5 = many(own.pointer("/bonus/optionalpowers/optionalpower")).into_iter();
    let named = sr4.chain(sr5).filter(|p| p.as_str() != Some(""));
    named.map(|p| at_force(p, critter.force)).collect()
}

/// Attributes and their limits, read from an entry.
struct Numbers<'a> {
    own: &'a Value,
    entry: &'a Value,
    edition: Edition,
    force: u8,
}

impl Numbers<'_> {
    fn get(&self, key: &str) -> &str {
        let text = field(self.own, key).or_else(|| field(self.entry, key));
        text.filter(|t| !t.is_empty()).unwrap_or("0")
    }

    /// The value it starts with, then the limits.
    fn of(&self, code: &str) -> DataResult<(u8, (u8, u8))> {
        let least = self.get(&format!("{code}min"));
        // It has none of that attribute.
        if least == "0" && self.get(&format!("{code}max")) == "0" {
            return Ok((0, (0, 0)));
        }
        let floor = u8::from(self.force > 0 && least != "0");
        let at = |formula: &str| -> DataResult<i32> { number(formula, self.force) };
        let value = small(at(least)?).max(floor);
        let most = small(at(self.get(&format!("{code}max")))?).max(value);
        let free = field(self.entry, "name") == Some("Ally Spirit");
        Ok(match self.edition {
            // SR4 gives critters as they usually are: each can be some points better or worse.
            Edition::SR4 if !free => {
                let less = match field(self.entry, "category") {
                    Some("Mutant Critters") => 0,
                    _ => 3,
                };
                let least = value.saturating_sub(less).max(floor);
                (value, (least, value.saturating_add(3)))
            }
            _ => (value, (value, most)),
        })
    }

    /// Magic or Resonance. None: it has none.
    fn special(&self, code: &str) -> DataResult<Option<(u8, (u8, u8))>> {
        let (value, limits) = self.of(&code.to_lowercase())?;
        // Some entries have it only among what they give.
        let bonus = self.own.get("bonus").or_else(|| self.entry.get("bonus"));
        let given = ["addattribute", "enableattribute"].into_iter();
        let given = given.flat_map(|tag| many(bonus.and_then(|b| b.get(tag))));
        let given = given.into_iter().find(|a| field(a, "name") == Some(code));
        let more = match given.and_then(|a| field(a, "val")) {
            Some(formula) => small(number(formula, self.force)?),
            None => 0,
        };
        Ok(match (value, more) {
            // SR4 sprites have limits for Magic, but none of it.
            (0, 0) => None,
            (0, more) => Some((more, (limits.0, limits.1.max(more)))),
            _ => Some((value, limits)),
        })
    }
}

/// Which tabs of a character it needs.
fn tradition(bonus: &Value) -> Option<MagicTradition> {
    let tabs = many(bonus.pointer("/enabletab/name"));
    let has = |name: &str| tabs.iter().any(|t| t.as_str() == Some(name));
    if has("technomancer") {
        return Some(MagicTradition::Technomancer);
    }
    match (has("magician"), has("adept")) {
        (true, true) => Some(MagicTradition::MysticAdept),
        (true, false) => Some(MagicTradition::Magician),
        (false, true) => Some(MagicTradition::Adept),
        (false, false) => None,
    }
}

#[derive(Default)]
struct Skills {
    skills: Vec<Skill>,
    groups: Vec<SkillGroup>,
    knowledge: Vec<KnowledgeSkill>,
}

impl Skills {
    fn highest(&self) -> u8 {
        let ratings = self.skills.iter().map(|s| s.rating);
        let ratings = ratings.chain(self.groups.iter().map(|g| g.rating));
        let ratings = ratings.chain(self.knowledge.iter().map(|k| k.rating));
        ratings.max().unwrap_or(0)
    }
}

/// The skills of an entry. What the game data doesn't know is noted.
fn read_skills(
    list: &Value,
    facts: &[SkillFacts],
    force: u8,
    notes: &mut Vec<Said>,
) -> DataResult<Skills> {
    let mut out = Skills::default();
    let name = |node: &Value| {
        let name = node.as_str().or_else(|| field(node, "$text"));
        let name = name.unwrap_or_default();
        let known = SPELLED.iter().find(|(wrong, _)| *wrong == name);
        known.map_or(name, |(_, right)| right).to_string()
    };
    // Even a weak spirit has every skill of its kind.
    let floor = u8::from(force > 0);
    let rating = |node: &Value| -> DataResult<u8> {
        let rating = number(field(node, "@rating").unwrap_or("0"), force)?;
        Ok(small(rating).max(floor))
    };
    let special = |node: &Value| -> Vec<Specialization> {
        let spec = field(node, "@spec").filter(|s| !s.is_empty()).into_iter();
        spec.map(|name| Specialization {
            name: name.to_string(),
            bonus: 2,
            free: true,
            ..Default::default()
        })
        .collect()
    };
    for (node, group) in many(list.get("skill"))
        .into_iter()
        .map(|n| (n, false))
        .chain(many(list.get("group")).into_iter().map(|n| (n, true)))
    {
        let name = name(node);
        let rating = rating(node)?;
        let members: Vec<&SkillFacts> = facts
            .iter()
            .filter(|f| !f.knowledge && f.group == name)
            .collect();
        if group && !members.is_empty() {
            let mut categories: Vec<String> = members.iter().map(|f| f.category.clone()).collect();
            categories.sort();
            categories.dedup();
            out.groups.push(SkillGroup {
                name,
                skills: members.iter().map(|f| f.name.clone()).collect(),
                rating,
                categories,
                ..Default::default()
            });
            continue;
        }
        let Some(fact) = facts.iter().find(|f| !f.knowledge && f.name == name) else {
            notes.push(say!("The game data has no skill {name}", name));
            continue;
        };
        let mut specializations = special(node);
        let subject = field(node, "@select").unwrap_or_default();
        if fact.exotic && !subject.is_empty() {
            specializations.insert(
                0,
                Specialization {
                    name: subject.to_string(),
                    bonus: 0,
                    free: true,
                    ..Default::default()
                },
            );
        }
        let id = match (fact.exotic, specializations.first()) {
            (true, Some(what)) => format!("{name} ({})", what.name),
            _ => name.clone(),
        };
        out.skills.push(Skill {
            id,
            name,
            linked_attribute: fact.attribute.clone(),
            group: Some(fact.group.clone()).filter(|g| !g.is_empty()),
            rating,
            specializations,
            category: fact.category.clone(),
            exotic: fact.exotic,
            ..Default::default()
        });
    }
    for node in many(list.get("knowledge")) {
        out.knowledge.push(KnowledgeSkill {
            name: name(node),
            category: field(node, "@category").unwrap_or_default().to_string(),
            rating: rating(node)?,
            specializations: special(node),
            ..Default::default()
        });
    }
    Ok(out)
}

/// Its programs in SR4, or its complex forms.
async fn forms(
    pool: &SqlitePool,
    edition: Edition,
    data: &Value,
    force: u8,
    notes: &mut Vec<Said>,
) -> DataResult<Vec<ComplexForm>> {
    let kind = match edition {
        Edition::SR4 => "programs/programs",
        _ => "complexforms/complexforms",
    };
    let mut out = vec![];
    for (n, node) in many(data.pointer("/complexforms/complexform"))
        .into_iter()
        .enumerate()
    {
        let name = node.as_str().or_else(|| field(node, "$text"));
        let entry = match shop::entry(pool, edition, kind, name.unwrap_or_default()).await {
            Ok((_, entry)) => entry,
            Err(e) => {
                notes.push(e.problem()?);
                continue;
            }
        };
        let mut form =
            ComplexForm::new(format!("critter:form{n}"), entry).map_err(DataError::Invalid)?;
        if let Some(rating) = field(node, "@rating").filter(|_| edition == Edition::SR4) {
            form.rating = small(number(rating, force)?).max(1);
        }
        form.choice = field(node, "@select").unwrap_or_default().to_string();
        if let (Some(option), Some(data)) = (field(node, "@option"), &mut form.data) {
            let rating = field(node, "@optionrating").unwrap_or("0");
            data["options"] = json!([{
                "name": option,
                "rating": number(rating, force)?,
                "choice": field(node, "@optionselect").unwrap_or_default(),
            }]);
        }
        out.push(form);
    }
    Ok(out)
}

/// Its programs and implants, which cost it nothing.
async fn belongings(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    data: &Value,
    force: u8,
    notes: &mut Vec<Said>,
) -> DataResult<Vec<OwnedItem>> {
    let mut out = vec![];
    let gear = many(data.pointer("/gears/gear")).into_iter();
    let gear = gear.map(|n| ("gear/gears", n));
    let ware = many(data.pointer("/biowares/bioware")).into_iter();
    let ware = ware.map(|n| ("bioware/biowares", n));
    for (n, (kind, node)) in gear.chain(ware).enumerate() {
        let name = node.as_str().or_else(|| field(node, "$text"));
        let mut order = Order::of(kind, name.unwrap_or_default());
        order.choice = field(node, "@select").unwrap_or_default().to_string();
        if let Some(rating) = field(node, "@rating") {
            order.rating = small(number(rating, force)?).max(1);
        }
        match presents::make(pool, draft, &format!("critter:item{n}"), &order, &[]).await {
            Ok(mut item) => {
                // The entry's Essence is what is left with them.
                if item.data.get("ess").is_some() {
                    item.data["ess"] = Value::from("0");
                }
                out.push(item);
            }
            Err(e) => notes.push(e.problem()?),
        }
    }
    Ok(out)
}

/// The critter as a character, and what couldn't be given to it.
pub async fn build(
    pool: &SqlitePool,
    edition: Edition,
    order: &CritterOrder,
) -> DataResult<(CharacterDraft, Vec<Said>)> {
    if edition == Edition::SR6 {
        return sr6_critters::build(pool, order).await;
    }
    let row: Option<(String, String, String)> = sqlx::query_as(
        // Some spirits of traditions leave out what they are.
        "SELECT id, name, data_json FROM catalog WHERE edition = ? AND kind = ? \
         AND (id = ? OR (? = '' AND name IN (?, ? || ' Spirit'))) ORDER BY rowid",
    )
    .bind(edition.to_string())
    .bind(KIND)
    .bind(&order.id)
    .bind(&order.id)
    .bind(&order.name)
    .bind(&order.name)
    .fetch_optional(pool)
    .await?;
    let Some((id, name, json)) = row else {
        let what = [&order.name, &order.id].into_iter().find(|w| !w.is_empty());
        return Err(no_critter(what.map_or("", String::as_str)));
    };
    let entry = unmarked(read(&name, &json)?);
    let (asked, most) = ask(&entry);
    let force = match asked.as_str() {
        "" => 0,
        what if order.force == 0 || order.force > most => {
            return Err(say!(
                "{name}: {what} must be from 1 to {most}",
                name = self::name(KIND, &name),
                what = word(what),
                most
            )
            .into());
        }
        _ => order.force,
    };
    let is_spirit = spirit(&entry, edition);
    let takes_over = TAKES_OVER.contains(&order.possession.as_str());
    if !(order.possession.is_empty() || is_spirit && takes_over)
        || (order.blood_spirit && !(is_spirit && edition == Edition::SR4))
        || (!order.vessel.is_empty() && !is_spirit)
        || (order.free_sprite && !sprite(&entry))
    {
        return Err(say!(
            "{name} can't be made that way",
            name = self::name(KIND, &name)
        )
        .into());
    }
    let own = match &order.variant {
        None => &entry,
        Some(variant) => many(entry.pointer("/metavariants/metavariant"))
            .into_iter()
            .find(|v| field(v, "name") == Some(variant))
            .ok_or_else(|| {
                DataError::from(say!(
                    "There is no {name} ({variant})",
                    name = self::name(KIND, &name),
                    variant = self::name("", variant)
                ))
            })?,
    };

    let numbers = Numbers {
        own,
        entry: &entry,
        edition,
        force,
    };
    let mut attributes = Attributes {
        essence: number(numbers.get("essmax"), force)?.max(0) * 100,
        ..Default::default()
    };
    let mut limits = RacialLimits {
        most_initiative: None,
        animal: None,
        metatype: Metatype::from(name.as_str()),
        edition,
        body: (0, 0),
        agility: (0, 0),
        reaction: (0, 0),
        strength: (0, 0),
        willpower: (0, 0),
        logic: (0, 0),
        intuition: (0, 0),
        charisma: (0, 0),
        edge: (0, 0),
        metavariant: order.variant.clone(),
        category: match order.free_sprite {
            true => FREE_SPRITE.to_string(),
            false => field(&entry, "category").unwrap_or_default().to_string(),
        },
        cost: 0,
        priority: vec![],
        bonus: own.get("bonus").filter(|b| b.is_object()).cloned(),
        critter: None,
        depth: None,
    };
    for (code, value, range) in [
        ("bod", &mut attributes.body, &mut limits.body),
        ("agi", &mut attributes.agility, &mut limits.agility),
        ("rea", &mut attributes.reaction, &mut limits.reaction),
        ("str", &mut attributes.strength, &mut limits.strength),
        ("wil", &mut attributes.willpower, &mut limits.willpower),
        ("log", &mut attributes.logic, &mut limits.logic),
        ("int", &mut attributes.intuition, &mut limits.intuition),
        ("cha", &mut attributes.charisma, &mut limits.charisma),
        ("edg", &mut attributes.edge, &mut limits.edge),
    ] {
        (*value, *range) = numbers.of(code)?;
    }
    // Which ones is chosen later, one by one.
    let optional = limits.bonus.as_mut().and_then(Value::as_object_mut);
    let optional = optional.and_then(|b| b.remove("optionalpowers"));
    let optional_powers = optional.map(|o| field(&o, "@count").unwrap_or("1").to_string());
    let magic = numbers.special("MAG")?;
    let resonance = numbers.special("RES")?;
    attributes.magic = magic.map(|(value, _)| value);
    attributes.resonance = resonance.map(|(value, _)| value);
    if edition == Edition::SR5 {
        let depth = numbers.special("DEP")?;
        attributes.depth = depth.map(|(value, _)| value);
        limits.depth = depth.map(|(_, range)| range);
    }
    if !order.vessel.is_empty() {
        let vessel = vessel(pool, edition, &order.vessel).await?;
        inhabit(&vessel, edition, &mut attributes, &mut limits)?;
    }

    let mut notes = vec![];
    let facts = skills::facts(pool, edition).await?;
    let list = own.get("skills").or_else(|| entry.get("skills"));
    let read = read_skills(list.unwrap_or(&Value::Null), &facts, force, &mut notes)?;
    let initiative = match sprite(&entry) {
        true => Some(small(number(numbers.get("inimax"), force)?)),
        false => None,
    };
    if edition == Edition::SR4 && !sprite(&entry) && order.vessel.is_empty() {
        limits.most_initiative = most_initiative(|field| Some(numbers.get(field)), force)?;
    }
    limits.critter = Some(Critter {
        catalog_id: id,
        force,
        most_skill: most_skill(force, read.highest()),
        magic: magic.map(|(_, range)| range),
        resonance: resonance.map(|(_, range)| range),
        initiative,
        optional_powers: optional_powers.unwrap_or_default(),
        possession: order.possession.clone(),
        blood_spirit: order.blood_spirit,
        vessel: order.vessel.clone(),
        owner: order.owner.clone(),
        sr6: None,
        mutates_from: None,
        intuition_lost: 0,
    });
    let magic_tradition = limits.bonus.as_ref().and_then(tradition);
    let called = match &order.variant {
        Some(variant) => format!("{name} ({variant})"),
        None => name,
    };
    let mut draft = CharacterDraft {
        name: called,
        edition,
        metatype: limits.metatype.clone(),
        racial_limits: Some(limits),
        build: Some(BuildSettings {
            method: match edition {
                Edition::SR4 => BuildMethod::BuildPoints,
                Edition::SR5 | Edition::SR6 => BuildMethod::Karma,
            },
            points: 0,
            ..BuildSettings::standard(edition)
        }),
        purchases: Default::default(),
        attributes,
        skills: read.skills,
        skill_groups: read.groups,
        knowledge_skills: read.knowledge,
        qualities: vec![],
        augmentations: vec![],
        spells: vec![],
        adept_powers: vec![],
        complex_forms: vec![],
        contacts: vec![],
        weapons: vec![],
        armor: vec![],
        gear: vec![],
        vehicles: vec![],
        items: vec![],
        priority_selection: None,
        magic_tradition,
        tradition_name: None,
        creation_points_spent: 0,
        nuyen_spent: 0,
    };
    let forms_of = match own.get("complexforms") {
        Some(_) => own,
        None => &entry,
    };
    draft.complex_forms = forms(pool, edition, forms_of, force, &mut notes).await?;
    let points = changed::skill_points(&draft.as_base());
    if let Some(limits) = &mut draft.racial_limits {
        if order.mutant && edition == Edition::SR4 && limits.category == "Mundane Critters" {
            changed::make_mutant(limits, &draft.attributes);
        }
        changed::starts_mutating(limits, points);
    }
    draft.items = belongings(pool, &draft, &entry, force, &mut notes).await?;
    let essence = draft.essence().essence.as_f64();
    notes.extend(grants::settle(pool, &mut draft, essence).await?);
    Ok((draft, notes))
}

/// The power that spirits in a body and cyberzombies have.
pub async fn immunity(pool: &SqlitePool, character: &CharacterDraft) -> DataResult<OwnedItem> {
    let mut order = Order::of(POWER, "Immunity");
    order.choice = changed::NORMAL_WEAPONS.to_string();
    presents::make(pool, character, "changed:immunity", &order, &[]).await
}

/// The powers and the lifestyle that a cyberzombie gets, as far as it doesn't have them.
pub async fn zombie_items(
    pool: &SqlitePool,
    character: &CharacterDraft,
) -> DataResult<Vec<OwnedItem>> {
    let mut out = vec![];
    for (kind, name) in [
        (POWER, "Dual Natured"),
        ("lifestyles/lifestyles", "Cyberzombie Lifestyle Addition"),
    ] {
        if !character.items.iter().any(|i| i.name == name) {
            let (id, order) = (format!("changed:{name}"), Order::of(kind, name));
            out.push(presents::make(pool, character, &id, &order, &[]).await?);
        }
    }
    if !character.items.iter().any(changed::is_immune) {
        out.push(immunity(pool, character).await?);
    }
    Ok(out)
}

/// Only what has a Force can raise all skills to its best one.
fn most_skill(force: u8, highest: u8) -> u8 {
    match force {
        0 => 0,
        _ => highest.max(force),
    }
}

/// What Chummer's files of critters don't say. `magic` and `resonance` are the values and limits
/// they have. None: the game data doesn't have this critter.
pub async fn from_file(
    pool: &SqlitePool,
    limits: &RacialLimits,
    magic: Option<(u8, (u8, u8))>,
    resonance: Option<(u8, (u8, u8))>,
    highest: u8,
) -> DataResult<Option<(Critter, Option<Value>)>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT id, data_json FROM catalog WHERE edition = ? AND kind = ? AND name = ? \
         ORDER BY rowid",
    )
    .bind(limits.edition.to_string())
    .bind(KIND)
    .bind(limits.metatype.name())
    .fetch_all(pool)
    .await?;
    let mut all = vec![];
    for (id, json) in rows {
        all.push((id, unmarked(read(limits.metatype.name(), &json)?)));
    }
    let same = |(_, data): &&(String, Value)| field(data, "category") == Some(&limits.category);
    let Some((id, entry)) = all.iter().find(same).or(all.first()) else {
        return Ok(None);
    };
    // Magic or Resonance is what its Force was.
    let force = match ask(entry).0.as_str() {
        "" => 0,
        _ => magic.or(resonance).map_or(0, |(value, _)| value),
    };
    let variants = many(entry.pointer("/metavariants/metavariant"));
    let own = limits.metavariant.as_deref();
    let own = variants
        .into_iter()
        .find(|v| own.is_some() && field(v, "name") == own);
    let mut bonus = own.unwrap_or(entry).get("bonus").cloned();
    let optional = bonus.as_mut().and_then(Value::as_object_mut);
    let optional = optional.and_then(|b| b.remove("optionalpowers"));
    let initiative = field(entry, "inimax").filter(|_| sprite(entry));
    let initiative = initiative.map(|i| number(i, force)).transpose()?;
    let critter = Critter {
        catalog_id: id.clone(),
        force,
        most_skill: self::most_skill(force, highest),
        magic: magic.map(|(_, range)| range),
        resonance: resonance.map(|(_, range)| range),
        initiative: initiative.map(small),
        optional_powers: optional
            .map(|o| field(&o, "@count").unwrap_or("1").to_string())
            .unwrap_or_default(),
        ..Default::default()
    };
    Ok(Some((critter, bonus.filter(Value::is_object))))
}

/// What being in a lifeless thing does to a spirit's body.
fn inhabit(
    vessel: &Value,
    edition: Edition,
    attributes: &mut Attributes,
    limits: &mut RacialLimits,
) -> DataResult<()> {
    let magic = i32::from(attributes.magic.unwrap_or(0));
    for (code, value, range) in [
        ("bodmin", &mut attributes.body, &mut limits.body),
        ("agimin", &mut attributes.agility, &mut limits.agility),
        ("reamin", &mut attributes.reaction, &mut limits.reaction),
        ("strmin", &mut attributes.strength, &mut limits.strength),
    ] {
        let of_vessel = number(field(vessel, code).unwrap_or("0"), 0)?;
        let more = match edition {
            Edition::SR4 => {
                *value = small((magic + of_vessel).max(1));
                of_vessel
            }
            _ => {
                let half = (magic + 1) / 2;
                *value = small(i32::from(*value) + half);
                half
            }
        };
        let moved = |limit: u8| small((i32::from(limit) + more).max(1));
        // The limits stay around what it has.
        *range = (moved(range.0).min(*value), moved(range.1).max(*value));
    }
    let gives = vessel.get("bonus").and_then(Value::as_object);
    let mine = limits.bonus.get_or_insert_with(|| json!({}));
    for (tag, value) in gives.into_iter().flatten() {
        mine[tag] = value.clone();
    }
    Ok(())
}

/// The most Initiative there can be (SR4A p. 81). `field` finds a number of the entry.
pub(crate) fn most_initiative<'a>(
    field: impl Fn(&str) -> Option<&'a str>,
    force: u8,
) -> DataResult<Option<u8>> {
    let mut most = 0;
    // Some animals have an augmented maximum below the natural one.
    for name in ["inimax", "iniaug"] {
        most = most.max(number(field(name).unwrap_or("0"), force)?);
    }
    Ok((most > 0).then(|| small(most)))
}

pub(crate) fn no_critter(name: &str) -> DataError {
    let name = self::name(KIND, name);
    say!("The game data has no critter '{name}'", name).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_worked_out_from_force_or_dice() {
        for (formula, force, value) in [
            ("F", 5, 5),
            ("F-2", 1, -1),
            ("(F*2)+1", 4, 9),
            ("F/2", 5, 3),
            ("7", 0, 7),
            ("2D6-1", 7, 6),
            ("6+1D6", 3, 9),
        ] {
            assert_eq!(number(formula, force).unwrap(), value, "{formula}");
        }
        assert!(number("lots", 3).is_err());
        assert_eq!(dice("6+1D6"), Some("1D6"));
        assert_eq!(dice("F+1"), None);
    }

    #[test]
    fn attacks_are_worked_out_from_force() {
        let node =
            json!({"$text": "X", "@rating": "F/2", "@select": "Fist: DV (Force+2)P, AP -Force"});
        let now = at_force(&node, 6).unwrap();
        assert_eq!(now["@rating"], "3");
        assert_eq!(now["@select"], "Fist: DV (6+2)P, AP -6");
        assert_eq!(at_force(&json!("Fear"), 6).unwrap()["$text"], "Fear");
    }

    #[test]
    fn sr4_critters_can_be_three_points_off() {
        let of = |json: Value, edition, force| {
            Numbers {
                own: &json,
                entry: &json,
                edition,
                force,
            }
            .of("bod")
            .unwrap()
        };
        let beast = json!({"bodmin": "8", "bodmax": "9"});
        assert_eq!(of(beast.clone(), Edition::SR4, 0), (8, (5, 11)));
        assert_eq!(of(beast, Edition::SR5, 0), (8, (8, 9)));
        let weak = json!({"bodmin": "F-2", "bodmax": "F-2"});
        assert_eq!(of(weak.clone(), Edition::SR4, 1), (1, (1, 4)));
        assert_eq!(of(weak, Edition::SR5, 1), (1, (1, 1)));
        let none = json!({"bodmin": "0", "bodmax": "0"});
        assert_eq!(of(none, Edition::SR4, 3), (0, (0, 0)));
        let ally = json!({"name": "Ally Spirit", "bodmin": "1", "bodmax": "F"});
        assert_eq!(of(ally, Edition::SR4, 4), (1, (1, 4)));
    }
}
