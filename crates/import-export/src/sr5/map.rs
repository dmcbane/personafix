use std::collections::HashMap;

use serde_json::Value;
use sqlx::SqlitePool;

use personafix_core::engine::{
    magic::{MENTOR, TRADITION},
    resonance::PARAGON,
    two_forms,
};
use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    build::{BuildMethod, BuildSettings, OtherPurchase, Purchases},
    character::CharacterBase,
    edition::Edition,
    magic::{AdeptPower, MagicTradition},
    priority::{PriorityLevel, PrioritySelection},
    qualities::{Quality, QualityType},
    skills::{KnowledgeSkill, Skill, SkillGroup, Specialization},
};

use super::parse::{Chum5Character, Chum5Spec, number, parse_bool, parse_int};
use crate::error::{ImportError, ImportResult};
use crate::{critter, items, made_up, magic, people, resonance, stacks, with_left_out};
use personafix_core::model::{
    items::OwnedItem,
    life_modules::{LifeModule, ModuleGrant},
};
use personafix_data::{martial_arts, skills::fill_categories};

pub async fn import_sr5(
    chum: &Chum5Character,
    pool: &SqlitePool,
    campaign_id: &str,
    character_id: &str,
) -> ImportResult<CharacterBase> {
    let game_skills = load_skills(pool, "SR5").await?;
    let game_qualities = load_qualities(pool, "SR5").await?;

    let metatype = parse_metatype(&chum.metatype)?;
    let mut racial_limits = map_racial_limits(chum, &metatype)?;
    let mut notes = vec![];
    let mut shapeshifter = None;
    if let Some(limits) = &mut racial_limits {
        // The file has the limits but not what other priorities would have given.
        let known = personafix_data::metatypes::list(pool, Edition::SR5).await?;
        let known = known
            .into_iter()
            .map(|o| o.limits)
            .find(|l| l.metatype == limits.metatype && l.metavariant == limits.metavariant);
        shapeshifter = known.clone().filter(|l| l.animal.is_some());
        (limits.priority, limits.bonus, limits.depth) = known
            .map(|l| (l.priority, l.bonus, l.depth))
            .unwrap_or_default();
        if parse_bool(&chum.iscritter) {
            let of = |code: &str| {
                let all = &chum.attributes.items;
                let a = all.iter().find(|a| a.name == code)?;
                let number = |text: &str| text.parse::<u8>().ok();
                let range = (number(&a.metatypemin)?, number(&a.metatypemax)?);
                (range.1 > 0).then_some((range.0, range))
            };
            limits.depth = of("DEP")
                .filter(|_| parse_bool(&chum.depenabled))
                .map(|(_, range)| range);
            let magic = of("MAG").filter(|_| parse_bool(&chum.magenabled));
            let resonance = of("RES").filter(|_| parse_bool(&chum.resenabled));
            notes.extend(critter::settle_limits(pool, limits, magic, resonance, 0).await?);
        }
    }
    let build = map_build(chum, pool).await?;
    let mut attributes = map_attributes(chum, false)?;
    if let (Some(limits), Some(known)) = (&mut racial_limits, shapeshifter) {
        both_forms(chum, limits, &known, &mut attributes)?;
    }
    if racial_limits.as_ref().is_some_and(|l| l.critter.is_some()) {
        let essence = chum.attributes.items.iter().find(|a| a.name == "ESS");
        let most = essence.and_then(|a| a.metatypemax.parse::<i32>().ok());
        attributes.essence = 100 * most.unwrap_or(6).clamp(0, 255);
    }
    let magic_tradition = detect_tradition(chum);

    let mut skill_groups = map_skill_groups(chum, &game_skills)?;
    fill_categories(pool, Edition::SR5, &mut skill_groups).await?;
    let skills = map_skills(chum, &game_skills, &skill_groups, &mut notes)?;
    let mut knowledge_skills = map_kno_skills(&chum.newskills.knoskills.items);
    let mut qualities = map_qualities(chum, &game_qualities);
    for q in &mut qualities {
        let kind = "qualities/qualities";
        items::fill_bonus(&mut q.data, kind, &q.name, Edition::SR5, pool).await?;
    }
    let grades = personafix_data::shop::grades(pool, Edition::SR5).await?;
    let mut items = items::read(&chum.raw, &grades, &mut notes);
    stacks::read(&chum.raw, &grades, &mut items, &mut notes);
    items.extend(made_up::read(&chum.raw, &mut notes));
    notes.extend(martial_arts::complete(pool, Edition::SR5, &mut items).await?);
    personafix_data::drugs::complete_all(pool, Edition::SR5, &mut items, &mut notes).await?;
    // Files list what software gives beside what was learned, without a rating.
    knowledge_skills.retain(|k| k.rating > 0 || !has_software(&items, &k.name));
    magic::number_grades(&mut items);
    for mentor in items
        .iter_mut()
        .filter(|i| matches!(i.kind.as_str(), MENTOR | PARAGON))
    {
        magic::finish_mentor(mentor, pool).await?;
    }
    if !items
        .iter()
        .any(|i| matches!(i.kind.as_str(), MENTOR | PARAGON))
    {
        let old = magic::mentors_of_qualities(&chum.raw, pool, Edition::SR5, &mut notes);
        items.extend(old.await?);
    }
    items.extend(magic::tradition(&chum.raw, pool, Edition::SR5, &mut notes).await?);
    items.extend(resonance::stream(&chum.raw, pool, Edition::SR5, &mut notes).await?);
    items.extend(magic::spirits(&chum.raw, &mut notes));
    magic::tie_granted(&chum.raw, &items, &mut qualities);
    let mut spells = vec![];
    for node in raw(chum, "spells", "spell") {
        match magic::spell(node) {
            Some(spell) => spells.push(spell),
            None => notes.push(format!(
                "spell {} ({})",
                items::text(node, "name"),
                items::text(node, "category")
            )),
        }
    }
    items::fill_arms(&mut items, Edition::SR5, pool).await?;
    let mut adept_powers = map_powers(chum)?;
    magic::tie_powers(&chum.raw, &mut adept_powers);
    for p in &mut adept_powers {
        items::fill_bonus(&mut p.data, "powers/powers", &p.name, Edition::SR5, pool).await?;
    }
    let complex_forms = resonance::forms(&chum.raw, pool, Edition::SR5).await?;
    let contacts = people::contacts(&chum.raw, &qualities)?;
    let mut purchases = map_purchases(chum, magic_tradition)?;
    purchases.life_modules = life_modules(chum)?;
    let notes = with_left_out(items::text(&chum.raw, "notes"), &notes);
    let priority_selection = map_priority(chum);
    let tradition_name = items.iter().find(|i| i.kind == TRADITION);
    let tradition_name = tradition_name.map(|t| t.name.clone());

    Ok(CharacterBase {
        id: character_id.to_string(),
        campaign_id: campaign_id.to_string(),
        name: [
            &chum.name,
            items::text(&chum.raw, "alias"),
            "Imported Character",
        ]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or_default()
        .to_string(),
        edition: Edition::SR5,
        metatype,
        racial_limits,
        build,
        purchases,
        attributes,
        skills,
        skill_groups,
        knowledge_skills,
        qualities,
        augmentations: vec![],
        spells,
        adept_powers,
        complex_forms,
        contacts,
        weapons: vec![],
        armor: vec![],
        gear: vec![],
        vehicles: vec![],
        items,
        priority_selection,
        magic_tradition,
        tradition_name,
        notes,
        essence_hole: 0,
    })
}

