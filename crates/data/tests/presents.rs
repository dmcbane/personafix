//! Qualities, gear and implants that come with others.

use personafix_core::engine::qualities;
use personafix_core::model::{
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    qualities::{Quality, QualityType},
};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use personafix_data::{choices::options, grants::settle, magic, shop};
use serde_json::json;
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

fn human() -> CharacterDraft {
    let base: CharacterBase = serde_json::from_value(json!({
        "id": "", "campaign_id": "", "name": "", "edition": "SR5", "metatype": "Human",
        "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
    }))
    .unwrap();
    base.as_draft()
}

async fn quality(pool: &SqlitePool, name: &str, choice: &str) -> Quality {
    let found = shop::describe(pool, Edition::SR5, "qualities/qualities", name);
    let data = found.await.unwrap().data;
    Quality {
        id: name.to_string(),
        name: name.to_string(),
        choice: choice.to_string(),
        cost: data["karma"].as_str().unwrap().parse().unwrap(),
        data: Some(data),
        ..Default::default()
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn gear_and_implants_come_with_qualities_and_go_with_them() {
    let pool = game().await;
    let mut d = human();
    d.qualities = vec![quality(&pool, "Dead SIN", "").await];
    assert_eq!(settle(&pool, &mut d, 6.0).await.unwrap(), [""; 0]);
    assert_eq!(settle(&pool, &mut d, 6.0).await.unwrap(), [""; 0]);
    assert_eq!(d.items.len(), 1);
    assert_eq!(
        (d.items[0].name.as_str(), d.items[0].rating),
        ("Fake SIN", 3)
    );
    let licences = d.items[0]
        .children
        .iter()
        .map(|c| (c.name.as_str(), c.rating));
    assert_eq!(licences.collect::<Vec<_>>(), [("Fake License", 3); 4]);
    assert_eq!(d.items_price().0, 0.0);

    // The persona isn't gear.
    d.qualities = vec![quality(&pool, "Technomancer", "").await];
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.items.is_empty());

    d.qualities = vec![quality(&pool, "Busted Cyberware", "").await];
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(d.items.len(), 1);
    assert_eq!(d.items[0].name, "Busted Ware");
    assert_eq!(d.essence().essence.0, 550);

    d.qualities.clear();
    let order = shop::Order::of("bioware/biowares", "Revitalization");
    let mut id = || "r".to_string();
    let offer = shop::offer(&pool, &d, &order, None, &mut id).await;
    d.items = vec![offer.unwrap().item];
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(d.items.len(), 2);
    let with = d.essence().essence.0;
    d.items.truncate(1);
    assert_eq!(with, d.essence().essence.0 + 10);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_quality_can_be_picked() {
    let pool = game().await;
    let mut d = human();
    let picky = quality(&pool, "Prototype Transhuman", "Allergy (Common, Mild)").await;
    let pick = options(&pool, Edition::SR5, picky.data.as_ref().unwrap());
    let pick = pick.await.unwrap().unwrap();
    assert!(pick.options.contains(&"Allergy (Common, Mild)".to_string()));
    d.qualities = vec![picky];
    settle(&pool, &mut d, 6.0).await.unwrap();
    let given = &d.qualities[1];
    assert_eq!(given.name, "Allergy (Common, Mild)");
    assert!(given.free && given.quality_type == QualityType::Negative);

    let power = "Infected Optional Power: Fear";
    let full = quality(&pool, power, "").await.cost;
    for (drawback, off) in [("None", 0), ("Scales", 3)] {
        let chimera = quality(&pool, "Wildcard Chimera", &format!("{power}, {drawback}")).await;
        let pick = options(&pool, Edition::SR5, chimera.data.as_ref().unwrap());
        let pick = pick.await.unwrap().unwrap();
        assert!(pick.parts[0].contains(&power.to_string()));
        assert!(pick.parts[1].contains(&drawback.to_string()));
        d.qualities = vec![chimera];
        settle(&pool, &mut d, 6.0).await.unwrap();
        let taken = d.qualities.iter().find(|q| q.name == power).unwrap();
        assert_eq!((taken.cost, taken.free), (full - off, false));
        assert_eq!(d.qualities.iter().any(|q| q.name == drawback), off > 0);
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_apprentice_learns_one_kind_of_spell() {
    let pool = game().await;
    let mut d = human();
    let apprentice = quality(&pool, "Apprentice", "Health, Spirit of Air").await;
    let pick = options(&pool, Edition::SR5, apprentice.data.as_ref().unwrap());
    let pick = pick.await.unwrap().unwrap();
    assert!(pick.parts[0].contains(&"Health".to_string()));
    assert!(pick.parts[1].contains(&"Spirit of Air".to_string()));
    d.qualities = vec![apprentice];
    let known = magic::spells_allowed(&pool, &d).await.unwrap().unwrap();
    assert!(known.contains(&"Heal".to_string()));
    assert!(!known.contains(&"Manabolt".to_string()));
    d.qualities.clear();
    assert_eq!(magic::spells_allowed(&pool, &d).await.unwrap(), None);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_way_brings_its_mentor_free_and_muscle_toner_stops_celerity() {
    let pool = game().await;
    let mut d = human();
    for name in ["The Beast's Way", "Mentor Spirit"] {
        d.qualities.push(quality(&pool, name, "Bear").await);
    }
    assert_eq!(qualities::uncounted(&d).ids, ["Mentor Spirit"]);

    let mut d = human();
    d.qualities = vec![quality(&pool, "Celerity", "").await];
    let run = |d: &CharacterDraft| SR5Rules.apply_improvements(&d.as_base(), &[]).unapplied;
    assert!(run(&d).iter().all(|u| !u.contains("switched off")));
    let order = shop::Order {
        grade: Some("Standard".to_string()),
        ..shop::Order::of("bioware/biowares", "Muscle Toner")
    };
    let mut id = || "t".to_string();
    let offer = shop::offer(&pool, &d, &order, None, &mut id).await;
    d.items = vec![offer.unwrap().item];
    assert!(
        run(&d)
            .iter()
            .any(|u| *u == "Celerity: switched off by Muscle Toner")
    );
}
