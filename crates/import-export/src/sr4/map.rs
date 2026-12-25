//! Turns an SR4 character file into a personafix character.
//!
//! The file's fields are described in `docs/parity/creation-sr4.md` section 3. Anything the
//! character has that personafix can't hold yet is listed in its notes rather than dropped.

use personafix_core::engine::expr;
use personafix_core::model::{
    attributes::{Attributes, Metatype, RacialLimits},
    augmentations::{Augmentation, AugmentationGrade, AugmentationType},
    build::{BuildSettings, Purchases},
    character::CharacterBase,
    contacts::Contact,
    edition::Edition,
    gear::{Armor, GearItem, Vehicle, Weapon},
    magic::{AdeptPower, ComplexForm, MagicTradition, Spell, SpellCategory, SpellType},
    qualities::{Quality, QualityType},
    skills::{KnowledgeSkill, Skill, SkillGroup, Specialization},
};
use serde_json::Value;

use crate::error::{ImportError, ImportResult};

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node.get(field).and_then(Value::as_str).unwrap_or("").trim()
}

fn flag(node: &Value, field: &str) -> bool {
    text(node, field) == "True"
}

/// The entries of a list such as `<skills><skill/>…</skills>`.
fn each<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match root.get(list).and_then(|l| l.get(item)) {
        None => vec![],
        Some(Value::Array(items)) => items.iter().collect(),
        Some(one) => vec![one],
    }
}

/// A whole number; empty means 0.
fn number(node: &Value, field: &str) -> ImportResult<i32> {
    match text(node, field) {
        "" => Ok(0),
        value => value.parse().map_err(|_| {
            let name = text(node, "name");
            ImportError::Invalid(format!("{field} of '{name}' is '{value}'"))
        }),
    }
}

fn rating(node: &Value, field: &str) -> ImportResult<u8> {
    let value = number(node, field)?;
    u8::try_from(value).map_err(|_| {
        ImportError::Invalid(format!("{field} of '{}' is {value}", text(node, "name")))
    })
}

struct Importer {
    /// What couldn't be brought over.
    left_out: Vec<String>,
}

impl Importer {
    /// A price or Essence cost, which may be a formula using the item's rating.
    fn amount(&mut self, node: &Value, field: &str) -> f64 {
        let formula = text(node, field);
        if formula.is_empty() {
            return 0.0;
        }
        let rating = text(node, "rating").parse().unwrap_or(0.0);
        match expr::evaluate(formula, &[("Rating", rating)]) {
            Ok(value) => value,
            Err(e) => {
                self.left_out
                    .push(format!("{field} of {}: {e}", text(node, "name")));
                0.0
            }
        }
    }

    fn cost(&mut self, node: &Value) -> i64 {
        self.amount(node, "cost").round() as i64
    }

    fn augmentation(&mut self, item: &Value) -> Augmentation {
        let grade = match text(item, "grade") {
            "Standard" | "" => AugmentationGrade::Standard,
            "Alphaware" => AugmentationGrade::Alpha,
            "Betaware" => AugmentationGrade::Beta,
            "Deltaware" => AugmentationGrade::Delta,
            other if other.contains("Second-Hand") => AugmentationGrade::Used,
            other => {
                self.left_out
                    .push(format!("grade {other} of {}", text(item, "name")));
                AugmentationGrade::Standard
            }
        };
        let markup = match grade {
            AugmentationGrade::Standard => 1.0,
            AugmentationGrade::Alpha => 2.0,
            AugmentationGrade::Beta => 4.0,
            AugmentationGrade::Delta => 10.0,
            AugmentationGrade::Used => 0.5,
        };
        Augmentation {
            id: text(item, "guid").to_string(),
            name: text(item, "name").to_string(),
            augmentation_type: if text(item, "improvementsource") == "Bioware" {
                AugmentationType::Bioware
            } else {
                AugmentationType::Cyberware
            },
            grade,
            essence_cost: (self.amount(item, "ess") * 100.0).round() as i32,
            availability: text(item, "avail").to_string(),
            cost: (self.amount(item, "cost") * markup).round() as i64,
            source: text(item, "source").to_string(),
            page: text(item, "page").to_string(),
            improvements: vec![],
            ungraded: false,
            prototype: None,
        }
    }