// -- Attribute mapping --

/// Shapeshifters: files of characters in play have a set of attributes for each form, the others
/// only one, which is the animal's. `known`: what the game data says about the metatype.
fn both_forms(
    chum: &Chum5Character,
    limits: &mut RacialLimits,
    known: &RacialLimits,
    attributes: &mut Attributes,
) -> ImportResult<()> {
    let Some(mut animal) = known.animal.clone() else {
        return Ok(());
    };
    let one_set = !chum.attributes.items.iter().any(|a| a.is_animal());
    if !one_set {
        animal.limits = two_forms::ranges(&read_limits(chum, limits.clone(), true)?);
        animal.attributes = Some(two_forms::eight(&map_attributes(chum, true)?));
    } else if two_forms::ranges(limits) == animal.limits {
        let bought = two_forms::eight(attributes);
        let (own, other) = (animal.limits, two_forms::ranges(known));
        let values = std::array::from_fn(|i| {
            other[i]
                .0
                .saturating_add(bought[i].saturating_sub(own[i].0))
        });
        two_forms::set_eight(attributes, values);
        two_forms::set_ranges(limits, other);
        if chum.created == "True" {
            animal.attributes = Some(bought);
        }
    } else if two_forms::ranges(limits) != two_forms::ranges(known) {
        // Limits of its own: which form they are for can't be told.
        return Ok(());
    }
    limits.animal = Some(animal);
    Ok(())
}

