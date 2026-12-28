//! What the priorities give the SR5 talents beside those of the core rulebook, in the real data.

use personafix_core::model::{
    build::BuildSettings,
    character::CharacterDraft,
    edition::Edition,
    magic::MagicTradition::{self, *},
    priority::PriorityLevel::{self, *},
};
use personafix_core::rules::{sr5::SR5Rules, sr5_priority, traits::CharacterRules};
use personafix_data::{build, grants, shop};
use serde_json::{Value, json};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

async fn standard(pool: &SqlitePool) -> BuildSettings {
    let mut all = build::presets(pool, Edition::SR5)
        .await
        .unwrap()
        .into_iter();
    all.find(|p| p.settings.name == "Standard")
        .unwrap()
        .settings
}

fn draft(build: &BuildSettings, kind: MagicTradition, level: PriorityLevel) -> CharacterDraft {
    serde_json::from_value(json!({
        "name": "Test", "edition": "SR5", "metatype": "Human", "magic_tradition": kind,
        "build": build,
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600,
            "magic": sr5_priority::start(build, level, kind).unwrap_or(1), "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "nuyen_spent": 0, "creation_points_spent": 0,
        "priority_selection": {"metatype": "E", "attributes": "A", "magic_or_resonance": level,
            "skills": "B", "resources": "D"},
    }))
    .unwrap()
}

/// The rows of the data itself, read another way.
async fn rows(pool: &SqlitePool) -> Vec<(String, Value)> {
    let all: Vec<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = 'SR5' AND kind = 'priorities/priorities' \
         AND category = 'Talent'",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let mut out = vec![];
    for (text,) in all {
        let row: Value = serde_json::from_str(&text).unwrap();
        let level = row["value"].as_str().unwrap().to_string();
        for one in row["talents"]["talent"].as_array().into_iter().flatten() {
            out.push((level.clone(), one.clone()));
        }
    }
    out
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn the_presets_have_every_talent_of_the_data() {
    let pool = game().await;
    let build = standard(&pool).await;
    let mut found = 0;
    for (level, one) in rows(&pool).await {
        let Some(kind) = MagicTradition::of_quality(one["value"].as_str().unwrap()) else {
            continue;
        };
        found += 1;
        let level: PriorityLevel = serde_json::from_value(json!(level)).unwrap();
        let magic = sr5_priority::start(&build, level, kind).unwrap();
        assert_eq!(one["magic"], magic.to_string(), "{kind:?} {level:?}");
        let d = draft(&build, kind, level);
        let group = sr5_priority::free_groups_of(level, &d);
        assert_eq!(group.is_some(), one["skillgroupchoices"].is_object());
        if let Some((names, rating)) = group {
            assert!(!names.is_empty());
            assert_eq!(one["skillgroupval"], rating.to_string());
        }
        let (count, rating) = sr5_priority::free_skills_of(level, &d);
        if one["skillchoices"].is_object() {
            assert_eq!(one["skillqty"], count.to_string());
            assert_eq!(one["skillval"], rating.to_string());
            assert_eq!(sr5_priority::free_skill_names(level, &d).unwrap().len(), 3);
        } else {
            assert_eq!((count, rating), (0, 0));
        }
    }
    assert_eq!(found, build.sr5_talents.len());
    assert!(MagicTradition::LESSER.iter().all(|t| {
        let mut rows = build.sr5_talents.iter();
        rows.any(|row| row.tradition == *t && !row.source.is_empty())
    }));
    assert_eq!(sr5_priority::start(&build, E, Apprentice), None);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn its_quality_comes_and_goes_with_the_talent() {
    let pool = game().await;
    let build = standard(&pool).await;
    let row = build.sr5_talents.iter().find(|t| t.tradition == Apprentice);
    let mut d = draft(&build, Apprentice, row.unwrap().level);
    let names = |d: &CharacterDraft| {
        let all = d.qualities.iter();
        all.map(|q| (q.name.clone(), q.free, q.choice.clone()))
            .collect::<Vec<_>>()
    };
    let notes = grants::settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(names(&d), [("Apprentice".to_string(), true, String::new())]);
    assert_eq!(d.qualities[0].data.as_ref().unwrap()["asks"], true);
    let asked = shop::describe(&pool, Edition::SR5, "qualities/qualities", "Apprentice").await;
    let parts = asked.unwrap().pick.unwrap().parts;
    assert!(parts[0].contains(&"Health".to_string()) && parts[1].len() > 3);
    assert!(!parts[0].contains(&"Enchantments".to_string()));
    let missing = |d: &CharacterDraft| {
        let all = SR5Rules.validate_creation(d);
        all.iter().any(|e| e.field == "qualities")
    };
    assert!(missing(&d));
    let chosen = "Health, Spirit of Air";
    d.qualities[0].choice = chosen.to_string();
    grants::settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(
        names(&d),
        [("Apprentice".to_string(), true, chosen.to_string())]
    );
    assert!(!missing(&d));
    let karma = SR5Rules.budget(&d);
    assert_eq!(karma.iter().find(|b| b.key == "karma").unwrap().spent, 0);
    for next in [Some(Explorer), Some(Magician), None] {
        d.magic_tradition = next;
        grants::settle(&pool, &mut d, 6.0).await.unwrap();
        let quality = next.and_then(MagicTradition::quality);
        let now: Vec<_> = d.qualities.iter().map(|q| q.name.as_str()).collect();
        assert_eq!(now, quality.into_iter().collect::<Vec<_>>());
    }
}
