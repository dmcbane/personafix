//! Animals, spirits and dragons of the SR6 books as characters.

use personafix_core::engine::{expr, sr6_matrix::emerged};
use personafix_core::model::said::{self, Said, k, word};
use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    build::BuildSettings,
    character::CharacterDraft,
    critter::{Critter, Sr6Critter},
    edition::Edition,
    magic::MagicTradition,
    skills::{Skill, Specialization},
};
use personafix_core::say;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::{is_offered, unmarked},
    critters::{self, CritterOption, CritterOrder, KIND},
    skills,
    sr6::{load, settle, text, wrong},
};

const SPIRITS: &str = "traditions/spirits";
const SPRITES: &str = "streams/spirits";
const POWERS: &str = "critterpowers/powers";
const MOST_FORCE: u8 = 100;

fn invalid(message: String) -> DataError {
    DataError::Invalid(message)
}

/// Animals, then spirits and sprites. Those that aren't in the books are left out.
async fn entries(pool: &SqlitePool) -> DataResult<Vec<Value>> {
    let mut all = load(pool, KIND).await?;
    all.extend(load(pool, SPIRITS).await?);
    all.extend(load(pool, SPRITES).await?);
    all.retain(|e| e["notInBook"] != true);
    Ok(all)
}

fn is_spirit(entry: &Value) -> bool {
    text(entry, "category") == "Spirits"
}

fn is_sprite(entry: &Value) -> bool {
    text(entry, "category") == "Sprites"
}

/// The names in a list.
fn names<'a>(entry: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let all = entry[field].as_array().into_iter().flatten();
    all.filter_map(Value::as_str)
}

pub async fn list(pool: &SqlitePool) -> DataResult<Vec<CritterOption>> {
    let all = entries(pool).await?;
    let options = all.iter().filter(|e| is_offered(e)).map(|e| {
        let spirit = is_spirit(e);
        let (ask, most) = match (spirit, text(e, "ask")) {
            (true, _) => (k("Force"), MOST_FORCE),
            _ if is_sprite(e) => (k("Level"), MOST_FORCE),
            (false, "") => ("", 0),
            (false, dice) => (dice, 12),
        };
        let optional = names(
            e,
            if spirit {
                "optionalPowerList"
            } else {
                "optional"
            },
        );
        CritterOption {
            id: text(e, "id").to_string(),
            name: text(e, "name").to_string(),
            category: text(e, "category").to_string(),
            source: text(e, "source").to_string(),
            page: text(e, "page").to_string(),
            ask: ask.to_string(),
            most,
            optional: optional.map(str::to_string).collect(),
            // p. 147
            force_for_power: if spirit { 3 } else { 0 },
            sprite: is_sprite(e),
            ..Default::default()
        }
    });
    Ok(options.collect())
}

/// A number of an entry, which can be a formula with the Force.
fn number(entry: &Value, value: &Value, force: u8) -> DataResult<i32> {
    if let Some(n) = value.as_i64().and_then(|n| i32::try_from(n).ok()) {
        return Ok(n);
    }
    let formula = value.as_str().unwrap_or_default();
    let found = expr::evaluate(formula, &[("F", f64::from(force))]);
    let found = found.map_err(|e| invalid(format!("{}: {e}", text(entry, "name"))))?;
    Ok(found.ceil() as i32)
}

/// "Engulf (Air)" as the power and what it is for.
fn split(name: &str) -> (&str, &str) {
    let parts = name.split_once(" (");
    parts.map_or((name, ""), |(name, rest)| {
        (name, rest.trim_end_matches(')'))
    })
}

/// "(F + 2)S + more" as the damage, its type, and what else it does.
fn damage(attack: &Value, force: u8) -> DataResult<(i32, String, String)> {
    let printed = text(attack, "damageText").replace("Force", "F");
    let end = printed.rfind(')').map_or(0, |i| i + 1);
    let (formula, rest) = printed.split_at(end);
    let kind: String = rest.chars().take(1).collect();
    if !matches!(kind.as_str(), "P" | "S") {
        return Err(wrong(attack, "damageText"));
    }
    let more = rest[1..].trim_start_matches([' ', '+']).to_string();
    Ok((number(attack, &json!(formula), force)?, kind, more))
}