/// `animal`: of a shapeshifter in play.
fn map_attributes(chum: &Chum5Character, animal: bool) -> ImportResult<Attributes> {
    let mut map: HashMap<&str, i32> = HashMap::new();
    for a in chum
        .attributes
        .items
        .iter()
        .filter(|a| a.is_animal() == animal)
    {
        // Free levels aren't part of the saved attribute, and any above the maximum are lost.
        let room = parse_int(&a.metatypemax) - parse_int(&a.metatypemin);
        let free = chum.improved("Attributelevel", Some(&a.name))?;
        map.insert(a.name.as_str(), a.total() + free.min(room.max(0)));
    }
    let get = |key: &str| map.get(key).copied().unwrap_or(1).clamp(1, 12) as u8;
    // Files list MAG/RES for everyone; they only count when the character is Awakened/Emerged.
    let get_opt = |key: &str, enabled: bool| {
        if !enabled {
            return None;
        }
        let v = map.get(key).copied().unwrap_or(0);
        if v > 0 {
            Some(v.clamp(1, 12) as u8)
        } else {
            None
        }
    };
    let awakened = [&chum.magenabled, &chum.adept, &chum.magician]
        .into_iter()
        .any(|f| parse_bool(f));
    let emerged = parse_bool(&chum.resenabled) || parse_bool(&chum.technomancer);
    Ok(Attributes {
        body: get("BOD"),
        agility: get("AGI"),
        reaction: get("REA"),
        strength: get("STR"),
        willpower: get("WIL"),
        logic: get("LOG"),
        intuition: get("INT"),
        charisma: get("CHA"),
        edge: get("EDG"),
        essence: 600,
        magic: get_opt("MAG", awakened),
        resonance: get_opt("RES", emerged),
        depth: get_opt("DEP", parse_bool(&chum.depenabled)),
    })
}

pub fn parse_metatype(s: &str) -> ImportResult<Metatype> {
    match s.trim() {
        "" => Err(ImportError::Invalid("no metatype in file".to_string())),
        "Orc" => Ok(Metatype::Ork),
        name => Ok(Metatype::from(name)),
    }
}

/// The same limits, with those of one form for the eight attributes that differ.
fn read_limits(
    chum: &Chum5Character,
    mut limits: RacialLimits,
    animal: bool,
) -> ImportResult<RacialLimits> {
    let mut all = two_forms::ranges(&limits);
    for (range, code) in all.iter_mut().zip(two_forms::CODES) {
        let mut items = chum.attributes.items.iter();
        let found = items.find(|a| a.name == code && a.is_animal() == animal);
        let read =
            found.and_then(|a| Some((a.metatypemin.parse().ok()?, a.metatypemax.parse().ok()?)));
        *range = read.ok_or_else(|| {
            ImportError::Invalid(format!("unreadable limits for {code} in animal form"))
        })?;
    }
    two_forms::set_ranges(&mut limits, all);
    Ok(limits)
}

/// The limits Chummer recorded for this character. Files without them can only be a core metatype.
pub fn map_racial_limits(
    chum: &Chum5Character,
    metatype: &Metatype,
) -> ImportResult<Option<RacialLimits>> {
    let metavariant = Some(chum.metavariant.trim())
        .filter(|v| !v.is_empty() && *v != "None")
        .map(str::to_string);
    let find = |code: &str| {
        let mut all = chum.attributes.items.iter();
        all.find(|a| a.name == code && !a.is_animal())
    };
    if !find("BOD").is_some_and(|a| !a.metatypemax.is_empty()) {
        return match (metatype, &metavariant) {
            (Metatype::Other(name), _) | (_, Some(name)) => Err(ImportError::Invalid(format!(
                "the file doesn't include the attribute limits of '{name}'"
            ))),
            _ => Ok(None),
        };
    }
    let range = |code: &str| -> ImportResult<(u8, u8)> {
        let limits = find(code).and_then(|a| {
            let min = a.metatypemin.parse().ok()?;
            let max = a.metatypemax.parse().ok()?;
            Some((min, max))
        });
        limits.ok_or_else(|| ImportError::Invalid(format!("unreadable limits for {code}")))
    };
    let cost = match chum.metatypebp.trim() {
        "" => 0,
        text => text
            .parse()
            .map_err(|_| ImportError::Invalid(format!("metatype cost is '{text}'")))?,
    };
    Ok(Some(RacialLimits {
        most_initiative: None,
        animal: None,
        metatype: metatype.clone(),
        edition: Edition::SR5,
        body: range("BOD")?,
        agility: range("AGI")?,
        reaction: range("REA")?,
        strength: range("STR")?,
        willpower: range("WIL")?,
        logic: range("LOG")?,
        intuition: range("INT")?,
        charisma: range("CHA")?,
        edge: range("EDG")?,
        metavariant,
        category: chum.metatypecategory.clone(),
        cost,
        priority: vec![],
        bonus: None,
        critter: None,
        depth: None,
    }))
}

/// Files count aspected magicians as magicians. The quality says which skill group is theirs, or
/// else what it unlocked does.
fn aspected(chum: &Chum5Character) -> Option<MagicTradition> {
    let mut qualities = chum.qualities.items.iter();
    let quality = qualities.find(|q| q.name == "Aspected Magician")?;
    let unlocked = chum.improvements.items.iter();
    let unlocked = unlocked.filter(|i| i.kind == "SpecialSkills" && i.enabled != "False");
    MagicTradition::aspected(&quality.extra).or_else(|| {
        unlocked
            .map(|i| &i.improvedname)
            .find_map(|n| MagicTradition::aspected(n))
    })
}

