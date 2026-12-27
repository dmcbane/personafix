//! What mentor spirits, traditions, foci and qualities bring the Awakened.

use personafix_core::engine::magic::{MENTOR, TRADITION};
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, CHOICE, MagicTradition},
    qualities::Quality,
};
use personafix_data::{choices::options, grants::settle, magic, shop};
use serde_json::{Value, json};
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

fn draft(talent: MagicTradition) -> CharacterDraft {
    serde_json::from_value(json!({
        "name": "", "edition": "SR5", "metatype": "Human", "magic_tradition": talent,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": 5,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

async fn item(pool: &SqlitePool, kind: &str, name: &str) -> OwnedItem {
    let found = shop::describe(pool, Edition::SR5, kind, name)
        .await
        .unwrap();
    OwnedItem {
        id: name.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        data: found.data,
        ..Default::default()
    }
}

/// The mentor with the bonus of this number picked.
async fn mentor(pool: &SqlitePool, name: &str, choice: usize) -> OwnedItem {
    let mut mentor = item(pool, MENTOR, name).await;
    let picked = mentor.data["choices"]["choice"][choice].clone();
    mentor.children.push(OwnedItem {
        id: format!("{name} choice"),
        kind: CHOICE.to_string(),
        name: picked["name"].as_str().unwrap().to_string(),
        data: picked,
        ..Default::default()
    });
    mentor
}

async fn quality(pool: &SqlitePool, name: &str) -> Quality {
    let found = shop::describe(pool, Edition::SR5, "qualities/qualities", name);
    Quality {
        id: name.to_string(),
        name: name.to_string(),
        data: Some(found.await.unwrap().data),
        ..Default::default()
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn mentors_bring_qualities() {
    let pool = game().await;
    for name in ["Badger", "Boar", "Eagle", "Gambler", "Tohu Wa-Bohu"] {
        let mut d = draft(MagicTradition::Magician);
        d.items.push(item(&pool, MENTOR, name).await);
        let notes = settle(&pool, &mut d, 6.0).await.unwrap();
        assert!(notes.is_empty(), "{name}: {notes:?}");
        assert!(!d.qualities.is_empty(), "{name}");
        assert!(d.qualities.iter().all(|q| q.free));
        d.items.clear();
        settle(&pool, &mut d, 6.0).await.unwrap();
        assert!(d.qualities.is_empty(), "{name}");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_tradition_and_mentor_brings_what_it_says() {
    let pool = game().await;
    for kind in [TRADITION, MENTOR] {
        for listed in shop::list(&pool, Edition::SR5, kind).await.unwrap() {
            let mut d = draft(MagicTradition::MysticAdept);
            let found = item(&pool, kind, &listed.name).await;
            let qualities = &found.data["bonus"]["addqualities"]["addquality"];
            let wanted = qualities
                .as_array()
                .map_or(usize::from(!qualities.is_null()), Vec::len);
            d.items.push(found);
            let notes = settle(&pool, &mut d, 6.0).await.unwrap();
            assert_eq!(
                d.qualities.len() + notes.len(),
                wanted,
                "{}: {notes:?}",
                listed.name
            );
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn free_powers_come_and_go_and_keep_what_was_picked() {
    let pool = game().await;
    let mut d = draft(MagicTradition::Adept);
    // Dragonslayer for adepts: Enhanced Accuracy for a skill of choice, and Danger Sense.
    let dragonslayer = item(&pool, MENTOR, "Dragonslayer").await;
    let choices = dragonslayer.data["choices"]["choice"].as_array().unwrap();
    let n = choices
        .iter()
        .position(|c| c["bonus"]["specificpower"].is_array());
    d.items
        .push(mentor(&pool, "Dragonslayer", n.unwrap()).await);
    settle(&pool, &mut d, 6.0).await.unwrap();
    let names: Vec<_> = d.adept_powers.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Danger Sense", "Enhanced Accuracy (skill)"]);
    assert!(d.adept_powers.iter().all(|p| p.granted && p.data.is_some()));

    d.adept_powers[1].choice = "Automatics".to_string();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(d.adept_powers.len(), 2);
    assert_eq!(d.adept_powers[1].choice, "Automatics");

    // Levels the player bought stay when the mentor goes.
    d.adept_powers[0].granted = false;
    d.adept_powers[0].rating = 2;
    d.items.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(d.adept_powers.len(), 1);

    // A magician has no use for them.
    let mut d = draft(MagicTradition::Magician);
    d.items
        .push(mentor(&pool, "Dragonslayer", n.unwrap()).await);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.adept_powers.is_empty());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_qi_focus_brings_its_power_while_bonded() {
    let pool = game().await;
    let mut d = draft(MagicTradition::Adept);
    let mut focus = item(&pool, "gear/gears", "Qi Focus").await;
    focus.rating = 2;
    focus.choice = "Combat Sense".to_string();
    d.items.push(focus);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.adept_powers.is_empty());
    d.items[0].bonded = true;
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(d.adept_powers[0].name, "Combat Sense");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn traditions_and_qualities_bring_metamagics_and_spells() {
    let pool = game().await;
    let mut d = draft(MagicTradition::Magician);
    d.items.push(item(&pool, TRADITION, "Guardian Order").await);
    d.qualities.push(quality(&pool, "Seer").await);
    d.qualities.push(quality(&pool, "Alchemical Armorer").await);
    for _ in 0..2 {
        settle(&pool, &mut d, 6.0).await.unwrap();
        let learned = d.items.iter().filter(|i| i.kind != TRADITION);
        let mut learned: Vec<_> = learned.map(|i| i.name.as_str()).collect();
        learned.sort();
        assert_eq!(learned, ["Masking", "Psychometry", "Sensing"]);
        assert_eq!(d.spells.len(), 1);
        assert_eq!(d.spells[0].name, "Alter Ballistics");
        assert!(d.spells[0].alchemical && d.spells[0].free);
    }
    d.items.retain(|i| i.kind != TRADITION);
    d.qualities.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.items.is_empty() && d.spells.is_empty());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn picks_for_magic_are_offered() {
    let pool = game().await;
    let ask = async |data: Value| options(&pool, Edition::SR5, &data).await.unwrap().unwrap();
    let custom = item(&pool, TRADITION, "Custom").await;
    let drain = ask(custom.data).await;
    assert_eq!(drain.options.len(), 5);
    assert!(drain.options.contains(&"{WIL} + {CHA}".to_string()));
    let focus = item(&pool, "gear/gears", "Qi Focus").await;
    let powers = ask(focus.data).await;
    assert!(!powers.open && powers.options.contains(&"Killing Hands".to_string()));
    let witch = quality(&pool, "Hedge Witch/Wizard").await;
    let kinds = ask(witch.data.unwrap()).await;
    assert_eq!(kinds.options[0], "Combat");
    let conjurer = quality(&pool, "Dedicated Conjurer").await;
    let spirits = ask(conjurer.data.unwrap()).await;
    assert!(spirits.options.contains(&"Spirit of Air".to_string()));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn mentors_offer_their_bonuses_in_sets() {
    let pool = game().await;
    let mut ids = (1..).map(|n: u32| n.to_string());
    let mut id = || ids.next().unwrap();
    let doom = magic::mentor_choices(&pool, Edition::SR5, MENTOR, "Doom", &mut id);
    let doom = doom.await.unwrap();
    let sets: Vec<&str> = doom.iter().map(|c| c.set.as_str()).collect();
    assert_eq!(sets, ["1", "1", "2", "2"]);
    assert_eq!(doom[2].item.name, "Magician: +2 dice for Combat spells");
    // "+2 to a Combat Skill" asks which.
    let options = &doom[1].pick.as_ref().unwrap().options;
    assert!(options.contains(&"Pistols".to_string()));
    let lion = magic::mentor_choices(&pool, Edition::SR4, MENTOR, "Lion", &mut id);
    assert!(lion.await.unwrap().is_empty());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_power_given_twice_is_there_twice_each_for_its_own_purpose() {
    let pool = game().await;
    let mut draft = draft(MagicTradition::Adept);
    draft.items = vec![mentor(&pool, "Dog", 1).await];
    settle(&pool, &mut draft, 6.0).await.unwrap();
    assert_eq!(draft.adept_powers.len(), 2);
    assert_ne!(draft.adept_powers[0].id, draft.adept_powers[1].id);
    draft.adept_powers[0].choice = "Low-Light Vision".to_string();
    settle(&pool, &mut draft, 6.0).await.unwrap();
    let choices: Vec<&str> = draft
        .adept_powers
        .iter()
        .map(|p| p.choice.as_str())
        .collect();
    assert_eq!(choices, ["Low-Light Vision", ""]);
    draft.items.clear();
    settle(&pool, &mut draft, 6.0).await.unwrap();
    assert!(draft.adept_powers.is_empty());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn gifts_the_game_data_lacks_are_named() {
    let pool = game().await;
    let mut draft = draft(MagicTradition::Magician);
    draft.items = vec![OwnedItem {
        id: "order".to_string(),
        kind: TRADITION.to_string(),
        data: json!({"bonus": {"addmetamagic": "Unheard Of", "addspell": "Never Seen"}}),
        ..Default::default()
    }];
    let notes = settle(&pool, &mut draft, 6.0).await.unwrap();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[0].contains("Unheard Of") && notes[1].contains("Never Seen"));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn reagents_and_formulae_can_say_what_they_are_for() {
    let pool = game().await;
    let ask = async |edition, name: &str| {
        let found = shop::describe(&pool, edition, "gear/gears", name).await;
        options(&pool, edition, &found.unwrap().data).await.unwrap()
    };
    let reagents = ask(Edition::SR5, "Reagents, per dram").await.unwrap();
    assert!(reagents.optional && !reagents.without.is_empty());
    assert!(reagents.options.contains(&"Hermetic".to_string()));
    let formula = ask(Edition::SR4, "Health Formulae").await.unwrap();
    assert!(formula.optional && !formula.options.is_empty());
    let all: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, category FROM catalog WHERE edition = 'SR4' AND kind = 'spells/spells'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for (name, category) in all {
        assert_eq!(
            formula.options.contains(&name),
            category == "Health",
            "{name}"
        );
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn innate_spells_are_known() {
    let pool = game().await;
    let innate = item(&pool, "critterpowers/powers", "Innate Spell").await;
    let pick = options(&pool, Edition::SR5, &innate.data).await.unwrap();
    let pick = pick.unwrap();
    assert!(!pick.optional && !pick.open);
    let spells = [pick.options[0].clone(), pick.options[1].clone()];
    let names =
        |d: &CharacterDraft| -> Vec<String> { d.spells.iter().map(|s| s.name.clone()).collect() };

    let mut d = draft(MagicTradition::Magician);
    d.items.push(innate);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.spells.is_empty(), "nothing was picked");
    d.items[0].choice = spells[0].clone();
    for _ in 0..2 {
        settle(&pool, &mut d, 6.0).await.unwrap();
        assert_eq!(names(&d), [spells[0].clone()]);
        assert!(d.spells[0].free);
    }
    d.items[0].choice = spells[1].clone();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(names(&d), [spells[1].clone()]);
    d.items.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.spells.is_empty());

    // The power of an adept does the same.
    let found = shop::describe(&pool, Edition::SR5, "powers/powers", "Adept Spell").await;
    let mut d = draft(MagicTradition::Adept);
    let mut power = AdeptPower::new("p".to_string(), found.unwrap().data).unwrap();
    power.choice = spells[0].clone();
    d.adept_powers.push(power);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(names(&d), [spells[0].clone()]);
}
