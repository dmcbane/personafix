use std::collections::HashMap;

use sqlx::SqlitePool;

use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    augmentations::{Augmentation, AugmentationGrade, AugmentationType},
    build::{BuildMethod, BuildSettings, OtherPurchase, Purchases},
    character::CharacterBase,
    contacts::Contact,
    edition::Edition,
    gear::{Armor, GearItem, Vehicle, Weapon},
    magic::{AdeptPower, ComplexForm, MagicTradition, Spell, SpellCategory, SpellType},
    priority::{PriorityLevel, PrioritySelection},
    qualities::{Quality, QualityType},
    skills::{KnowledgeSkill, Skill, SkillGroup, Specialization},
};

use super::parse::{Chum5Character, Chum5Gear, Chum5Spec, number, parse_bool, parse_int};
use crate::error::{ImportError, ImportResult};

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
    if let Some(limits) = &mut racial_limits {
        // The file has the limits but not what other priorities would have given.
        let known = personafix_data::metatypes::list(pool, Edition::SR5).await?;
        let known = known
            .into_iter()
            .map(|o| o.limits)
            .find(|l| l.metatype == limits.metatype && l.metavariant == limits.metavariant);
        limits.priority = known.map(|l| l.priority).unwrap_or_default();
    }
    let build = map_build(chum, pool).await?;
    let attributes = map_attributes(chum)?;
    let magic_tradition = detect_tradition(chum);

    let skill_groups = map_skill_groups(chum, &game_skills)?;
    let mut notes = vec![];
    let skills = map_skills(chum, &game_skills, &skill_groups, &mut notes)?;
    let knowledge_skills = map_kno_skills(&chum.newskills.knoskills.items);
    let qualities = map_qualities(&chum.qualities.items, &game_qualities);
    let augmentations = map_augmentations(&chum.cyberwares.items, &mut notes);
    let spells = map_spells(&chum.spells.items);
    let adept_powers = map_powers(&chum.powers.items)?;
    let complex_forms = map_complex_forms(&chum.complexforms.items);
    let contacts = map_contacts(chum);
    let weapons = map_weapons(&chum.weapons.items, &mut notes);
    let armor = map_armor(&chum.armors.items, &mut notes);
    let gear = map_gear(&chum.gears.items, &mut notes);
    let vehicles = map_vehicles(&chum.vehicles.items, &mut notes);
    let purchases = map_purchases(chum, magic_tradition)?;
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!("Not imported from Chummer:\n- {}", notes.join("\n- "))
    };
    let priority_selection = map_priority(chum);

    Ok(CharacterBase {
        id: character_id.to_string(),
        campaign_id: campaign_id.to_string(),
        name: if chum.name.is_empty() {
            "Imported Character".to_string()
        } else {
            chum.name.clone()
        },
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
        augmentations,
        spells,
        adept_powers,
        complex_forms,
        contacts,
        weapons,
        armor,
        gear,
        vehicles,
        priority_selection,
        magic_tradition,
        tradition_name: None,
        notes,
    })
}

// -- Attribute mapping --

fn map_attributes(chum: &Chum5Character) -> ImportResult<Attributes> {
    let mut map: HashMap<&str, i32> = HashMap::new();
    for a in &chum.attributes.items {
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
    })
}

pub fn parse_metatype(s: &str) -> ImportResult<Metatype> {
    match s.trim() {
        "" => Err(ImportError::Invalid("no metatype in file".to_string())),
        "Orc" => Ok(Metatype::Ork),
        name => Ok(Metatype::from(name)),
    }
}

/// The limits Chummer recorded for this character. Files without them can only be a core metatype.
pub fn map_racial_limits(
    chum: &Chum5Character,
    metatype: &Metatype,
) -> ImportResult<Option<RacialLimits>> {
    let metavariant = Some(chum.metavariant.trim())
        .filter(|v| !v.is_empty() && *v != "None")
        .map(str::to_string);
    let find = |code: &str| chum.attributes.items.iter().find(|a| a.name == code);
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
    }))
}

fn detect_tradition(chum: &Chum5Character) -> Option<MagicTradition> {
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
            + chum.improved("SkillGroupLevel", Some(&g.name))?;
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
        .map(|s| (s.name.clone(), parse_bool(&s.free)))
        .collect();
    if found.is_empty() && !legacy.is_empty() {
        found.push((legacy.to_string(), false));
    }
    let karma = parse_bool(with_karma);
    found
        .into_iter()
        .map(|(name, free)| Specialization {
            name,
            bonus: 2,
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
            KnowledgeSkill {
                name: k.name.clone(),
                category: if k.category.is_empty() {
                    "Knowledge".to_string()
                } else {
                    k.category.clone()
                },
                rating: rating(total),
                specializations: map_specs(&k.specs.items, "", &k.buywithkarma),
                // Native languages are the ones without a rating.
                native: k.category == "Language" && total == 0,
                karma: rating(karma),
            }
        })
        .collect()
}