fn detect_tradition(chum: &Chum5Character) -> Option<MagicTradition> {
    if let Some(aspected) = aspected(chum) {
        return Some(aspected);
    }
    // Files count some of these as magicians, and some as nothing.
    let mut qualities = chum.qualities.items.iter();
    if let Some(lesser) = qualities.find_map(|q| MagicTradition::of_quality(&q.name)) {
        return Some(lesser);
    }
    let is_adept = parse_bool(&chum.adept);
    let is_magician = parse_bool(&chum.magician);
    let is_tech = parse_bool(&chum.technomancer);
    match (is_adept, is_magician, is_tech) {
        (true, true, _) => Some(MagicTradition::MysticAdept),
        (true, false, _) => Some(MagicTradition::Adept),
        (false, true, _) => Some(MagicTradition::Magician),
        (_, _, true) => Some(MagicTradition::Technomancer),
        _ => None,
    }
}

// -- Build method and priorities --

/// None when the file doesn't record a build method.
async fn map_build(
    chum: &Chum5Character,
    pool: &SqlitePool,
) -> ImportResult<Option<BuildSettings>> {
    if chum.buildmethod.is_empty() {
        return Ok(None);
    }
    let mut build = BuildSettings::standard(Edition::SR5);
    build.method = personafix_data::build::method(&chum.buildmethod)?;
    let number = |field: &str, text: &str, default: i32| match text.trim() {
        "" => Ok(default),
        t => t
            .parse()
            .map_err(|_| ImportError::Invalid(format!("{field} is '{t}'"))),
    };
    build.sum_to_ten = number("sumtoten", &chum.sumtoten, build.sum_to_ten)?;
    build.points = number("buildkarma", &chum.buildkarma, build.points)?;
    build.max_availability = number("maxavail", &chum.maxavail, build.max_availability)?;
    build.contact_multiplier = number(
        "contactmultiplier",
        &chum.contactmultiplier,
        build.contact_multiplier,
    )?;
    // Without a table of its own, the gameplay option names both the table and the limits.
    let table = if chum.prioritytable.is_empty() {
        &chum.gameplayoption
    } else {
        &chum.prioritytable
    };
    if !table.is_empty() && *table != build.name {
        // A table the game data doesn't have is left empty rather than guessed. Only drafts are
        // checked against it, and an imported character isn't one.
        build.resources = personafix_data::build::resources(pool, Edition::SR5, table)
            .await?
            .unwrap_or_default();
        build.name = table.clone();
    }
    if matches!(build.method, BuildMethod::Priority | BuildMethod::SumToTen) {
        // Karma to spend and the limit on qualities are the same number in every preset.
        build.quality_limit = build.points;
    }
    if chum
        .qualities
        .items
        .iter()
        .any(|q| MagicTradition::of_quality(&q.name).is_some())
    {
        build.sr5_talents = personafix_data::build::talents(pool).await?;
    }
    if build.method == BuildMethod::Priority {
        // House arrays such as BCDEE aren't recorded; the levels in use are the array.
        if let Some(selection) = map_priority(chum) {
            build.priority_array = selection.levels().to_vec();
            build.priority_array.sort();
        }
    }
    Ok(Some(build))
}

fn map_priority(chum: &Chum5Character) -> Option<PrioritySelection> {
    let parse_level = |s: &str| match s
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_uppercase()
        .as_str()
    {
        "A" => Some(PriorityLevel::A),
        "B" => Some(PriorityLevel::B),
        "C" => Some(PriorityLevel::C),
        "D" => Some(PriorityLevel::D),
        "E" => Some(PriorityLevel::E),
        _ => None,
    };
    let m = parse_level(&chum.priority_metatype)?;
    let a = parse_level(&chum.priority_attributes)?;
    let s = parse_level(&chum.priority_special)?;
    let sk = parse_level(chum.priority_skills())?;
    let r = parse_level(&chum.priority_resources)?;
    Some(PrioritySelection {
        metatype: m,
        attributes: a,
        magic_or_resonance: s,
        skills: sk,
        resources: r,
    })
}

// -- Skills --

fn rating(total: i32) -> u8 {
    total.clamp(0, 12) as u8
}

