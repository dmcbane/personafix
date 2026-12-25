//! Rebuilds the complete characters that the user's own book prints, and compares the numbers.
//! What to expect is in the ignored `vendor/sr6-book/expected/`: nothing from the book is here.

use std::collections::BTreeMap;

use personafix_core::{
    engine::{pools::SkillFacts, sr6},
    model::{
        build::BuildSettings,
        character::CharacterDraft,
        contacts::Contact,
        magic::MagicTradition,
        priority::{PriorityLevel, PrioritySelection},
        qualities::Quality,
        skills::{KnowledgeSkill, Skill, Specialization},
        validation::ValidationSeverity,
    },
    rules::{sr6::SR6Rules, traits::CharacterRules},
};
use personafix_data::{
    metatypes::MetatypeOption,
    sr6::{QualityList, metatypes, presets, qualities, settle, skills},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

#[derive(Deserialize)]
struct Expected {
    characters: Vec<Sample>,
    examples: Vec<Example>,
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
    armor: Vec<String>,
    /// Karma spent, worked out apart from the app.
    #[serde(rename = "karmaTotal")]
    karma_total: i64,
    /// By name: the monitors, the initiative and the defense rating.
    printed: BTreeMap<String, i32>,
    /// Rules that the printed character breaks: part of each message.
    problems: Vec<String>,
    /// Printed numbers that the rules don't give, and why.
    differences: BTreeMap<String, String>,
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

    async fn armor(&self, name: &str) -> i32 {
        let row: (i32,) = sqlx::query_as(
            "SELECT json_extract(data_json, '$.defenseRating') FROM catalog \
             WHERE edition = 'SR6' AND kind = 'armor/armors' AND lower(name) = lower(?)",
        )
        .bind(name)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        row.0
    }
}

fn errors(draft: &CharacterDraft) -> Vec<String> {
    let all = SR6Rules.validate_creation(draft).into_iter();
    let errors = all.filter(|e| e.severity == ValidationSeverity::Error);
    errors.map(|e| e.message).collect()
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
        if karma != sample.karma_total {
            let known = sample.karma_total;
            wrong.push(format!("{}: {karma} karma, not {known}", sample.name));
        }

        let c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        let mut defense = c.sr6.as_ref().unwrap().defense_rating;
        for armor in &sample.armor {
            defense += game.armor(armor).await;
        }
        let ours: BTreeMap<&str, i32> = [
            ("physical", c.physical_condition_monitor.into()),
            ("stun", c.stun_condition_monitor.into()),
            ("initiative", c.initiative),
            ("defense", defense),
        ]
        .into();
        assert_eq!(ours.len(), sample.printed.len());
        for (what, value) in ours {
            let printed = sample.printed[what];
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
        let pools = sr6::pools(&c, &game.skills);
        for s in &sample.skills {
            let pool = pools.skills.iter().find(|p| p.name == s.name).unwrap();
            let code = &pool.attribute;
            let attribute = sr6::attribute(&draft.attributes, code).unwrap();
            let dice = i32::from(attribute) + i32::from(s.rating);
            assert_eq!(pool.pool, Some(dice), "{} {}", sample.name, s.name);
        }
        exact += usize::from(sample.problems.is_empty() && sample.differences.is_empty());
    }
    println!("{exact} of {} match exactly", expected.characters.len());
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
        assert_eq!(errors(&draft), Vec::<String>::new(), "{name}");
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