// -- Purchases --

pub(crate) const ATTRIBUTES: [(&str, &str); 11] = [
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
    let mut out = Purchases {
        nuyen_points: saved(&chum.nuyenbp)?,
        power_points: saved(&chum.magsplitadept)?.map(rating),
        ..Default::default()
    };
    // Extra spells and forms came with initiation, or from something else that made them free.
    let free = |grade: &str, bonus: &str| parse_int(grade) != 0 || parse_bool(bonus);
    let spells = chum.spells.items.iter();
    let spells = spells.filter(|s| free(&s.grade, &s.freebonus)).count() as i32;
    let forms = chum.complexforms.items.iter();
    let forms = forms.filter(|f| free(&f.grade, "")).count() as i32;
    out.free_spells = saved(&chum.spelllimit)?.map(|n| n + spells);
    out.free_forms = saved(&chum.cfplimit)?.map(|n| n + forms);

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
        if tradition.is_some() && code == own && !a.metatypemin.is_empty() {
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
    for art in &chum.martialarts.items {
        if !parse_bool(&art.isquality) {
            let techniques = art.martialarttechniques.items.len() as i32;
            let cost = number(&art.cost, 0)? as i32;
            other("Martial art", &art.name, cost + 5 * (techniques - 1).max(0));
        }
    }
    for spirit in &chum.spirits.items {
        let fettered = i32::from(parse_bool(&spirit.fettered));
        let karma = parse_int(&spirit.services) + 3 * fettered * parse_int(&spirit.force);
        other("Spirit", &spirit.name, karma);
    }
    let mut gear: Vec<&Chum5Gear> = chum.gears.items.iter().collect();
    while let Some(item) = gear.pop() {
        gear.extend(&item.children.items);
        if parse_bool(&item.bonded) {
            let force = parse_int(&item.rating);
            other("Focus", &item.name, force * focus_multiplier(&item.name));
        }
    }
    Ok(out)
}

/// Karma per point of Force to bond a focus.
fn focus_multiplier(name: &str) -> i32 {
    const THREE: [&str; 7] = [
        "Weapon Focus",
        "Alchemical",
        "Centering",
        "Disenchanting",
        "Flexible Signature",
        "Masking",
        "Spell Shaping",
    ];
    if name.starts_with("Power Focus") {
        6
    } else if THREE.iter().any(|t| name.starts_with(t)) {
        3
    } else {
        2
    }
}

// -- Qualities --

fn map_qualities(
    items: &[super::parse::Chum5Quality],
    game_qualities: &HashMap<String, i32>,
) -> Vec<Quality> {
    items
        .iter()
        .filter(|q| !q.name.is_empty())
        .map(|q| {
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
                free: source.starts_with("Metatype") || source == "Heritage",
                outside_limit: q.contributetolimit == "False",
                metagenic: parse_bool(&q.metagenetic),
                spell_points: parse_bool(&q.canbuywithspellpoints),
            }
        })
        .collect()
}

// -- Augmentations --

/// A price or other number from the file. One that can't be worked out is noted, not taken as 0
/// in silence.
fn amount(text: &str, rating: i32, of: &str, notes: &mut Vec<String>) -> f64 {
    number(text, rating).unwrap_or_else(|e| {
        notes.push(format!("{of}: {e}"));
        0.0
    })
}