fn map_skill_groups(
    chum: &Chum5Character,
    game_skills: &HashMap<String, GameSkillMeta>,
) -> ImportResult<Vec<SkillGroup>> {
    let mut groups = vec![];
    for g in &chum.newskills.groups.items {
        let free = chum.improved("SkillGroupBase", Some(&g.name))?
            + chum.improved("SkillGroupLevel", Some(&g.name))?
            - taught(chum, &g.name)?;
        let karma = parse_int(&g.karma);
        let total = parse_int(&g.base) + karma + free;
        if total <= 0 {
            continue;
        }
        let members = game_skills.values();
        let members = members.filter(|m| m.group.as_deref() == Some(&g.name));
        let mut skills: Vec<String> = members.map(|m| m.name.clone()).collect();
        skills.sort();
        skills.dedup();
        if skills.is_empty() {
            return Err(ImportError::Invalid(format!(
                "the game data has no skills in the group '{}'",
                g.name
            )));
        }
        groups.push(SkillGroup {
            name: g.name.clone(),
            skills,
            rating: rating(total),
            karma: rating(karma),
            free: rating(free),
            ..Default::default()
        });
    }
    Ok(groups)
}

/// Skills raised or specialized on their own. Chummer lists every skill, and leaves out the names.
fn map_skills(
    chum: &Chum5Character,
    game_skills: &HashMap<String, GameSkillMeta>,
    groups: &[SkillGroup],
    notes: &mut Vec<String>,
) -> ImportResult<Vec<Skill>> {
    let mut skills = vec![];
    for s in &chum.newskills.skills.items {
        let meta = game_skills
            .get(s.suid.as_str())
            .or_else(|| game_skills.get(s.name.as_str()));
        let mut specializations = map_specs(s.specs.items.as_slice(), &s.spec, &s.buywithkarma);
        let (mut points, karma) = (parse_int(&s.base), parse_int(&s.karma));
        let Some(name) = meta
            .map(|m| &m.name)
            .or(Some(&s.name).filter(|n| !n.is_empty()))
        else {
            if points + karma > 0 || !specializations.is_empty() {
                notes.push(format!("a skill that isn't in the game data ({})", s.suid));
            }
            continue;
        };
        let free = chum.improved("SkillBase", Some(name))?;
        let free_karma = chum.improved("SkillLevel", Some(name))?;
        let group = groups.iter().find(|g| g.skills.contains(name));
        if group.is_some_and(|g| g.rating > g.karma) {
            // The group's points take the place of the skill's own.
            points = 0;
        }
        if points + karma + free + free_karma == 0 && specializations.is_empty() {
            continue;
        }
        let exotic = name.starts_with("Exotic ");
        if exotic && !s.specific.is_empty() {
            specializations = map_specs(&[], &s.specific, "");
        }
        let group_rating = group.map_or(0, |g| i32::from(g.rating));
        skills.push(Skill {
            id: if s.suid.is_empty() {
                slugify(name)
            } else {
                s.suid.clone()
            } + &if exotic {
                // One for each weapon.
                specializations
                    .iter()
                    .map(|s| format!(":{}", s.name))
                    .collect()
            } else {
                String::new()
            },
            name: name.clone(),
            linked_attribute: meta
                .map_or("AGI", |m| m.linked_attribute.as_str())
                .to_string(),
            group: meta.and_then(|m| m.group.clone()),
            rating: rating(group_rating + points + karma + free + free_karma),
            specializations,
            category: s.skillcategory.clone(),
            exotic,
            karma: rating(karma),
            free: rating(free),
            free_karma: rating(free_karma),
        });
    }
    Ok(skills)
}

fn map_specs(specs: &[Chum5Spec], legacy: &str, with_karma: &str) -> Vec<Specialization> {
    let mut found: Vec<_> = specs
        .iter()
        .filter(|s| !s.name.is_empty())
        .map(|s| {
            (
                s.name.clone(),
                parse_bool(&s.free),
                parse_bool(&s.expertise),
            )
        })
        .collect();
    if found.is_empty() && !legacy.is_empty() {
        found.push((legacy.to_string(), false, false));
    }
    let karma = parse_bool(with_karma);
    found
        .into_iter()
        .map(|(name, free, expertise)| Specialization {
            name,
            bonus: if expertise { 3 } else { 2 },
            karma,
            free,
        })
        .collect()
}

fn map_kno_skills(items: &[super::parse::Chum5KnoSkill]) -> Vec<KnowledgeSkill> {
    items
        .iter()
        .filter(|k| !k.name.is_empty())
        .map(|k| {
            let karma = parse_int(&k.karma);
            let total = parse_int(&k.base) + karma;
            let mut categories = [&k.category, &k.skillcategory].into_iter();
            let category = categories.find(|c| !c.is_empty()).cloned();
            let category = category.unwrap_or_else(|| "Knowledge".to_string());
            KnowledgeSkill {
                name: k.name.clone(),
                category: category.clone(),
                rating: rating(total),
                specializations: map_specs(&k.specs.items, "", &k.buywithkarma),
                // Older files only leave out the rating.
                native: match k.isnativelanguage.as_str() {
                    "" => category == "Language" && total == 0,
                    native => parse_bool(native),
                },
                karma: rating(karma),
                ..Default::default()
            }
        })
        .collect()
}