/// An attack as a weapon that is part of the body.
fn weapon(entry: &Value, attack: &Value, force: u8) -> DataResult<Value> {
    let (value, kind, more) = match attack.get("damageValue") {
        Some(value) => {
            let kind = text(attack, "damageType").to_string();
            (number(attack, value, force)?, kind, String::new())
        }
        None => damage(attack, force)?,
    };
    let mut ratings = vec![];
    let printed = attack["attackRatings"].as_array();
    for rating in printed.ok_or_else(|| wrong(attack, "attackRatings"))? {
        ratings.push(match rating.is_null() {
            true => Value::Null,
            false => number(attack, rating, force)?.max(0).into(),
        });
    }
    let mut out = json!({
        "name": attack["name"], "category": "Close Combat",
        "source": entry["source"], "page": entry["page"],
        "damageValue": value, "damageType": kind, "attackRatings": ratings,
        "rules": {"skill": "Close Combat", "specialization": "Unarmed Combat"},
    });
    if !more.is_empty() {
        out["play"] = json!({"lines": [{"at": ["Attacks"], "text": format!("Also {more}")}]});
    }
    Ok(out)
}

/// The critter's entry with all it comes with in `racialQualities`, for the Force it has.
pub(crate) async fn entry(pool: &SqlitePool, critter: &Critter) -> DataResult<Option<Value>> {
    let all = entries(pool).await?;
    let found = all.into_iter().find(|e| e["id"] == critter.catalog_id);
    let Some(mut entry) = found.map(unmarked) else {
        return Ok(None);
    };
    let powers = load(pool, POWERS).await?;
    let qualities = load(pool, "qualities/qualities").await?;
    let mut own = vec![];
    if let Some(all) = entry["comesWith"].as_array() {
        own.extend(all.iter().cloned());
    }
    if is_sprite(&entry) {
        let powers = entry["powers"].as_array();
        for power in powers.ok_or_else(|| wrong(&entry, "powers"))? {
            own.push(sprite_power(power));
        }
        entry["racialQualities"] = own.into();
        return Ok(Some(entry));
    }
    let chosen = critter.sr6.iter().flat_map(|c| &c.powers);
    let chosen = chosen.map(String::as_str);
    for printed in names(&entry, "powerList").chain(chosen) {
        let (name, detail) = split(printed);
        let power = powers.iter().find(|p| p["name"] == name);
        own.push(json!({
            "name": name, "detail": detail,
            "powerId": power.map_or(&Value::Null, |p| &p["id"]),
        }));
    }
    for attack in entry["attacks"].as_array().into_iter().flatten() {
        let weapon = weapon(&entry, attack, critter.force);
        match own.iter_mut().find(|q| q["name"] == attack["name"]) {
            // Magic is rolled for it instead of a skill, as its entry says.
            Some(power) if text(power, "name") == "Elemental Attack" => {}
            Some(power) => power["weapon"] = weapon?,
            // Only those who chose the power have it.
            None if text(attack, "name") == "Elemental Attack" => {}
            None => own.push(json!({
                "name": attack["name"], "weapon": weapon?, "rules": {"plain": true},
            })),
        }
    }
    for weakness in names(&entry, "weaknessList") {
        let (name, detail) = split(weakness);
        let known = qualities.iter().find(|q| split(text(q, "name")).0 == name);
        own.push(match known {
            Some(q) => json!({"name": name, "detail": detail, "qualityId": q["id"]}),
            None => json!({"name": name, "detail": detail, "play": {
                "lines": [{"at": ["Damage"], "text": format!("{name}: {detail}")}]}}),
        });
    }
    let pace = match text(&entry, "movement") {
        "" => {
            let field = |name: &str| entry[name].as_i64().ok_or_else(|| wrong(&entry, name));
            let (walk, sprint) = (field("walkM")?, field("sprintM")?);
            format!("{walk}/{sprint}/+{}", field("sprintPerHitM")?)
        }
        printed => printed.to_string(),
    };
    own.push(json!({"name": "Movement", "detail": pace}));
    entry["racialQualities"] = own.into();
    Ok(Some(entry))
}