    /// Lists that have no counterpart yet.
    fn note_unsupported(&mut self, root: &Value) {
        for (list, item, label) in [
            ("lifestyles", "lifestyle", "lifestyles"),
            ("foci", "focus", "bonded foci"),
            ("stackedfoci", "stackedfocus", "stacked foci"),
            ("spirits", "spirit", "spirits and sprites"),
            ("martialarts", "martialart", "martial arts"),
            (
                "martialartmaneuvers",
                "martialartmaneuver",
                "martial art maneuvers",
            ),
            (
                "initiationgrades",
                "initiationgrade",
                "initiation or submersion grades",
            ),
            ("metamagics", "metamagic", "metamagics or echoes"),
            ("critterpowers", "critterpower", "critter powers"),
            ("expenses", "expense", "karma and nuyen log entries"),
        ] {
            let n = each(root, list, item).len();
            if n > 0 {
                self.left_out.push(format!("{n} {label}"));
            }
        }
        for (list, item, child) in [
            ("weapons", "weapon", "accessories"),
            ("armors", "armor", "armormods"),
            ("cyberwares", "cyberware", "children"),
            ("gears", "gear", "children"),
            ("vehicles", "vehicle", "mods"),
        ] {
            let with_parts = each(root, list, item)
                .into_iter()
                .filter(|i| i.get(child).is_some_and(Value::is_object))
                .count();
            if with_parts > 0 {
                self.left_out
                    .push(format!("what is fitted inside {with_parts} {list}"));
            }
        }
    }
}

fn build(root: &Value) -> ImportResult<BuildSettings> {
    let standard = BuildSettings::standard(Edition::SR4);
    Ok(match text(root, "buildmethod") {
        "BP" | "" => BuildSettings {
            points: number(root, "bp")?,
            ..standard
        },
        "Karma" => BuildSettings {
            points: number(root, "buildkarma")?,
            ..BuildSettings::sr4_karma()
        },
        other => {
            return Err(ImportError::Invalid(format!(
                "unknown build method '{other}'"
            )));
        }
    })
}

struct AttributeSet<'a>(Vec<&'a Value>);

impl AttributeSet<'_> {
    fn node(&self, code: &str) -> ImportResult<&Value> {
        self.0
            .iter()
            .copied()
            .find(|a| text(a, "name") == code)
            .ok_or_else(|| ImportError::Invalid(format!("the file has no {code} attribute")))
    }
    fn value(&self, code: &str) -> ImportResult<u8> {
        rating(self.node(code)?, "value")
    }
    fn range(&self, code: &str) -> ImportResult<(u8, u8)> {
        let node = self.node(code)?;
        Ok((rating(node, "metatypemin")?, rating(node, "metatypemax")?))
    }
}

