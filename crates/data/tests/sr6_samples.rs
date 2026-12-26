//! Rebuilds the complete characters that the user's own book prints, and compares the numbers.
//! What to expect is in the ignored `vendor/sr6-book/expected/`: nothing from the book is here.

use std::collections::BTreeMap;

use personafix_core::{
    engine::{
        pools::SkillFacts,
        sr6,
        sr6_gear::arms::{self, AttackRatings},
        sr6_magic::{
            foci, mentors, spirits,
            tradition::{MENTOR, SPIRIT},
        },
        sr6_matrix::{self, Facts, Sr6Matrix},
    },
    model::{
        build::BuildSettings,
        character::CharacterDraft,
        contacts::Contact,
        items::{OwnedItem, find, find_mut},
        magic::{AdeptPower, MagicTradition},
        priority::{PriorityLevel, PrioritySelection},
        qualities::Quality,
        skills::{KnowledgeSkill, Skill, Specialization},
        validation::ValidationSeverity,
    },
    rules::{sr6::SR6Rules, traits::CharacterRules},
};
use personafix_data::{
    metatypes::MetatypeOption,
    shop::Order,
    sr6::{QualityList, metatypes, presets, qualities, settle, skills},
    sr6_magic::{power, spell},
    sr6_matrix::{facts, resonance},
    sr6_shop::{self, offer},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

#[derive(Deserialize)]
struct Expected {
    characters: Vec<Sample>,
    examples: Vec<Example>,
    /// The book's examples of using magic.
    #[serde(rename = "magicExamples")]
    magic: Vec<MagicExample>,
    /// The book's examples of drones that act by themselves.
    #[serde(rename = "droneExamples")]
    drones: Vec<DroneExample>,
}

/// A drone with everything on it running, and the dice it rolls by itself.
#[derive(Deserialize)]
struct DroneExample {
    name: String,
    drone: Thing,
    tests: BTreeMap<String, i32>,
    /// Of its weapon.
    #[serde(rename = "mediumAttackRating")]
    attack_rating: i32,
}

/// Someone who does something magical, and the numbers that the book works out.
#[derive(Deserialize)]
struct MagicExample {
    name: String,
    talent: MagicTradition,
    attributes: BTreeMap<String, u8>,
    skills: BTreeMap<String, u8>,
    #[serde(default)]
    things: Vec<Order>,
    #[serde(default)]
    spells: Vec<String>,
    /// Paths into the magic part of the sheet, with what is there.
    numbers: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct Sample {
    name: String,
    metatype: String,
    priorities: PrioritySelection,
    tradition: Option<MagicTradition>,
    attributes: BTreeMap<String, u8>,
    adjusted: BTreeMap<String, u8>,
    karma: BTreeMap<String, u8>,
    skills: Vec<SampleSkill>,
    knowledge: Vec<String>,
    native: Vec<String>,
    languages: Vec<String>,
    qualities: Vec<SampleQuality>,
    contacts: Vec<(String, u8, u8)>,
    gear: Vec<Thing>,
    /// By name, with levels and what was picked.
    #[serde(default)]
    powers: Vec<(String, u8, String)>,
    /// What they cost, in hundredths, and what there is.
    #[serde(default, rename = "powerPoints")]
    power_points: Option<(i32, i32)>,
    #[serde(default)]
    spells: Vec<String>,
    /// Tradition, mentor and the like.
    #[serde(default)]
    magical: Vec<Order>,
    /// Karma turned into nuyen, worked out from the nuyen it starts with.
    #[serde(rename = "nuyenKarma")]
    nuyen_karma: u32,
    /// What the app says that its gear costs, so that a change is noticed.
    spent: i64,
    /// Its weapons with their attack ratings before the character's own, and their damage.
    weapons: Vec<(String, AttackRatings, String)>,
    /// Its Matrix devices: Device Rating, Attack, Sleaze, Data Processing, Firewall and slots.
    #[serde(default)]
    devices: Vec<(String, i32, [i32; 4], Option<i32>)>,
    /// Worked out by hand from the rules.
    #[serde(default)]
    matrix: Option<SampleMatrix>,
    /// Vehicles: dice to drive it, dice jumped in, and initiative and its dice there.
    #[serde(default)]
    driving: Vec<(String, i32, i32, i32, i32)>,
    /// Complex forms: name, choice and dice.
    #[serde(default)]
    forms: Vec<(String, String, i32)>,
    /// Tasking, fading of forms and of sprites, and the attack rating of forms.
    #[serde(default)]
    resonance: Option<[i32; 4]>,
    /// Karma spent, worked out apart from the app.
    #[serde(rename = "karmaTotal")]
    karma_total: i64,
    /// By name, such as the monitors, the initiative, Essence and nuyen.
    printed: BTreeMap<String, i32>,
    /// Rules that the printed character breaks: part of each message.
    problems: Vec<String>,
    /// Printed numbers that the rules don't give, and why.
    differences: BTreeMap<String, String>,
}

/// What it is in the Matrix, by name.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SampleMatrix {
    attributes: Vec<i32>,
    attack_rating: i32,
    defense_rating: i32,
    noise: i32,
    /// Initiative and its dice.
    modes: BTreeMap<String, (i32, i32)>,
    actions: BTreeMap<String, i32>,
    defenses: BTreeMap<String, i32>,
}

impl SampleMatrix {
    /// Where the app says something else.
    fn differences(&self, ours: &Sr6Matrix) -> Vec<String> {
        let mut out = vec![];
        let mut same = |what: &str, ours: String, wanted: String| {
            if ours != wanted {
                out.push(format!("{what} {ours}, not {wanted}"));
            }
        };
        let persona = ours.persona.as_ref().unwrap();
        let values: Vec<i32> = persona.attributes.iter().map(|a| a.value).collect();
        same(
            "attributes",
            format!("{values:?}"),
            format!("{:?}", self.attributes),
        );
        let ratings = (
            persona.attack_rating,
            persona.defense_rating,
            persona.noise_reduction,
        );
        let wanted = (self.attack_rating, self.defense_rating, self.noise);
        same("ratings", format!("{ratings:?}"), format!("{wanted:?}"));
        for (name, wanted) in &self.modes {
            let mode = ours.modes.iter().find(|m| m.name == *name).unwrap();
            let ours = (mode.initiative, mode.dice);
            same(name, format!("{ours:?}"), format!("{wanted:?}"));
        }
        for (name, wanted) in &self.actions {
            let action = ours.actions.iter().find(|a| a.name == *name).unwrap();
            same(
                name,
                format!("{:?}", action.pool),
                format!("{:?}", Some(wanted)),
            );
        }
        for (name, wanted) in &self.defenses {
            let defense = ours.defenses.iter().find(|d| d.name == *name).unwrap();
            same(name, defense.value.to_string(), wanted.to_string());
        }
        out
    }
}

/// Something it owns, with what was fitted in it.
#[derive(Deserialize)]
struct Thing {
    #[serde(flatten)]
    order: Order,
    #[serde(default)]
    parts: Vec<Thing>,
}

#[derive(Deserialize)]
struct SampleSkill {
    name: String,
    rating: u8,
    karma: u8,
    specialization: Option<String>,
    #[serde(rename = "specializationKarma")]
    specialization_karma: bool,
}

#[derive(Deserialize)]
struct SampleQuality {
    id: String,
    level: u8,
    /// Which of the prices, if they aren't by level.
    price: String,
    choice: String,
}

/// One of the book's examples of choosing priorities.
#[derive(Deserialize)]
struct Example {
    name: String,
    metatype: String,
    priorities: PrioritySelection,
    talent: Option<MagicTradition>,
    refused: Vec<PriorityLevel>,
    budget: BTreeMap<String, i64>,
}

fn read<T: serde::de::DeserializeOwned>(file: &str) -> T {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/sr6-book/expected/"
    );
    let path = format!("{folder}{file}");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

struct Game {
    pool: SqlitePool,
    build: BuildSettings,
    metatypes: Vec<MetatypeOption>,
    qualities: QualityList,
    skills: Vec<SkillFacts>,
    matrix: Facts,
    /// What qualities do, by id. In the form of corrections to the data.
    effects: BTreeMap<String, Value>,
}

async fn game() -> Game {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let corrections: Vec<Value> = read("../corrections/quality-effects.json");
    let effect = |c: &Value| (c["id"].as_str().unwrap().to_string(), c["to"].clone());
    Game {
        build: presets(&pool).await.unwrap().remove(0).settings,
        metatypes: metatypes(&pool).await.unwrap(),
        qualities: qualities(&pool).await.unwrap(),
        skills: skills(&pool).await.unwrap(),
        matrix: facts(&pool).await.unwrap(),
        effects: corrections.iter().map(effect).collect(),
        pool,
    }
}

impl Game {
    fn draft(&self, metatype: &str, priorities: &PrioritySelection) -> CharacterDraft {
        let mut all = self.metatypes.iter();
        let limits = all.find(|m| m.limits.metatype.name() == metatype).unwrap();
        serde_json::from_value(json!({
            "name": "", "edition": "SR6", "metatype": metatype,
            "racial_limits": limits.limits, "build": self.build,
            "attributes": {
                "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
                "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
                "magic": null, "resonance": null,
            },
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": priorities,
            "creation_points_spent": 0, "nuyen_spent": 0,
        }))
        .unwrap()
    }

    fn quality(&self, wanted: &SampleQuality) -> Quality {
        let mut all = self.qualities.offers.iter();
        let offer = all.find(|o| o.quality.id == wanted.id);
        let offer = offer.unwrap_or_else(|| panic!("{} isn't offered", wanted.id));
        assert!(
            offer.ask.is_none() || !wanted.choice.is_empty(),
            "{}",
            wanted.id
        );
        let mut prices = offer.prices.iter();
        let price =
            prices.find(|p| p.level == wanted.level && (p.level > 0 || p.label == wanted.price));
        let price = price.unwrap_or_else(|| panic!("{} has no such price", wanted.id));
        Quality {
            cost: price.karma,
            level: price.level,
            option: match price.level {
                0 => price.label.clone(),
                _ => String::new(),
            },
            choice: wanted.choice.clone(),
            ..offer.quality.clone()
        }
    }

    fn skill(&self, wanted: &SampleSkill) -> Skill {
        let fact = self.skills.iter().find(|f| f.name == wanted.name).unwrap();
        let special = wanted.specialization.iter().map(|name| Specialization {
            name: name.clone(),
            bonus: 2,
            karma: wanted.specialization_karma,
            free: false,
        });
        Skill {
            id: fact.name.clone(),
            name: fact.name.clone(),
            linked_attribute: fact.attribute.clone(),
            exotic: fact.exotic,
            rating: wanted.rating,
            karma: wanted.karma,
            specializations: special.collect(),
            ..Default::default()
        }
    }

    async fn rebuild(&self, sample: &Sample) -> CharacterDraft {
        let mut draft = self.draft(&sample.metatype, &sample.priorities);
        let mut attributes = serde_json::to_value(&draft.attributes).unwrap();
        for (name, value) in &sample.attributes {
            attributes[name] = json!(value);
        }
        draft.attributes = serde_json::from_value(attributes).unwrap();
        draft.purchases.attribute_adjusted = sample.adjusted.clone();
        draft.purchases.attribute_karma = sample.karma.clone();
        draft.magic_tradition = sample.tradition;
        draft.skills = sample.skills.iter().map(|s| self.skill(s)).collect();
        let know = |category: &str, names: &[String], native: bool| {
            let one = |name: &String| KnowledgeSkill {
                name: name.clone(),
                category: category.to_string(),
                rating: 1,
                native,
                ..Default::default()
            };
            names.iter().map(one).collect::<Vec<_>>()
        };
        draft.knowledge_skills = [
            know("Knowledge", &sample.knowledge, false),
            know(sr6::LANGUAGE, &sample.native, true),
            know(sr6::LANGUAGE, &sample.languages, false),
        ]
        .concat();
        let contacts = sample.contacts.iter();
        let contacts = contacts.map(|(name, connection, loyalty)| Contact {
            name: name.clone(),
            connection: *connection,
            loyalty: *loyalty,
            ..Default::default()
        });
        draft.contacts = contacts.collect();
        let learned = resonance(&self.pool).await.unwrap().forms;
        for (name, choice, _) in &sample.forms {
            let form = learned.iter().find(|f| f.entry.name == *name).unwrap();
            assert_eq!(form.pick.is_some(), !choice.is_empty(), "{name}");
            let mut form = form.entry.clone();
            (form.id, form.choice) = (format!("{name} {choice}"), choice.clone());
            draft.complex_forms.push(form);
        }
        draft.qualities = sample.qualities.iter().map(|q| self.quality(q)).collect();
        assert!(settle(&self.pool, &mut draft).await.unwrap().is_empty());
        for q in &mut draft.qualities {
            let data = q.data.as_mut().unwrap();
            let id = data["id"].as_str().unwrap_or_default();
            if let Some(effects) = self.effects.get(id).cloned() {
                data["effects"] = effects;
            }
        }
        draft
    }

    async fn enchant(&self, draft: &mut CharacterDraft, things: &[Order], spells: &[String]) {
        for order in things {
            let mut n = draft.items.len();
            let mut new_id = || {
                n += 1;
                format!("magic-{n}")
            };
            let offer = offer(&self.pool, draft, order, None, &mut new_id).await;
            draft.items.push(offer.unwrap().item);
        }
        for name in spells {
            let spell = spell(&self.pool, name, name.clone()).await.unwrap();
            draft.spells.push(spell);
        }
    }

    /// Buys it as the shop does, with its parts.
    async fn buy(&self, draft: &mut CharacterDraft, thing: &Thing, id: &mut u32) {
        let mut open = vec![(thing, None::<String>)];
        while let Some((thing, holder)) = open.pop() {
            let mut new_id = || {
                *id += 1;
                format!("thing-{id}")
            };
            let name = &thing.order.name;
            // The first is the one it comes with.
            let parent = holder.as_ref().and_then(|h| find(&draft.items, h));
            let own = parent.and_then(|p| {
                let mut parts = p.children.iter();
                parts.find(|c| c.included && c.name == *name && c.children.is_empty())
            });
            if let Some(own) = own {
                let own = Some(own.id.clone());
                open.extend(thing.parts.iter().rev().map(|p| (p, own.clone())));
                continue;
            }
            let offer = offer(
                &self.pool,
                draft,
                &thing.order,
                holder.as_deref(),
                &mut new_id,
            );
            let offer = offer.await.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(offer.also.is_empty(), "{name}");
            let mine = offer.item.id.clone();
            match holder {
                None => draft.items.push(offer.item),
                Some(holder) => find_mut(&mut draft.items, &holder)
                    .unwrap()
                    .children
                    .push(offer.item),
            }
            open.extend(thing.parts.iter().rev().map(|p| (p, Some(mine.clone()))));
        }
    }
}

fn errors(draft: &CharacterDraft) -> Vec<String> {
    let all = SR6Rules.validate_creation(draft).into_iter();
    let errors = all.filter(|e| e.severity == ValidationSeverity::Error);
    errors.map(|e| e.message.into()).collect()
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_printed_characters_can_be_built() {
    let expected: Expected = read("characters.json");
    let game = game().await;
    let mut wrong = vec![];
    let mut exact = 0;
    for sample in &expected.characters {
        let draft = game.rebuild(sample).await;
        let mut draft = draft;
        draft.purchases.nuyen_points = Some(sample.nuyen_karma as _);
        let mut id = 0;
        for thing in &sample.gear {
            game.buy(&mut draft, thing, &mut id).await;
        }
        for (name, levels, choice) in &sample.powers {
            let (power, _) = power(&game.pool, name, name.clone()).await.unwrap();
            draft.adept_powers.push(AdeptPower {
                rating: *levels,
                choice: choice.clone(),
                ..power
            });
        }
        game.enchant(&mut draft, &sample.magical, &sample.spells)
            .await;
        let errors = errors(&draft);
        for e in &errors {
            if !sample.problems.iter().any(|p| e.contains(p)) {
                wrong.push(format!("{}: {e}", sample.name));
            }
        }
        for p in &sample.problems {
            if !errors.iter().any(|e| e.contains(p)) {
                wrong.push(format!("{}: no longer says '{p}'", sample.name));
            }
        }
        let budget = SR6Rules.budget(&draft);
        let karma = budget.iter().find(|b| b.key == "karma").unwrap().spent;
        let karma = karma - i64::from(sample.nuyen_karma);
        if karma != sample.karma_total {
            let known = sample.karma_total;
            wrong.push(format!("{}: {karma} karma, not {known}", sample.name));
        }

        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        c.pools = sr6::pools(&c, &game.skills);
        sr6::arm(&mut c);
        sr6_matrix::connect(&mut c, &game.skills, &game.matrix);
        let sheet = c.sr6.as_ref().unwrap();
        let magic = sheet.magic.as_ref();
        let points = magic.and_then(|m| m.power_points);
        let points = points.map(|p| (p.used, p.available));
        if points != sample.power_points {
            wrong.push(format!("{}: power points {points:?}", sample.name));
        }
        let nuyen = budget.iter().find(|b| b.key == "resources").unwrap();
        if nuyen.spent != sample.spent {
            let (now, known) = (nuyen.spent, sample.spent);
            wrong.push(format!("{}: {now} nuyen, not {known}", sample.name));
        }
        let ours: BTreeMap<&str, i32> = [
            ("physical", c.physical_condition_monitor.into()),
            ("stun", c.stun_condition_monitor.into()),
            ("initiative", c.initiative),
            ("dice", c.initiative_dice.into()),
            ("defense", sheet.defense_rating),
            ("essence", c.computed_attributes.essence),
            ("nuyen", (nuyen.available.unwrap() - nuyen.spent) as i32),
        ]
        .into();
        for name in sample.printed.keys() {
            assert!(ours.contains_key(name.as_str()), "{name}?");
        }
        for (what, value) in ours {
            let Some(&printed) = sample.printed.get(what) else {
                panic!("{}: no {what} to compare", sample.name)
            };
            let explained = sample.differences.get(what);
            if (value == printed) == explained.is_some() {
                wrong.push(format!(
                    "{}: {what} {value}, printed {printed}",
                    sample.name
                ));
            }
            if let Some(why) = explained {
                println!("{}: {what} {value}, printed {printed}: {why}", sample.name);
            }
        }
        // They are printed without what powers add.
        let mut unaided = c.clone();
        unaided.base.adept_powers.clear();
        sr6::arm(&mut unaided);
        sr6_matrix::connect(&mut unaided, &game.skills, &game.matrix);
        let sheet = unaided.sr6.as_ref().unwrap();
        for (name, ratings, damage) in &sample.weapons {
            let mut all = sheet.weapons.iter();
            let weapon = all.find(|w| w.name == *name);
            let weapon = weapon.unwrap_or_else(|| panic!("{}: no {name}", sample.name));
            let item = find(&draft.items, &weapon.id).unwrap();
            let own = arms::own_ratings(item).unwrap();
            // Some are printed with the accessories that they come with.
            let same = own == *ratings || weapon.attack_ratings == *ratings;
            if !same || weapon.damage != *damage {
                let (now, ours) = (&weapon.damage, (own, weapon.attack_ratings));
                wrong.push(format!("{}: {name} {now} {ours:?}", sample.name));
            }
        }
        for (name, rating, attributes, slots) in &sample.devices {
            let device = sheet.matrix.devices.iter().find(|d| d.name == *name);
            let device = device.unwrap_or_else(|| panic!("{}: no {name}", sample.name));
            // The book prints no slots for some.
            let slots = slots.or(device.slots);
            let printed = (*rating, attributes.to_vec(), slots);
            let ours = (
                device.device_rating,
                device.attributes.clone(),
                device.slots,
            );
            if ours != printed {
                wrong.push(format!("{}: {name} {ours:?}, not {printed:?}", sample.name));
            }
        }
        if let Some(matrix) = &sample.matrix {
            let differences = matrix.differences(&sheet.matrix).into_iter();
            wrong.extend(differences.map(|d| format!("{}: {d}", sample.name)));
        }
        for (name, own, inside, initiative, dice) in &sample.driving {
            let vehicle = sheet.vehicles.iter().find(|v| v.name == *name).unwrap();
            let there = vehicle
                .drivers
                .iter()
                .find(|d| d.vr == "jumped in")
                .unwrap();
            let ours = (vehicle.drivers[0].handling, there.handling);
            assert_eq!(ours, (Some(*own), Some(*inside)), "{name}");
            let ours = (there.initiative, there.initiative_dice);
            assert_eq!(ours, (Some(*initiative), *dice), "{name}");
        }
        if let Some(wanted) = &sample.resonance {
            let r = sheet.matrix.resonance.as_ref().unwrap();
            let ours = [
                r.tasking.unwrap_or(0),
                r.form_fading,
                r.sprite_fading,
                r.attack_rating,
            ];
            assert_eq!(ours, *wanted, "{}", sample.name);
            for (form, (name, _, pool)) in r.forms.iter().zip(&sample.forms) {
                assert_eq!(form.pool, Some(*pool), "{name}");
            }
            assert_eq!(r.forms.len(), sample.forms.len());
        }
        for s in &sample.skills {
            let pool = c.pools.skills.iter().find(|p| p.name == s.name).unwrap();
            let attribute = sr6::attribute(&c.computed_attributes, &pool.attribute).unwrap();
            let dice = i32::from(attribute) + i32::from(s.rating) + pool.bonus;
            assert_eq!(pool.pool, Some(dice), "{} {}", sample.name, s.name);
        }
        exact += usize::from(sample.differences.keys().all(|k| k == "nuyen"));
    }
    println!(
        "{exact} of {} match in all but the money left",
        expected.characters.len()
    );
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Every mentor spirit in each way to have it, and a focus for every power.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn everything_that_gives_powers_can_be_read() {
    let expected: Expected = read("characters.json");
    let game = game().await;
    let mut draft = game.draft("Human", &expected.examples[0].priorities);
    draft.attributes.magic = Some(6);
    let order = |kind: &str, name: &str, choice: &str, rating: u8| -> Order {
        let order = json!({"kind": kind, "name": name, "choice": choice, "rating": rating});
        serde_json::from_value(order).unwrap()
    };
    let mut id = || "x".to_string();
    for talent in [
        MagicTradition::Magician,
        MagicTradition::Adept,
        MagicTradition::MysticAdept,
    ] {
        draft.magic_tradition = Some(talent);
        for mentor in sr6_shop::list(&game.pool, MENTOR).await.unwrap() {
            let ask = order(MENTOR, &mentor.name, "", 0);
            let first = offer(&game.pool, &draft, &ask, None, &mut id)
                .await
                .unwrap();
            for choice in first.pick.map_or(vec![String::new()], |p| p.options) {
                let ask = order(MENTOR, &mentor.name, &choice, 0);
                let item = offer(&game.pool, &draft, &ask, None, &mut id)
                    .await
                    .unwrap()
                    .item;
                mentors::gifts(&item, Some(talent)).unwrap();
            }
        }
    }
    for spirit in sr6_shop::list(&game.pool, SPIRIT).await.unwrap() {
        for force in 1..=12 {
            let ask = order(SPIRIT, &spirit.name, "", force);
            let item = offer(&game.pool, &draft, &ask, None, &mut id)
                .await
                .unwrap()
                .item;
            assert_eq!(item.rating, i32::from(force));
            spirits::sheet(&item, &Default::default()).unwrap();
        }
    }
    let gear = sr6_shop::list(&game.pool, "gear/gears").await.unwrap();
    let mut held = 0;
    for focus in gear.iter().filter(|g| g.category == "Foci") {
        let ask = order("gear/gears", &focus.name, "", 1);
        let first = offer(&game.pool, &draft, &ask, None, &mut id)
            .await
            .unwrap();
        for choice in first.pick.map_or(vec![String::new()], |p| p.options) {
            let mut item = OwnedItem::default();
            for force in 1..=12 {
                let ask = order("gear/gears", &focus.name, &choice, force);
                item = offer(&game.pool, &draft, &ask, None, &mut id)
                    .await
                    .unwrap()
                    .item;
                if foci::held(&item).is_ok() {
                    break;
                }
            }
            let label = item.label();
            assert!(foci::is_focus(&item), "{label}");
            foci::bonding(&item).unwrap();
            held += foci::held(&item).expect(&label).len();
        }
    }
    assert!(held > 20, "{held}");
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_examples_of_magic_work() {
    let expected: Expected = read("characters.json");
    assert!(!expected.magic.is_empty());
    let game = game().await;
    let priorities = &expected.examples[0].priorities;
    let mut wrong = vec![];
    for example in &expected.magic {
        let mut draft = game.draft("Human", priorities);
        draft.magic_tradition = Some(example.talent);
        let mut attributes = serde_json::to_value(&draft.attributes).unwrap();
        for (name, value) in &example.attributes {
            attributes[name] = json!(value);
        }
        draft.attributes = serde_json::from_value(attributes).unwrap();
        for (name, rating) in &example.skills {
            draft.skills.push(game.skill(&SampleSkill {
                name: name.clone(),
                rating: *rating,
                karma: 0,
                specialization: None,
                specialization_karma: false,
            }));
        }
        game.enchant(&mut draft, &example.things, &example.spells)
            .await;
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        c.pools = sr6::pools(&c, &game.skills);
        sr6::arm(&mut c);
        let magic = serde_json::to_value(c.sr6.unwrap().magic.unwrap()).unwrap();
        for (path, value) in &example.numbers {
            let found = magic.pointer(path);
            if found != Some(value) {
                wrong.push(format!("{} {path}: {found:?}, not {value}", example.name));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_priority_examples_work() {
    let expected: Expected = read("characters.json");
    assert!(!expected.examples.is_empty());
    let game = game().await;
    for example in &expected.examples {
        let name = &example.name;
        let mut draft = game.draft(&example.metatype, &example.priorities);
        draft.magic_tradition = example.talent;
        let level = example.priorities.magic_or_resonance;
        let table = game.build.sr6.as_ref().unwrap();
        draft.attributes.magic = example.talent.and_then(|t| table.talent(level, t));
        let mut errors = errors(&draft);
        // They stop before the shopping.
        errors.retain(|e| !e.contains("nuyen left") && !e.contains("tradition"));
        assert!(errors.is_empty(), "{name}: {errors:?}");
        let budget = SR6Rules.budget(&draft);
        for (key, value) in &example.budget {
            let line = budget.iter().find(|b| b.key == *key).unwrap();
            assert_eq!(line.available, Some(*value), "{name} {key}");
        }
        let grants = &draft.racial_limits.as_ref().unwrap().priority;
        for level in &example.refused {
            assert!(grants.iter().all(|g| g.level != *level), "{name} {level:?}");
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn every_metatype_and_quality_can_be_read() {
    let game = game().await;
    assert!(!game.metatypes.is_empty() && !game.skills.is_empty());
    let levels: Vec<PriorityLevel> = PriorityLevel::ALL.to_vec();
    for option in &game.metatypes {
        let name = option.limits.metatype.to_string();
        assert!(!option.limits.priority.is_empty(), "{name}");
        assert!(
            option
                .limits
                .priority
                .iter()
                .all(|g| levels.contains(&g.level))
        );
        let priorities = PrioritySelection {
            metatype: option.limits.priority[0].level,
            attributes: PriorityLevel::A,
            magic_or_resonance: PriorityLevel::E,
            skills: PriorityLevel::B,
            resources: PriorityLevel::C,
        };
        let mut draft = game.draft(&name, &priorities);
        draft.racial_limits = Some(option.limits.clone());
        settle(&game.pool, &mut draft).await.unwrap();
        assert_eq!(draft.qualities.len(), option.qualities.len(), "{name}");
    }
    for offer in &game.qualities.offers {
        assert!(!offer.prices.is_empty(), "{}", offer.quality.name);
    }
}

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 book"]
async fn the_examples_of_drones_work() {
    let expected: Expected = read("characters.json");
    assert!(!expected.drones.is_empty());
    let game = game().await;
    for example in &expected.drones {
        let name = &example.name;
        let mut draft = game.draft("Human", &expected.examples[0].priorities);
        game.buy(&mut draft, &example.drone, &mut 0).await;
        for part in &mut draft.items[0].children {
            part.active = true;
        }
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        c.pools = sr6::pools(&c, &game.skills);
        sr6::arm(&mut c);
        sr6_matrix::connect(&mut c, &game.skills, &game.matrix);
        let drone = &c.sr6.as_ref().unwrap().vehicles[0];
        let itself = drone.drivers.iter().find(|d| d.itself).unwrap();
        for (test, dice) in &example.tests {
            let ours = itself.tests.iter().find(|t| t.name == *test).unwrap();
            assert_eq!(ours.dice, *dice, "{name}: {test}");
        }
        let medium = drone.weapons[0].attack_ratings[2];
        assert_eq!(medium, Some(example.attack_rating), "{name}");
    }
}