/// What a sprite can do, with the test for it. It moves nowhere and strikes nobody.
fn sprite_power(power: &Value) -> Value {
    let test = match (text(power, "test"), text(power, "against")) {
        ("", _) => String::new(),
        (test, "") => format!("{test}: "),
        (test, against) => format!("{test} vs. {against}: "),
    };
    let line = format!("{test}{}", text(power, "summary"));
    json!({"name": power["name"], "play": {"lines": [{"at": ["Matrix"], "text": line}]}})
}

/// The skills with their ranks and specializations.
async fn read_skills(pool: &SqlitePool, entry: &Value, force: u8) -> DataResult<Vec<Skill>> {
    let facts = skills::facts(pool, Edition::SR6).await?;
    let mut all: Vec<(&str, u8, &str)> = vec![];
    for skill in entry["skills"].as_array().into_iter().flatten() {
        let rank = crate::sr6::number(skill, "rating")?;
        all.push((text(skill, "name"), rank, text(skill, "specialization")));
    }
    for printed in names(entry, "skillList") {
        let (name, special) = split(printed);
        all.push((name, force, special));
    }
    let made = all.into_iter().map(|(name, rating, special)| {
        // Spirits have it under a name that no skill has (p. 94, 148).
        let name = match name {
            "Exotic Ranged Weapon" => "Exotic Weapons",
            name => name,
        };
        let known = facts.iter().find(|f| !f.knowledge && f.name == name);
        let fact = known.ok_or_else(|| invalid(format!("The game data has no skill {name}")))?;
        let special = Some(special).filter(|s| !s.is_empty());
        let special = special.map(|name| Specialization {
            name: name.to_string(),
            bonus: 2,
            free: true,
            ..Default::default()
        });
        Ok(Skill {
            id: fact.name.clone(),
            name: fact.name.clone(),
            linked_attribute: fact.attribute.clone(),
            rating,
            specializations: special.into_iter().collect(),
            category: fact.category.clone(),
            ..Default::default()
        })
    });
    made.collect()
}

/// The dice in "... + 2D6".
fn dice(entry: &Value) -> DataResult<u8> {
    let printed = text(entry, "initiative");
    let count = printed.strip_suffix("D6").and_then(|p| p.chars().last());
    let count = count.and_then(|c| c.to_digit(10));
    count
        .map(|n| n as u8)
        .ok_or_else(|| wrong(entry, "initiative"))
}