/// Whether something it has carries this knowledge.
fn has_software(items: &[OwnedItem], name: &str) -> bool {
    items.iter().any(|i| {
        let carries = i.choice == name
            && ["skillsoft", "hardwires"]
                .iter()
                .any(|tag| i.data["bonus"].get(tag).is_some());
        carries || has_software(&i.children, name)
    })
}

// -- Purchases --

pub(crate) const ATTRIBUTES: [(&str, &str); 12] = [
    ("BOD", "body"),
    ("AGI", "agility"),
    ("REA", "reaction"),
    ("STR", "strength"),
    ("WIL", "willpower"),
    ("LOG", "logic"),
    ("INT", "intuition"),
    ("CHA", "charisma"),
    ("EDG", "edge"),
    ("MAG", "magic"),
    ("RES", "resonance"),
    ("DEP", "depth"),
];

fn map_purchases(
    chum: &Chum5Character,
    tradition: Option<MagicTradition>,
) -> ImportResult<Purchases> {
    let saved = |text: &str| -> ImportResult<Option<i32>> {
        match text.trim() {
            "" => Ok(None),
            text => Ok(Some(number(text, 0)? as i32)),
        }
    };
    let (initiations, submersions) = magic::grades(&chum.raw);
    let mut out = Purchases {
        nuyen_points: saved(&chum.nuyenbp)?,
        power_points: saved(&chum.magsplitadept)?.map(rating),
        initiations,
        submersions,
        group_member: items::text(&chum.raw, "groupmember") == "True",
        ..Default::default()
    };
    out.free_spells = saved(&chum.spelllimit)?;
    out.free_forms = saved(&chum.cfplimit)?;

    for (code, name) in ATTRIBUTES {
        let Some(a) = chum.attributes.items.iter().find(|a| a.name == code) else {
            continue;
        };
        let karma = parse_int(&a.karma);
        if karma > 0 {
            out.attribute_karma.insert(name.to_string(), rating(karma));
        }
        let free = chum.improved("Attributelevel", Some(code))?;
        if free > 0 {
            out.attribute_free.insert(name.to_string(), rating(free));
        }
        let own = match tradition {
            Some(MagicTradition::Technomancer) => "RES",
            _ => "MAG",
        };
        let has = tradition.is_some() || parse_bool(&chum.magenabled);
        if has && code == own && !a.metatypemin.is_empty() {
            out.special_start = Some(rating(parse_int(&a.metatypemin)));
        }
    }

    let mut other = |kind: &str, name: &str, karma: i32| {
        if karma != 0 {
            out.other.push(OtherPurchase {
                kind: kind.to_string(),
                name: name.to_string(),
                karma,
            });
        }
    };
    for (kind, name) in [
        ("FreePositiveQualities", "Free positive qualities"),
        (
            "FreeNegativeQualities",
            "Negative qualities that give no karma",
        ),
    ] {
        other("Allowance", name, -chum.improved(kind, None)?);
    }
    Ok(out)
}

// -- Qualities --

/// Levels of a skill group from a mentor spirit, which the sheet adds itself.
fn taught(chum: &Chum5Character, group: &str) -> ImportResult<i32> {
    let mut levels = 0;
    for i in &chum.improvements.items {
        let mentor = i.source == "MentorSpirit" && i.enabled != "False";
        if mentor && i.kind == "SkillGroupLevel" && i.improvedname == group {
            levels += number(&i.val, 0)? as i32;
        }
    }
    Ok(levels)
}

/// The named entries of a list, as they are in the file.
fn raw<'a>(chum: &'a Chum5Character, list: &str, item: &str) -> Vec<&'a serde_json::Value> {
    let mut entries = items::each(&chum.raw, list, item);
    entries.retain(|e| !items::text(e, "name").is_empty());
    entries
}

/// How files mark qualities that are life modules.
pub(crate) const LIFE_MODULE: &str = "LifeModule";
/// Our own, for files that were written here: what a module gave, as JSON.
pub(crate) const MODULE_GAVE: &str = "personafixgave";

#[derive(serde::Deserialize)]
struct Gave {
    grants: Vec<ModuleGrant>,
    notes: Vec<String>,
}

/// What they gave is in the rest of the file already.
fn life_modules(chum: &Chum5Character) -> ImportResult<Vec<LifeModule>> {
    let all = raw(chum, "qualities", "quality").into_iter();
    let modules = all.filter(|q| items::text(q, "qualitytype") == LIFE_MODULE);
    let one = |q: &Value| {
        let field = |name: &str| items::text(q, name).to_string();
        let gave = match items::text(q, MODULE_GAVE) {
            "" => Gave {
                grants: vec![],
                notes: vec!["Imported: what it gave is on the sheet already".to_string()],
            },
            text => serde_json::from_str(text).map_err(|e| {
                ImportError::Invalid(format!("what the module {} gave: {e}", field("name")))
            })?,
        };
        Ok(LifeModule {
            id: field("guid"),
            module_id: field("sourceid"),
            name: field("name"),
            version: field("extra"),
            stage: field("stage"),
            karma: parse_int(&field("bp")),
            source: field("source"),
            page: field("page"),
            grants: gave.grants,
            notes: gave.notes,
        })
    };
    modules.map(one).collect()
}