fn map_augmentations(
    items: &[super::parse::Chum5Cyberware],
    notes: &mut Vec<String>,
) -> Vec<Augmentation> {
    let mut out = vec![];
    for a in items.iter().filter(|a| !a.name.is_empty()) {
        let bioware = a.improvementsource == "Bioware" || a.category.to_lowercase().contains("bio");
        let (grade, markup) = match a.grade.as_str() {
            "Alpha" | "Alphaware" => (AugmentationGrade::Alpha, 1.2),
            "Beta" | "Betaware" => (AugmentationGrade::Beta, 1.5),
            "Delta" | "Deltaware" => (AugmentationGrade::Delta, 2.5),
            "Used" | "Usedware" => (AugmentationGrade::Used, 0.75),
            "" | "None" | "Standard" => (AugmentationGrade::Standard, 1.0),
            other => {
                notes.push(format!("{}: the grade {other}", a.name));
                (AugmentationGrade::Standard, 1.0)
            }
        };
        let rating = parse_int(&a.rating);
        let essence = amount(&a.ess, rating, &a.name, notes);
        let cost = amount(&a.cost, rating, &a.name, notes);
        out.push(Augmentation {
            id: slugify(&a.name),
            name: if rating > 0 {
                format!("{} {rating}", a.name)
            } else {
                a.name.clone()
            },
            augmentation_type: if bioware {
                AugmentationType::Bioware
            } else {
                AugmentationType::Cyberware
            },
            grade,
            ungraded: a.grade == "None",
            prototype: match a.prototypetranshuman.as_str() {
                "" => None,
                flag => Some(parse_bool(flag)),
            },
            essence_cost: (essence * 100.0).round() as i32,
            availability: a.availability.clone(),
            cost: (cost * markup).round() as i64,
            source: a.source.clone(),
            page: a.page.clone(),
            improvements: vec![],
        });
    }
    out
}

// -- Spells --

fn map_spells(items: &[super::parse::Chum5Spell]) -> Vec<Spell> {
    items
        .iter()
        .filter(|s| !s.name.is_empty())
        .map(|s| {
            let category = match s.category.as_str() {
                "Detection" => SpellCategory::Detection,
                "Health" => SpellCategory::Health,
                "Illusion" => SpellCategory::Illusion,
                "Manipulation" => SpellCategory::Manipulation,
                _ => SpellCategory::Combat,
            };
            let spell_type = if s.spell_type == "M" {
                SpellType::Mana
            } else {
                SpellType::Physical
            };
            Spell {
                id: slugify(&s.name),
                name: s.name.clone(),
                category,
                spell_type,
                range: s.range.clone(),
                damage: s.damage.clone(),
                duration: s.duration.clone(),
                drain: s.drain.clone(),
                source: s.source.clone(),
                page: s.page.clone(),
            }
        })
        .collect()
}

// -- Adept Powers --

fn map_powers(items: &[super::parse::Chum5Power]) -> ImportResult<Vec<AdeptPower>> {
    let hundredths = |text: &str| number(text, 0).map(|n| (n * 100.0).round() as i32);
    items
        .iter()
        .filter(|p| !p.name.is_empty())
        .map(|p| {
            Ok(AdeptPower {
                id: slugify(&p.name),
                name: p.name.clone(),
                cost: hundredths(&p.pointsperlevel)?,
                levels: parse_bool(&p.levels),
                source: p.source.clone(),
                page: p.page.clone(),
                rating: rating(parse_int(&p.rating)),
                extra_cost: hundredths(&p.extrapointcost)?,
            })
        })
        .collect()
}

// -- Complex Forms --

fn map_complex_forms(items: &[super::parse::Chum5ComplexForm]) -> Vec<ComplexForm> {
    items
        .iter()
        .filter(|f| !f.name.is_empty())
        .map(|f| ComplexForm {
            id: slugify(&f.name),
            name: f.name.clone(),
            target: f.target.clone(),
            duration: f.duration.clone(),
            fading: f.fv.clone(),
            source: f.source.clone(),
            page: f.page.clone(),
            ..Default::default()
        })
        .collect()
}

// -- Contacts --

fn map_contacts(chum: &Chum5Character) -> Vec<Contact> {
    // Some qualities make one contact free, and name it by its id.
    let made_free = |guid: &str| {
        let mut all = chum.improvements.items.iter();
        !guid.is_empty() && all.any(|i| i.kind == "ContactMakeFree" && i.improvedname == guid)
    };
    chum.contacts
        .items
        .iter()
        .filter(|c| !c.name.is_empty())
        .map(|c| Contact {
            id: uuid::Uuid::new_v4().to_string(),
            name: c.name.clone(),
            connection: parse_int(&c.connection).clamp(1, 12) as u8,
            loyalty: parse_int(&c.loyalty).clamp(1, 6) as u8,
            archetype: c.role.clone(),
            notes: String::new(),
            free: parse_bool(&c.free) || made_free(&c.guid),
            family: parse_bool(&c.family),
            blackmail: parse_bool(&c.blackmail),
            group: parse_bool(&c.group),
            ..Default::default()
        })
        .collect()
}

// -- Equipment --