/// The critter as a character, and what couldn't be given to it.
pub async fn build(
    pool: &SqlitePool,
    order: &CritterOrder,
) -> DataResult<(CharacterDraft, Vec<Said>)> {
    let options = list(pool).await?;
    let wanted = |o: &&CritterOption| match order.id.as_str() {
        "" => o.name == order.name,
        id => o.id == id,
    };
    let option = options.iter().find(wanted).ok_or_else(|| {
        let what = if order.id.is_empty() {
            &order.name
        } else {
            &order.id
        };
        critters::no_critter(what)
    })?;
    let name = &option.name;
    let force = match option.ask.as_str() {
        "" => 0,
        what if !(1..=option.most).contains(&order.force) => {
            return Err(say!(
                "{name}: {what} must be from 1 to {most}",
                name = said::name("", name),
                what = word(what),
                most = option.most
            )
            .into());
        }
        _ => order.force,
    };
    let unknown = order.powers.iter().find(|p| !option.optional.contains(p));
    if let Some(power) = unknown {
        return Err(say!(
            "{name} can't have {power}",
            name = said::name("", name),
            power = said::name(POWERS, power)
        )
        .into());
    }
    let per = option.force_for_power;
    if per > 0 && order.powers.len() > usize::from(force / per) {
        let most = force / per;
        return Err(say!(
            "{name} can have {most} optional powers at Force {force}",
            name = said::name("", name),
            most,
            force
        )
        .into());
    }
    let mut critter = Critter {
        catalog_id: option.id.clone(),
        force,
        owner: order.owner.clone(),
        sr6: Some(Sr6Critter {
            powers: order.powers.clone(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let entry = entry(pool, &critter).await?;
    let entry = entry.ok_or_else(|| critters::no_critter(name))?;
    let spirit = per > 0;
    if option.sprite {
        return sprite(pool, option, entry, critter).await;
    }
    if let Some(sr6) = &mut critter.sr6 {
        (sr6.initiative_dice, sr6.major_actions) = match spirit {
            true => (dice(&entry)?, 1),
            false => (
                crate::sr6::number(&entry, "initiativeDice")?,
                crate::sr6::number(&entry, "majorActions")?,
            ),
        };
        let one = if spirit { "Willpower" } else { "Body" };
        sr6.monitor = match entry["monitors"] == 2 {
            true => String::new(),
            false => one.to_string(),
        };
    }

    let printed = if spirit { &entry } else { &entry["attributes"] };
    // p. 147: no attribute of a spirit is below 1.
    let least = i32::from(spirit);
    let read = |code: &str| -> DataResult<u8> {
        let value = number(&entry, &printed[code], force)?.max(least);
        u8::try_from(value).map_err(|_| wrong(&entry, code))
    };
    let magic = match printed.get("mag") {
        Some(_) => Some(read("mag")?),
        None => None,
    };
    let attributes = Attributes {
        body: read("bod")?,
        agility: read("agi")?,
        reaction: read("rea")?,
        strength: read("str")?,
        willpower: read("wil")?,
        logic: read("log")?,
        intuition: read("int")?,
        charisma: read("cha")?,
        essence: i32::from(read("ess")?) * 100,
        magic,
        ..Default::default()
    };
    critter.magic = magic.map(|m| (m, m));
    finish(pool, option, &entry, critter, attributes).await
}

/// A sprite: it has a mind, Resonance and what it is in the Matrix, and no body (p. 191-194).
async fn sprite(
    pool: &SqlitePool,
    option: &CritterOption,
    entry: Value,
    mut critter: Critter,
) -> DataResult<(CharacterDraft, Vec<Said>)> {
    let level = critter.force;
    let read = |field: &str| {
        let found = emerged::formula(text(&entry, field), level.into());
        found.map_err(|problem| {
            DataError::from(say!(
                "{name}: {problem}",
                name = said::name("", &option.name),
                problem
            ))
        })
    };
    let (initiative, dice) = read("initiative")?;
    let small = |value: i32, field| u8::try_from(value).map_err(|_| wrong(&entry, field));
    critter.initiative = Some(small(initiative, "initiative")?);
    if let Some(sr6) = &mut critter.sr6 {
        sr6.initiative_dice = small(dice, "initiative")?;
        sr6.major_actions = 1;
        sr6.monitor = "Matrix".to_string();
        for field in ["attack", "sleaze", "dataProcessing", "firewall"] {
            sr6.matrix.push(read(field)?.0.max(0));
        }
    }
    let resonance = small(read("res")?.0, "res")?;
    critter.resonance = Some((resonance, resonance));
    let attributes = Attributes {
        willpower: level,
        logic: level,
        intuition: level,
        charisma: level,
        resonance: Some(resonance),
        ..Default::default()
    };
    finish(pool, option, &entry, critter, attributes).await
}

async fn finish(
    pool: &SqlitePool,
    option: &CritterOption,
    entry: &Value,
    critter: Critter,
    attributes: Attributes,
) -> DataResult<(CharacterDraft, Vec<Said>)> {
    let (name, force) = (&option.name, critter.force);
    let a = &attributes;
    let only = |value: u8| (value, value);
    let limits = RacialLimits {
        most_initiative: None,
        animal: None,
        metatype: Metatype::from(name.as_str()),
        edition: Edition::SR6,
        body: only(a.body),
        agility: only(a.agility),
        reaction: only(a.reaction),
        strength: only(a.strength),
        willpower: only(a.willpower),
        logic: only(a.logic),
        intuition: only(a.intuition),
        charisma: only(a.charisma),
        edge: (0, 0),
        metavariant: None,
        category: option.category.clone(),
        cost: 0,
        priority: vec![],
        bonus: None,
        critter: Some(critter),
        depth: None,
    };
    let skills = read_skills(pool, entry, force).await?;
    let casts = skills.iter().any(|s| s.linked_attribute == "MAG");
    let mut draft = CharacterDraft {
        name: name.clone(),
        edition: Edition::SR6,
        metatype: limits.metatype.clone(),
        racial_limits: Some(limits),
        build: Some(BuildSettings::standard(Edition::SR6)),
        purchases: Default::default(),
        attributes,
        skills,
        skill_groups: vec![],
        knowledge_skills: vec![],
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
        magic_tradition: casts.then_some(MagicTradition::Magician),
        tradition_name: None,
        creation_points_spent: 0,
        nuyen_spent: 0,
    };
    let notes = settle(pool, &mut draft).await?;
    Ok((draft, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use personafix_core::rules::{sr6::SR6Rules, traits::CharacterRules};

    /// Invented entries with invented numbers.
    async fn game() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        crate::MIGRATOR.run(&pool).await.unwrap();
        let mole = json!({
            "id": "mole", "name": "Moon Mole", "category": "Moles", "source": "XX", "page": "3",
            "attributes": {"bod": 11, "agi": 2, "rea": 3, "str": 4, "wil": 5, "log": 1, "int": 7,
                "cha": 2, "ess": 4},
            "initiativeDice": 3, "majorActions": 2, "movement": "1/2/+3",
            "skills": [{"name": "Digging", "rating": 8, "specialization": "Sand"}],
            "comesWith": [{"name": "Hum", "powerId": "hum"},
                {"name": "Shy", "play": {"lines": [{"at": ["Others"], "text": "Shy"}]}}],
            "attacks": [{"name": "Nose", "damageValue": 9, "damageType": "S",
                "attackRatings": [13, null, null, null, null]}],
        });
        let fog = json!({
            "id": "fog", "name": "Fog", "category": "Spirits", "source": "XX", "page": "4",
            "bod": "F - 5", "agi": "F", "rea": "F + 1", "str": "F", "wil": "F + 3", "log": "F",
            "int": "F", "cha": "F", "mag": "F", "ess": "F", "initiative": "(F x 2) + 1 + 4D6",
            "walkM": 1, "sprintM": 2, "sprintPerHitM": 3, "skillList": ["Digging"],
            "powerList": ["Hum (Low)"], "optionalPowerList": ["Hum (High)", "Drizzle"],
            "weaknessList": ["Allergy (Sun, Mild)"],
            "attacks": [{"name": "Drip", "damageText": "(F / 2)S + Wet",
                "attackRatings": ["F * 3", null, null, null, null]}],
        });
        let gnat = json!({
            "id": "gnat", "name": "Gnat", "category": "Sprites", "source": "XX", "page": "6",
            "attack": "L - 5", "sleaze": "L + 7", "dataProcessing": "L", "firewall": "L + 1",
            "initiative": "(L x 2) +5 + 3D6", "res": "L", "skillList": ["Digging"],
            "powerList": ["Buzz"], "powers": [{"name": "Buzz", "test": "Digging + Resonance",
                "against": "Firewall", "summary": "annoys"}],
        });
        let other = json!({"id": "imp", "name": "Imp", "category": "Spirits", "notInBook": true});
        for (kind, data) in [
            (KIND, mole),
            (SPIRITS, fog),
            (SPRITES, gnat),
            (SPIRITS, other),
            (
                POWERS,
                json!({"id": "hum", "name": "Hum", "source": "XX", "page": "5",
                "effectInProse": true}),
            ),
            (
                "skills/skills",
                json!({"id": "dig", "name": "Digging", "attribute": "BOD", "untrained": true,
                "category": "Active Skill"}),
            ),
        ] {
            sqlx::query(
                "INSERT INTO catalog (id, edition, kind, name, category, source, page, data_json) \
                 VALUES (?, 'SR6', ?, ?, '', 'XX', '1', ?)",
            )
            .bind(text(&data, "id"))
            .bind(kind)
            .bind(text(&data, "name"))
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        pool
    }

    fn order(id: &str, force: u8, powers: &[&str]) -> CritterOrder {
        CritterOrder {
            id: id.to_string(),
            force,
            powers: powers.iter().map(|p| p.to_string()).collect(),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn an_animal_is_as_printed() {
        let pool = game().await;
        assert_eq!(list(&pool).await.unwrap().len(), 3);
        let (draft, notes) = build(&pool, &order("mole", 0, &[])).await.unwrap();
        assert!(notes.is_empty());
        assert!(SR6Rules.validate_creation(&draft).is_empty());
        assert!(SR6Rules.budget(&draft).is_empty());
        let c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        assert_eq!((c.initiative, c.initiative_dice), (10, 3));
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (14, 0)
        );
        assert_eq!(c.sr6.unwrap().major_actions, 2);
        let labels: Vec<String> = draft.qualities.iter().map(|q| q.label()).collect();
        assert_eq!(labels, ["Hum", "Shy", "Nose", "Movement (1/2/+3)"]);
        // Only the power says nothing about what it does.
        assert_eq!(c.unapplied, ["Hum: not applied, see XX p. 5"]);
        let skill = &draft.skills[0];
        assert_eq!(
            (skill.rating, skill.specializations[0].name.as_str()),
            (8, "Sand")
        );
    }

    #[tokio::test]
    async fn a_sprite_is_only_in_the_matrix() {
        let pool = game().await;
        let (draft, notes) = build(&pool, &order("gnat", 4, &[])).await.unwrap();
        assert_eq!(notes, Vec::<Said>::new());
        assert!(SR6Rules.validate_creation(&draft).is_empty());
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        let a = &c.computed_attributes;
        assert_eq!((a.body, a.logic, a.resonance), (0, 4, Some(4)));
        // Not from its Intuition, and with a monitor for the Matrix.
        assert_eq!((c.initiative, c.initiative_dice), (13, 3));
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (10, 0)
        );
        let facts = skills::facts(&pool, Edition::SR6).await.unwrap();
        personafix_core::engine::sr6_matrix::connect(&mut c, &facts, &Default::default());
        let matrix = &c.sr6.as_ref().unwrap().matrix;
        let persona = matrix.persona.as_ref().unwrap();
        let values: Vec<i32> = persona.attributes.iter().map(|a| a.value).collect();
        assert_eq!(values, [0, 11, 4, 5]);
        assert_eq!((persona.name.as_str(), matrix.modes.len()), ("Gnat", 0));
        assert_eq!(draft.skills[0].rating, 4);
        personafix_core::engine::sr6::arm(&mut c);
        let sheet = c.sr6.as_ref().unwrap();
        assert!(sheet.weapons.is_empty() && sheet.play.paces.is_empty());
        let line = &draft.qualities[0].data.as_ref().unwrap()["play"]["lines"][0];
        assert_eq!(line["text"], "Digging + Resonance vs. Firewall: annoys");
        assert!(build(&pool, &order("gnat", 0, &[])).await.is_err());
    }

    #[tokio::test]
    async fn a_spirit_follows_its_force() {
        let pool = game().await;
        let made = build(&pool, &order("fog", 3, &["Drizzle"])).await.unwrap();
        let a = &made.0.attributes;
        assert_eq!(
            (a.body, a.reaction, a.magic, a.essence),
            (1, 4, Some(3), 300)
        );
        let c = SR6Rules.apply_improvements(&made.0.as_base(), &[]);
        assert_eq!(
            (c.physical_condition_monitor, c.stun_condition_monitor),
            (11, 0)
        );
        assert_eq!((c.initiative, c.initiative_dice), (7, 4));
        let has = |name: &str| made.0.qualities.iter().find(|q| q.name == name).unwrap();
        let drip = &has("Drip").data.as_ref().unwrap()["weapon"];
        assert_eq!(
            (&drip["damageValue"], &drip["damageType"]),
            (&json!(2), &json!("S"))
        );
        assert_eq!(drip["attackRatings"][0], 9);
        has("Drizzle");
        // One optional power for three of Force, and only its own.
        for (force, powers) in [(2, &["Drizzle"][..]), (3, &["Rain"]), (0, &[]), (101, &[])] {
            assert!(build(&pool, &order("fog", force, powers)).await.is_err());
        }
        let by_name = CritterOrder {
            name: "Fog".to_string(),
            force: 1,
            ..Default::default()
        };
        assert!(build(&pool, &by_name).await.is_ok());
        assert!(build(&pool, &order("imp", 1, &[])).await.is_err());
    }
}