fn map_qualities(chum: &Chum5Character, game_qualities: &HashMap<String, i32>) -> Vec<Quality> {
    let named = chum.qualities.items.iter().filter(|q| !q.name.is_empty());
    let mut qualities: Vec<Quality> = named
        .zip(raw(chum, "qualities", "quality"))
        .filter(|(q, _)| q.quality_type != LIFE_MODULE)
        .map(|(q, node)| {
            let quality_type = if q.quality_type == "Positive" {
                QualityType::Positive
            } else {
                QualityType::Negative
            };
            // What was paid, which can differ from the catalogue (levels, house rules).
            let cost = match q.bp.trim() {
                "" => game_qualities.get(q.name.as_str()).copied().unwrap_or(0),
                bp => parse_int(bp),
            };
            let source = q.qualitysource.as_str();
            Quality {
                id: slugify(&q.name),
                name: q.name.clone(),
                quality_type,
                cost,
                source: q.source.clone(),
                page: q.page.clone(),
                improvements: vec![],
                incompatible_with: vec![],
                free: is_free(source),
                outside_limit: q.contributetolimit == "False",
                metagenic: parse_bool(&q.metagenetic),
                spell_points: parse_bool(&q.canbuywithspellpoints),
                data: items::snapshot(node),
                choice: quality_choice(chum, &q.name, items::text(node, "extra")),
                option: String::new(),
                level: 0,
            }
        })
        .collect();
    items::number_copies(&mut qualities);
    qualities
}

/// What a quality is for. An apprentice's kind of spell isn't with the kind of spirit, but among
/// the improvements.
fn quality_choice(chum: &Chum5Character, name: &str, extra: &str) -> String {
    if MagicTradition::of_quality(name) != Some(MagicTradition::Apprentice) || extra.contains(',') {
        return extra.to_string();
    }
    let mut all = chum.improvements.items.iter();
    let spells = all.find(|i| i.kind == "LimitSpellCategory" && i.enabled != "False");
    let spells = spells.map(|i| i.improvedname.as_str());
    let both = spells.into_iter().chain([extra]).filter(|s| !s.is_empty());
    both.collect::<Vec<_>>().join(", ")
}

/// Whether a quality comes with the metatype, by where Chummer says it is from.
pub(crate) fn is_free(source: &str) -> bool {
    source.starts_with("Metatype") || source == "Heritage"
}

// -- Adept Powers --

fn map_powers(chum: &Chum5Character) -> ImportResult<Vec<AdeptPower>> {
    let hundredths = |text: &str| number(text, 0).map(|n| (n * 100.0).round() as i32);
    let named = chum.powers.items.iter().filter(|p| !p.name.is_empty());
    named
        .zip(raw(chum, "powers", "power"))
        .map(|(p, node)| {
            Ok(AdeptPower {
                // The same power can be there twice, for two attributes.
                id: match items::text(node, "guid") {
                    "" => slugify(&p.name),
                    guid => guid.to_string(),
                },
                name: p.name.clone(),
                cost: hundredths(&p.pointsperlevel)?,
                levels: parse_bool(&p.levels),
                source: p.source.clone(),
                page: p.page.clone(),
                rating: rating(parse_int(&p.rating)),
                extra_cost: hundredths(&p.extrapointcost)?,
                data: items::snapshot(node),
                choice: items::text(node, "extra").to_string(),
                granted: p.rating.trim() == "0",
                way: items::text(node, "discounted") == "True",
                ..Default::default()
            })
        })
        .collect()
}

// -- Equipment --

// -- Game data helpers --

struct GameSkillMeta {
    name: String,
    linked_attribute: String,
    group: Option<String>,
}

/// Skills by name and by id, with and without hyphens (some files strip them).
async fn load_skills(
    pool: &SqlitePool,
    edition: &str,
) -> ImportResult<HashMap<String, GameSkillMeta>> {
    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT id, name, linked_attribute, skill_group FROM skills_data WHERE edition = ?",
    )
    .bind(edition)
    .fetch_all(pool)
    .await?;
    let mut skills = HashMap::new();
    for (id, name, linked_attribute, group) in rows {
        let group = group.filter(|g| !g.is_empty());
        for key in [name.clone(), id.clone(), id.replace('-', "")] {
            skills.entry(key).or_insert(GameSkillMeta {
                name: name.clone(),
                linked_attribute: linked_attribute.clone(),
                group: group.clone(),
            });
        }
    }
    Ok(skills)
}

