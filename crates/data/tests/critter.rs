//! Powers of critters that characters have.

use std::collections::BTreeSet;

use personafix_core::engine::critter::POWER;
use personafix_core::model::{
    character::CharacterDraft, edition::Edition, items::OwnedItem, qualities::Quality,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use personafix_data::{choices::options, critter, grants::settle, metatypes, shop};
use serde_json::json;
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

async fn draft(
    pool: &SqlitePool,
    edition: Edition,
    metatype: &str,
    kin: Option<&str>,
) -> CharacterDraft {
    let mut draft: CharacterDraft = serde_json::from_value(json!({
        "name": "", "edition": edition, "metatype": metatype, "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": null,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap();
    let all = metatypes::list(pool, edition).await.unwrap().into_iter();
    let mut limits = all.map(|o| o.limits);
    let mine = |l: &personafix_core::model::attributes::RacialLimits| {
        l.metatype.name() == metatype && l.metavariant.as_deref() == kin
    };
    draft.racial_limits = Some(limits.find(mine).unwrap());
    draft
}

async fn quality(pool: &SqlitePool, edition: Edition, name: &str, choice: &str) -> Quality {
    let found = shop::describe(pool, edition, "qualities/qualities", name);
    Quality {
        id: name.to_string(),
        name: name.to_string(),
        choice: choice.to_string(),
        data: Some(found.await.unwrap().data),
        ..Default::default()
    }
}

fn labels(draft: &CharacterDraft) -> Vec<String> {
    let powers = draft.items.iter().filter(|i| i.kind == POWER);
    powers.map(OwnedItem::label).collect()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_infected_has_its_powers_and_the_one_it_picked() {
    let pool = game().await;
    let mut d = draft(&pool, Edition::SR5, "Elf", None).await;
    let mut banshee = quality(&pool, Edition::SR5, "Infected: Banshee", "").await;
    let pick = options(&pool, Edition::SR5, banshee.data.as_ref().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(pick.parts.len(), 5);
    assert_eq!(pick.parts[4][1], "Immunity (Toxins)");
    banshee.choice = "BOD, STR, WIL, CHA, Immunity (Toxins)".to_string();
    d.qualities = vec![banshee];
    let notes = settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(notes, Vec::<String>::new());
    let mine = labels(&d);
    let now = SR5Rules.apply_improvements(&d.as_base(), &[]);
    assert_eq!(now.unapplied, Vec::<String>::new());
    assert_eq!(now.computed_attributes.body, 4);
    for power in ["Essence Drain", "Immunity (Age)", "Immunity (Toxins)"] {
        assert!(mine.contains(&power.to_string()), "{power}: {mine:?}");
    }
    // Asked again, nothing comes twice.
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(labels(&d), mine);

    let offers = critter::offers(&pool, &d).await.unwrap();
    let named = |name: &str| offers.iter().find(|o| o.name == name).unwrap();
    assert!(offers.iter().all(|o| o.category == "Infected"));
    assert_eq!(
        (named("Silence").karma, named("Silence").blocked.len()),
        (9, 0)
    );
    assert_eq!(named("Gnashing Teeth").blocked, ["Needs Infected: Gnawer"]);
    assert_eq!(named("Drag Down").blocked, ["Needs Nibiinaabe"]);

    d.qualities.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(labels(&d), Vec::<String>::new());
    assert!(critter::offers(&pool, &d).await.unwrap().is_empty());
}

/// SR4's data has them beside the bonus of the quality, not in it.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_infected_of_sr4_has_its_powers() {
    let pool = game().await;
    let mut d = draft(&pool, Edition::SR4, "Human", None).await;
    d.qualities = vec![quality(&pool, Edition::SR4, "Infected: Vampire", "").await];
    let notes = settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(notes, Vec::<String>::new());
    let mine = labels(&d);
    let data = d.qualities[0].data.as_ref().unwrap();
    assert_eq!(
        mine.len(),
        data["powers"]["power"].as_array().unwrap().len()
    );
    let now = SR4Rules.apply_improvements(&d.as_base(), &[]);
    assert_eq!(now.unapplied, Vec::<String>::new());
    let feeding = personafix_core::engine::feeding::of(&now).unwrap();
    assert_eq!((feeding.now, feeding.most), (500, 1200));
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(labels(&d), mine);
    // Those from a Chummer file have ids of their own.
    let mut imported = d.clone();
    for (n, item) in imported.items.iter_mut().enumerate() {
        item.id = format!("file{n}");
    }
    settle(&pool, &mut imported, 6.0).await.unwrap();
    assert_eq!(labels(&imported), mine);
    d.qualities.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(labels(&d), Vec::<String>::new());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn metatypes_bring_theirs() {
    let pool = game().await;
    let mut wolf = draft(&pool, Edition::SR4, "Wolf Shapeshifter", Some("Elf")).await;
    settle(&pool, &mut wolf, 6.0).await.unwrap();
    let mine = labels(&wolf);
    assert_eq!(mine.len(), 8, "{mine:?}");
    assert_eq!(mine.last().unwrap(), "Shift (Elf)");

    for (edition, ballistic) in [(Edition::SR4, 2), (Edition::SR5, 8)] {
        let mut naga = draft(&pool, edition, "Naga", None).await;
        let rules: &dyn CharacterRules = match edition {
            Edition::SR4 => &SR4Rules,
            Edition::SR5 | Edition::SR6 => &SR5Rules,
        };
        let armor =
            |d: &CharacterDraft| rules.apply_improvements(&d.as_base(), &[]).effective_armor;
        let before = armor(&naga);
        settle(&pool, &mut naga, 6.0).await.unwrap();
        assert_eq!(armor(&naga), before + ballistic, "{edition}");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn free_spirits_pay_in_power_points() {
    let pool = game().await;
    let d = draft(&pool, Edition::SR4, "Free Spirit", None).await;
    let offers = critter::offers(&pool, &d).await.unwrap();
    let names: BTreeSet<&str> = offers.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names.len(), 29);
    let aura = offers.iter().find(|o| o.name == "Aura Masking").unwrap();
    assert_eq!((aura.points, aura.karma), (Some(3.0), 0));
}

/// Every power that anything a player can have brings is one the game data knows.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_power_that_comes_with_something_is_known() {
    let pool = game().await;
    let mut given = 0;
    for edition in [Edition::SR4, Edition::SR5] {
        for option in metatypes::list(&pool, edition).await.unwrap() {
            let mut d = draft(&pool, edition, "Human", None).await;
            d.racial_limits = Some(option.limits);
            let notes = settle(&pool, &mut d, 6.0).await.unwrap();
            assert_eq!(notes, Vec::<String>::new());
            given += labels(&d).len();
        }
        for listing in shop::list(&pool, edition, "qualities/qualities")
            .await
            .unwrap()
        {
            let mut q = quality(&pool, edition, &listing.name, "").await;
            let mut d = draft(&pool, edition, "Human", None).await;
            let data = q.data.as_ref().unwrap();
            if !data["bonus"]["optionalpowers"].is_null() {
                let pick = options(&pool, edition, data).await.unwrap().unwrap();
                q.choice = pick.parts.last().unwrap()[0].clone();
            }
            d.qualities = vec![q];
            for want in critter::brought(&pool, &d).await.unwrap() {
                let found = shop::describe(&pool, edition, POWER, &want.name).await;
                assert!(found.is_ok(), "{}: {want:?}", listing.name);
                given += 1;
            }
        }
    }
    assert!(given > 1_000, "{given}");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn those_awakened_by_nature_have_magic() {
    let pool = game().await;
    let magic = |d: &CharacterDraft| {
        let rules: &dyn CharacterRules = match d.edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        let now = rules.apply_improvements(&d.as_base(), &[]);
        now.computed_attributes.magic
    };
    let being = |edition, race, kin, expected| (edition, race, kin, expected);
    for (edition, race, kin, expected) in [
        being(Edition::SR5, "Shapeshifter: Canine", Some("Human"), Some(1)),
        being(Edition::SR5, "Pixie", None, Some(1)),
        being(Edition::SR5, "Elf", None, None),
        being(Edition::SR5, "A.I.", None, None),
        being(Edition::SR4, "Wolf Shapeshifter", Some("Elf"), Some(1)),
        being(Edition::SR4, "Free Spirit", None, Some(2)),
        being(Edition::SR4, "Elf", None, None),
    ] {
        let mut d = draft(&pool, edition, race, kin).await;
        settle(&pool, &mut d, 6.0).await.unwrap();
        assert_eq!(magic(&d), expected, "{edition} {race}");
    }
    for edition in [Edition::SR4, Edition::SR5] {
        let all = shop::list(&pool, edition, "qualities/qualities").await;
        let all = all.unwrap().into_iter().map(|o| o.name);
        let infected: Vec<String> = all.filter(|n| n.starts_with("Infected: ")).collect();
        assert!(infected.len() > 10);
        for name in infected {
            let mut d = draft(&pool, edition, "Human", None).await;
            d.qualities = vec![quality(&pool, edition, &name, "").await];
            assert_eq!(magic(&d), Some(1), "{edition} {name}");
        }
    }
}