pub fn import_sr4(
    root: &Value,
    campaign_id: &str,
    character_id: &str,
) -> ImportResult<CharacterBase> {
    let edition = text(root, "gameedition");
    if !edition.is_empty() && edition != "SR4" {
        return Err(ImportError::Invalid(format!(
            "this is a {edition} character, not SR4"
        )));
    }
    let mut im = Importer { left_out: vec![] };
    let attributes = AttributeSet(each(root, "attributes", "attribute"));

    let metatype = match text(root, "metatype") {
        "" => return Err(ImportError::Invalid("no metatype in file".to_string())),
        name => Metatype::from(name),
    };
    let racial_limits = RacialLimits {
        metatype: metatype.clone(),
        edition: Edition::SR4,
        body: attributes.range("BOD")?,
        agility: attributes.range("AGI")?,
        reaction: attributes.range("REA")?,
        strength: attributes.range("STR")?,
        willpower: attributes.range("WIL")?,
        logic: attributes.range("LOG")?,
        intuition: attributes.range("INT")?,
        charisma: attributes.range("CHA")?,
        edge: attributes.range("EDG")?,
        metavariant: Some(text(root, "metavariant"))
            .filter(|v| !v.is_empty() && *v != "None")
            .map(str::to_string),
        category: text(root, "metatypecategory").to_string(),
        cost: number(root, "metatypebp")?,
        priority: vec![],
    };

    // Until a character is finished, Magic and Resonance are saved with the Essence loss taken
    // off. The points were still paid for.
    let essence: f64 = match text(root, "totaless") {
        "" => 6.0,
        value => value
            .parse()
            .map_err(|_| ImportError::Invalid(format!("Essence is '{value}'")))?,
    };
    let lost = if flag(root, "created") {
        0
    } else {
        (6.0 - essence).ceil().max(0.0) as u8
    };
    let special = |enabled: &str, code: &str| -> ImportResult<Option<u8>> {
        if !flag(root, enabled) {
            return Ok(None);
        }
        Ok(Some(attributes.value(code)? + lost))
    };
    let attributes = Attributes {
        body: attributes.value("BOD")?,
        agility: attributes.value("AGI")?,
        reaction: attributes.value("REA")?,
        strength: attributes.value("STR")?,
        willpower: attributes.value("WIL")?,
        logic: attributes.value("LOG")?,
        intuition: attributes.value("INT")?,
        charisma: attributes.value("CHA")?,
        edge: attributes.value("EDG")?,
        essence: 600,
        magic: special("magenabled", "MAG")?,
        resonance: special("resenabled", "RES")?,
    };

    let mut skills = Vec::new();
    let mut knowledge_skills = Vec::new();
    for s in each(root, "skills", "skill") {
        let specializations = match text(s, "spec") {
            "" => vec![],
            name => vec![Specialization {
                name: name.to_string(),
                bonus: 2,
                ..Default::default()
            }],
        };
        let (name, category) = (text(s, "name"), text(s, "skillcategory"));
        let rating = rating(s, "rating")?;
        if flag(s, "knowledge") {
            if name.is_empty() {
                continue;
            }
            knowledge_skills.push(KnowledgeSkill {
                name: name.to_string(),
                category: category.to_string(),
                rating,
                specializations,
                native: category == "Language" && rating == 0,
                ..Default::default()
            });
        } else if rating > 0 && !flag(s, "grouped") {
            // Files list every skill in the game; grouped ones are paid for by their group.
            let exotic = flag(s, "exotic");
            skills.push(Skill {
                id: match (exotic, specializations.first()) {
                    (true, Some(spec)) => format!("{name} ({})", spec.name),
                    _ => name.to_string(),
                },
                name: name.to_string(),
                linked_attribute: text(s, "attribute").to_string(),
                group: Some(text(s, "skillgroup").to_string()).filter(|g| !g.is_empty()),
                rating,
                specializations,
                category: category.to_string(),
                exotic,
                ..Default::default()
            });
        }
    }
    let mut skill_groups = Vec::new();
    for g in each(root, "skillgroups", "skillgroup") {
        let (name, rating) = (text(g, "name"), rating(g, "rating")?);
        if rating > 0 && !flag(g, "broken") {
            skill_groups.push(SkillGroup {
                name: name.to_string(),
                rating,
                skills: each(root, "skills", "skill")
                    .into_iter()
                    .filter(|s| text(s, "skillgroup") == name)
                    .map(|s| text(s, "name").to_string())
                    .collect(),
                ..Default::default()
            });
        }
    }

    let mut qualities = Vec::new();
    for q in each(root, "qualities", "quality") {
        let name = match (q.as_str(), text(q, "extra")) {
            (Some(old), _) => {
                im.left_out.push(format!("cost of the quality {old}"));
                old.to_string()
            }
            (None, "") => text(q, "name").to_string(),
            (None, extra) => format!("{} ({extra})", text(q, "name")),
        };
        qualities.push(Quality {
            id: text(q, "name").to_string(),
            name,
            quality_type: if text(q, "qualitytype") == "Negative" {
                QualityType::Negative
            } else {
                QualityType::Positive
            },
            cost: number(q, "bp")?,
            source: text(q, "source").to_string(),
            page: text(q, "page").to_string(),
            improvements: vec![],
            incompatible_with: vec![],
            free: text(q, "qualitysource").starts_with("Metatype"),
            outside_limit: text(q, "contributetolimit") == "False",
            ..Default::default()
        });
    }

    let mut contacts = Vec::new();
    for c in each(root, "contacts", "contact") {
        let mut group_rating = 0;
        for part in [
            "membership",
            "areaofinfluence",
            "magicalresources",
            "matrixresources",
        ] {
            group_rating += rating(c, part)?;
        }
        contacts.push(Contact {
            id: uuid::Uuid::new_v4().to_string(),
            name: text(c, "name").to_string(),
            connection: rating(c, "connection")?,
            loyalty: rating(c, "loyalty")?,
            archetype: String::new(),
            notes: text(c, "notes").to_string(),
            group_rating,
            enemy: text(c, "type") == "Enemy",
            free: flag(c, "free"),
            ..Default::default()
        });
    }

    let mut spells = Vec::new();
    for s in each(root, "spells", "spell") {
        let category = match text(s, "category") {
            "Combat" => SpellCategory::Combat,
            "Detection" => SpellCategory::Detection,
            "Health" => SpellCategory::Health,
            "Illusion" => SpellCategory::Illusion,
            "Manipulation" => SpellCategory::Manipulation,
            other => {
                im.left_out
                    .push(format!("spell {} ({other})", text(s, "name")));
                continue;
            }
        };
        spells.push(Spell {
            id: text(s, "guid").to_string(),
            name: text(s, "name").to_string(),
            category,
            spell_type: if text(s, "type") == "M" {
                SpellType::Mana
            } else {
                SpellType::Physical
            },
            range: text(s, "range").to_string(),
            damage: text(s, "damage").to_string(),
            duration: text(s, "duration").to_string(),
            drain: text(s, "dv").to_string(),
            source: text(s, "source").to_string(),
            page: text(s, "page").to_string(),
        });
    }

    let mut complex_forms = Vec::new();
    for f in each(root, "techprograms", "techprogram") {
        complex_forms.push(ComplexForm {
            id: text(f, "guid").to_string(),
            name: text(f, "name").to_string(),
            source: text(f, "source").to_string(),
            page: text(f, "page").to_string(),
            rating: rating(f, "rating")?,
            category: text(f, "category").to_string(),
            ..Default::default()
        });
    }

    let adept_powers = each(root, "powers", "power")
        .into_iter()
        .map(|p| AdeptPower {
            id: text(p, "guid").to_string(),
            name: text(p, "name").to_string(),
            cost: (im.amount(p, "pointsperlevel") * 100.0).round() as i32,
            levels: flag(p, "levels"),
            source: text(p, "source").to_string(),
            page: text(p, "page").to_string(),
            rating: text(p, "rating").parse().unwrap_or(0),
            ..Default::default()
        })
        .collect();

    let augmentations = each(root, "cyberwares", "cyberware")
        .into_iter()
        .map(|c| im.augmentation(c))
        .collect();
    let weapons = each(root, "weapons", "weapon")
        .into_iter()
        .map(|w| Weapon {
            id: text(w, "guid").to_string(),
            name: text(w, "name").to_string(),
            category: text(w, "category").to_string(),
            damage: text(w, "damage").to_string(),
            ap: text(w, "ap").to_string(),
            mode: text(w, "mode").to_string(),
            recoil_comp: im.amount(w, "rc") as i32,
            ammo: text(w, "ammo").to_string(),
            availability: text(w, "avail").to_string(),
            cost: im.cost(w),
            source: text(w, "source").to_string(),
            page: text(w, "page").to_string(),
        })
        .collect();
    let armor = each(root, "armors", "armor")
        .into_iter()
        .map(|a| Armor {
            id: text(a, "guid").to_string(),
            name: text(a, "name").to_string(),
            armor_value: im.amount(a, "b") as i32,
            availability: text(a, "avail").to_string(),
            cost: im.cost(a),
            source: text(a, "source").to_string(),
            page: text(a, "page").to_string(),
        })
        .collect();
    let gear = each(root, "gears", "gear")
        .into_iter()
        .map(|g| GearItem {
            id: text(g, "guid").to_string(),
            name: text(g, "name").to_string(),
            category: text(g, "category").to_string(),
            rating: text(g, "rating").parse().ok().filter(|r| *r > 0),
            availability: text(g, "avail").to_string(),
            cost: im.cost(g),
            source: text(g, "source").to_string(),
            page: text(g, "page").to_string(),
        })
        .collect();
    let first = |v: &str| v.split('/').next().unwrap_or("").to_string();
    let mut vehicles = Vec::new();
    for v in each(root, "vehicles", "vehicle") {
        vehicles.push(Vehicle {
            id: text(v, "guid").to_string(),
            name: text(v, "name").to_string(),
            handling: text(v, "handling").to_string(),
            speed: number(v, "speed")?,
            // "15/30": walking and running rate.
            acceleration: first(text(v, "accel")).parse().unwrap_or(0),
            body: number(v, "body")?,
            armor: number(v, "armor")?,
            pilot: number(v, "pilot")?,
            sensor: number(v, "sensor")?,
            availability: text(v, "avail").to_string(),
            cost: im.cost(v),
            source: text(v, "source").to_string(),
            page: text(v, "page").to_string(),
        });
    }

    im.note_unsupported(root);
    for (quality, field) in [
        ("Uneducated", "uneducated"),
        ("Uncouth", "uncouth"),
        ("Infirm", "infirm"),
    ] {
        if qualities.iter().any(|q| q.name == quality) && !flag(root, field) {
            im.left_out.push(format!(
                "the undoubled skill costs from before Chummer applied {quality}; \
                 the character may now be over budget"
            ));
        }
    }
    let mut notes = text(root, "notes").to_string();
    if !im.left_out.is_empty() {
        if !notes.is_empty() {
            notes.push_str("\n\n");
        }
        notes.push_str("Not imported from Chummer:\n- ");
        notes.push_str(&im.left_out.join("\n- "));
    }

    let magic_tradition = match (
        flag(root, "magician"),
        flag(root, "adept"),
        flag(root, "technomancer"),
    ) {
        (true, true, _) => Some(MagicTradition::MysticAdept),
        (true, false, _) => Some(MagicTradition::Magician),
        (false, true, _) => Some(MagicTradition::Adept),
        (false, false, true) => Some(MagicTradition::Technomancer),
        _ => None,
    };
    Ok(CharacterBase {
        id: character_id.to_string(),
        campaign_id: campaign_id.to_string(),
        name: [
            text(root, "name"),
            text(root, "alias"),
            "Imported character",
        ]
        .into_iter()
        .find(|n| !n.is_empty())
        .unwrap_or_default()
        .to_string(),
        edition: Edition::SR4,
        metatype,
        racial_limits: Some(racial_limits),
        build: Some(build(root)?),
        purchases: Purchases {
            nuyen_points: Some(number(root, "nuyenbp")?),
            ..Default::default()
        },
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
        priority_selection: None,
        magic_tradition,
        tradition_name: Some(text(root, "tradition").to_string()).filter(|t| !t.is_empty()),
        notes,
    })
}