fn map_weapons(items: &[super::parse::Chum5Weapon], notes: &mut Vec<String>) -> Vec<Weapon> {
    items
        .iter()
        .filter(|w| !w.name.is_empty())
        .map(|w| Weapon {
            id: slugify(&w.name),
            name: w.name.clone(),
            category: w.category.clone(),
            damage: w.damage.clone(),
            ap: w.ap.clone(),
            mode: w.mode.clone(),
            recoil_comp: 0,
            ammo: w.ammo.clone(),
            availability: w.availability.clone(),
            cost: amount(&w.cost, 0, &w.name, notes) as i64,
            source: w.source.clone(),
            page: w.page.clone(),
        })
        .collect()
}

fn map_armor(items: &[super::parse::Chum5Armor], notes: &mut Vec<String>) -> Vec<Armor> {
    items
        .iter()
        .filter(|a| !a.name.is_empty())
        .map(|a| Armor {
            id: slugify(&a.name),
            name: a.name.clone(),
            armor_value: amount(&a.armor_value, 0, &a.name, notes) as i32,
            availability: a.availability.clone(),
            cost: amount(&a.cost, 0, &a.name, notes) as i64,
            source: a.source.clone(),
            page: a.page.clone(),
        })
        .collect()
}

fn map_gear(items: &[super::parse::Chum5Gear], notes: &mut Vec<String>) -> Vec<GearItem> {
    items
        .iter()
        .filter(|g| !g.name.is_empty())
        .map(|g| {
            let rating = if g.rating.is_empty() {
                None
            } else {
                g.rating.parse().ok()
            };
            GearItem {
                id: uuid::Uuid::new_v4().to_string(),
                name: g.name.clone(),
                category: g.category.clone(),
                rating,
                availability: g.availability.clone(),
                cost: (amount(&g.cost, parse_int(&g.rating), &g.name, notes)
                    * amount(&g.qty, 0, &g.name, notes).max(1.0)
                    / amount(&g.costfor, 0, &g.name, notes).max(1.0)) as i64,
                source: g.source.clone(),
                page: g.page.clone(),
            }
        })
        .collect()
}

fn map_vehicles(items: &[super::parse::Chum5Vehicle], notes: &mut Vec<String>) -> Vec<Vehicle> {
    items
        .iter()
        .filter(|v| !v.name.is_empty())
        .map(|v| Vehicle {
            id: slugify(&v.name),
            name: v.name.clone(),
            // Handling may be "4/2" (road/offroad) — take the first number
            handling: v.handling.split('/').next().unwrap_or("0").to_string(),
            speed: parse_int(&v.speed),
            acceleration: parse_int(&v.acceleration),
            body: parse_int(&v.body),
            armor: parse_int(&v.armor),
            pilot: parse_int(&v.pilot),
            sensor: parse_int(&v.sensor),
            availability: v.availability.clone(),
            cost: amount(&v.cost, 0, &v.name, notes) as i64,
            source: v.source.clone(),
            page: v.page.clone(),
        })
        .collect()
}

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
        assert_eq!(map_attributes(&c).unwrap().body, 8);
    }

    #[test]
    fn free_levels_are_added_up_to_the_maximum() {
        let c = chum(
            "<attributes><attribute><name>BOD</name><metatypemin>1</metatypemin>\
             <metatypemax>6</metatypemax><base>2</base><karma>1</karma></attribute></attributes>\
             <improvements><improvement><improvedname>BOD</improvedname><val>2</val>\
             <improvementttype>Attributelevel</improvementttype></improvement></improvements>",
        );
        assert_eq!(map_attributes(&c).unwrap().body, 6);
    }

    #[test]
    fn older_files_already_include_the_minimum() {
        let c = chum(
            "<attributes><attribute><name>BOD</name><metatypemin>1</metatypemin>\
             <value>3</value><base>3</base><karma>0</karma></attribute></attributes>",
        );
        assert_eq!(map_attributes(&c).unwrap().body, 3);
    }

    #[test]
    fn mundane_characters_have_no_magic_even_if_the_file_lists_a_value() {
        let attrs = "<attributes>\
             <attribute><name>MAG</name><metatypemin>1</metatypemin><base>5</base></attribute>\
             <attribute><name>RES</name><metatypemin>1</metatypemin><base>0</base></attribute>\
             </attributes>";
        let mundane = map_attributes(&chum(attrs)).unwrap();
        assert_eq!((mundane.magic, mundane.resonance), (None, None));
        let mage = map_attributes(&chum(&format!("<magenabled>True</magenabled>{attrs}"))).unwrap();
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