async fn load_qualities(pool: &SqlitePool, edition: &str) -> ImportResult<HashMap<String, i32>> {
    let rows: Vec<(String, i32)> =
        sqlx::query_as("SELECT name, cost FROM qualities WHERE edition = ?")
            .bind(edition)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

// -- Utilities --

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .replace(' ', "-")
        .replace(['\'', '.', ','], "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sr5::parse_str;

    fn chum(body: &str) -> Chum5Character {
        parse_str(&format!("<character>{body}</character>")).expect("test XML should parse")
    }

    #[test]
    fn attributes_include_the_metatype_minimum() {
        let c = chum(
            "<metatype>Troll</metatype><attributes>\
             <attribute><name>BOD</name><metatypemin>5</metatypemin><base>2</base><karma>1</karma></attribute>\
             </attributes>",
        );
        assert_eq!(map_attributes(&c, false).unwrap().body, 8);
    }

    #[test]
    fn free_levels_are_added_up_to_the_maximum() {
        let c = chum(
            "<attributes><attribute><name>BOD</name><metatypemin>1</metatypemin>\
             <metatypemax>6</metatypemax><base>2</base><karma>1</karma></attribute></attributes>\
             <improvements><improvement><improvedname>BOD</improvedname><val>2</val>\
             <improvementttype>Attributelevel</improvementttype></improvement></improvements>",
        );
        assert_eq!(map_attributes(&c, false).unwrap().body, 6);
    }

    #[test]
    fn older_files_already_include_the_minimum() {
        let c = chum(
            "<attributes><attribute><name>BOD</name><metatypemin>1</metatypemin>\
             <value>3</value><base>3</base><karma>0</karma></attribute></attributes>",
        );
        assert_eq!(map_attributes(&c, false).unwrap().body, 3);
    }

    #[test]
    fn mundane_characters_have_no_magic_even_if_the_file_lists_a_value() {
        let attrs = "<attributes>\
             <attribute><name>MAG</name><metatypemin>1</metatypemin><base>5</base></attribute>\
             <attribute><name>RES</name><metatypemin>1</metatypemin><base>0</base></attribute>\
             </attributes>";
        let mundane = map_attributes(&chum(attrs), false).unwrap();
        assert_eq!((mundane.magic, mundane.resonance), (None, None));
        let mage = map_attributes(
            &chum(&format!("<magenabled>True</magenabled>{attrs}")),
            false,
        )
        .unwrap();
        assert_eq!((mage.magic, mage.resonance), (Some(6), None));
    }

    #[test]
    fn priorities_accept_the_letter_and_value_format() {
        let c = chum(
            "<prioritymetatype>C,2</prioritymetatype><priorityattributes>A,4</priorityattributes>\
             <priorityspecial>D,1</priorityspecial><priorityskills>B,3</priorityskills>\
             <priorityresources>E,0</priorityresources><priorityskills />",
        );
        let p = map_priority(&c).expect("priorities should map");
        assert_eq!(p.metatype, PriorityLevel::C);
        assert_eq!(p.attributes, PriorityLevel::A);
        assert_eq!(p.magic_or_resonance, PriorityLevel::D);
        assert_eq!(p.skills, PriorityLevel::B);
        assert_eq!(p.resources, PriorityLevel::E);
    }

    #[test]
    fn metavariant_and_limits_are_kept() {
        let attributes: String = [
            "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG",
        ]
        .iter()
        .map(|a| {
            format!(
                "<attribute><name>{a}</name><metatypemin>2</metatypemin>\
                     <metatypemax>7</metatypemax></attribute>"
            )
        })
        .collect();
        let c = chum(&format!(
            "<metatype>Shapeshifter: Vulpine</metatype><metavariant>Human</metavariant>\
             <metatypebp>100</metatypebp><attributes>{attributes}</attributes>"
        ));
        let metatype = parse_metatype(&c.metatype).unwrap();
        assert_eq!(metatype.name(), "Shapeshifter: Vulpine");
        let limits = map_racial_limits(&c, &metatype).unwrap().unwrap();
        assert_eq!(limits.metavariant.as_deref(), Some("Human"));
        assert_eq!((limits.edge, limits.cost), ((2, 7), 100));
    }

    #[test]
    fn unknown_limits_are_an_error_not_a_guess() {
        let c = chum("<metatype>Naga</metatype>");
        let err = map_racial_limits(&c, &parse_metatype("Naga").unwrap()).unwrap_err();
        assert!(err.to_string().contains("Naga"), "{err}");
        let c = chum("<metatype>Elf</metatype><metavariant>Dryad</metavariant>");
        assert!(map_racial_limits(&c, &Metatype::Elf).is_err());
        let c = chum("<metatype>Elf</metatype>");
        assert_eq!(map_racial_limits(&c, &Metatype::Elf).unwrap(), None);
        assert!(parse_metatype(" ").is_err());
    }
}
