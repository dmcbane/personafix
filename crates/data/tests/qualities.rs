//! Qualities that come with something else, and what can be picked for one.

use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    items::{ByHand, MADE_UP, OwnedItem},
    magic::MagicTradition,
    qualities::{GRANTED, Quality},
    said::Said,
};
use personafix_core::rules::traits::CharacterRules;
use personafix_data::{choices::options, grants::settle, metatypes, shop};
use serde_json::{Value, json};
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
    race: &str,
    kin: Option<&str>,
) -> CharacterDraft {
    let all = metatypes::list(pool, edition).await.unwrap();
    let found = all
        .into_iter()
        .find(|m| m.limits.metatype.to_string() == race && m.limits.metavariant.as_deref() == kin);
    let limits = found.unwrap().limits;
    serde_json::from_value(json!({
        "id": "", "campaign_id": "", "name": "", "edition": edition,
        "metatype": limits.metatype, "racial_limits": limits,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

fn names(draft: &CharacterDraft) -> Vec<&str> {
    draft.qualities.iter().map(|q| q.name.as_str()).collect()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_metatypes_qualities_come_free_and_go_with_it() {
    let pool = game().await;
    for edition in [Edition::SR4, Edition::SR5] {
        let mut elf = draft(&pool, edition, "Elf", None).await;
        settle(&pool, &mut elf, 6.0).await.unwrap();
        assert_eq!(names(&elf), ["Low-Light Vision"]);
        assert!(elf.qualities[0].free && elf.qualities[0].id.starts_with(GRANTED));
        // Doing it again changes nothing.
        let before = elf.qualities.clone();
        settle(&pool, &mut elf, 6.0).await.unwrap();
        assert_eq!(elf.qualities, before);

        let human = draft(&pool, edition, "Human", None).await;
        elf.metatype = human.metatype;
        elf.racial_limits = human.racial_limits;
        settle(&pool, &mut elf, 6.0).await.unwrap();
        assert!(elf.qualities.is_empty());
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_metatype_and_variant_gets_all_its_qualities() {
    let pool = game().await;
    for edition in [Edition::SR4, Edition::SR5] {
        for m in metatypes::list(&pool, edition).await.unwrap() {
            let variant = m.limits.metavariant.clone();
            let race = m.limits.metatype.to_string();
            let mut d = draft(&pool, edition, &race, variant.as_deref()).await;
            let notes = settle(&pool, &mut d, 6.0).await.unwrap();
            assert!(notes.is_empty(), "{race} {variant:?}: {notes:?}");
            assert!(d.qualities.len() >= m.qualities.len(), "{race} {variant:?}");
        }
    }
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
async fn qualities_and_implants_bring_qualities() {
    let pool = game().await;
    let mut d = draft(&pool, Edition::SR5, "Human", None).await;
    d.qualities
        .push(quality(&pool, "Black Forest Native").await);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(
        names(&d),
        ["Black Forest Native", "Home Ground", "Home Ground"]
    );
    assert_eq!(d.qualities[2].choice, "Black Forest: Street Politics");
    assert_ne!(d.qualities[1].id, d.qualities[2].id);

    d.qualities.clear();
    let order =
        json!({"kind": "bioware/biowares", "name": "Neuro Retention Amplification", "rating": 0});
    let order = serde_json::from_value(order).unwrap();
    let mut n = 0;
    let mut id = || {
        n += 1;
        n.to_string()
    };
    let offer = shop::offer(&pool, &d, &order, None, &mut id).await.unwrap();
    d.items.push(offer.item);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(names(&d), ["Photographic Memory"]);
    // Bought before it came free: the player isn't left paying.
    let mut d = draft(&pool, Edition::SR5, "Elf", None).await;
    d.qualities.push(quality(&pool, "Low-Light Vision").await);
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert_eq!(names(&d), ["Low-Light Vision"]);
    assert!(d.qualities[0].free);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn picks_are_offered_from_the_game_data() {
    let pool = game().await;
    let ask = async |edition, bonus: Value| {
        options(&pool, edition, &json!({ "bonus": bonus }))
            .await
            .unwrap()
            .unwrap()
    };
    let attribute = json!({"selectattributes": {"selectattribute": {"excludeattribute": "EDG"}}});
    let p = ask(Edition::SR5, attribute).await;
    assert!(!p.open && p.options.contains(&"BOD".to_string()));
    assert!(!p.options.contains(&"EDG".to_string()));

    let skill = json!({"selectskill": {"@limittoattribute": "BOD,AGI,REA,STR", "val": "1"}});
    let p = ask(Edition::SR5, skill).await;
    assert!(p.options.contains(&"Pistols".to_string()));
    assert!(!p.options.contains(&"Hacking".to_string()));

    let group = json!({"selectskillgroup": {"@excludecategory": "Social Active"}});
    let p = ask(Edition::SR4, group).await;
    assert!(p.options.contains(&"Firearms".to_string()));
    assert!(!p.options.contains(&"Influence".to_string()));

    let p = ask(Edition::SR5, json!({"selecttext": ""})).await;
    assert!(p.open && p.options.is_empty());
    assert!(
        options(&pool, Edition::SR5, &json!({}))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_pick_that_needs_an_answer_has_one_to_give() {
    let pool = game().await;
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT edition, name, data_json FROM catalog
         WHERE edition IN ('SR4', 'SR5') AND kind NOT LIKE 'lifemodules%'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut asked = 0;
    for (edition, name, json) in rows {
        let data: Value = serde_json::from_str(&json).unwrap();
        let pick = options(&pool, edition.parse().unwrap(), &data).await;
        if let Some(pick) = pick.unwrap() {
            asked += 1;
            // The character's own contacts are the answers to some.
            let answered = match pick.parts.is_empty() {
                _ if pick.contact => true,
                true => pick.open || !pick.options.is_empty(),
                false => pick.parts.iter().all(|options| !options.is_empty()),
            };
            assert!(answered, "{edition} {name}");
        }
    }
    assert!(asked > 500, "{asked}");
}

/// SR4 too: it comes free with the quality and goes with it.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_sr4_quality_brings_a_contact() {
    let pool = game().await;
    let mut d = draft(&pool, Edition::SR4, "Human", None).await;
    let before = personafix_core::rules::sr4_bp::cost_contacts(&d);
    let bonus = json!({"addcontact":
        {"connection": "5", "forcedloyalty": "2", "free": "", "group": ""}});
    d.qualities = vec![Quality {
        id: "member".to_string(),
        name: "Member".to_string(),
        data: Some(json!({"name": "Member", "bonus": bonus})),
        ..Default::default()
    }];
    settle(&pool, &mut d, 6.0).await.unwrap();
    let one = &d.contacts[0];
    assert_eq!((one.connection, one.loyalty, one.free), (5, 2, true));
    assert_eq!(personafix_core::rules::sr4_bp::cost_contacts(&d), before);
    let wrong = personafix_core::rules::sr4::SR4Rules.validate_creation(&d);
    let wrong: Vec<_> = wrong.iter().map(|w| format!("{w:?}")).collect();
    assert!(!wrong.iter().any(|w| w.contains("ontact")), "{wrong:?}");
    d.qualities.clear();
    settle(&pool, &mut d, 6.0).await.unwrap();
    assert!(d.contacts.is_empty());
}

/// While the character is made, too, and for all editions that have such bonuses.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn bonuses_by_hand_bring_qualities_and_powers() {
    let pool = game().await;
    for edition in [Edition::SR4, Edition::SR5] {
        let mut d = draft(&pool, edition, "Human", None).await;
        d.magic_tradition = Some(MagicTradition::Adept);
        d.attributes.magic = Some(3);
        let power = |name: &str| json!({"name": name, "val": "1"});
        let mut bonus = json!({
            "@unique": "custom",
            "addqualities": {"addquality": "Guts"},
            "critterpowers": {"power": "Fear"},
        });
        if edition == Edition::SR5 {
            bonus["specificpower"] = power("Combat Sense");
        }
        d.items = vec![
            OwnedItem {
                id: "b".to_string(),
                kind: MADE_UP.to_string(),
                name: "Blessing".to_string(),
                equipped: true,
                data: json!({"name": "Blessing", "bonus": bonus}),
                ..Default::default()
            },
            OwnedItem {
                id: "ring".to_string(),
                kind: "gear/gears".to_string(),
                name: "Ring".to_string(),
                equipped: true,
                by_hand: ByHand {
                    bonus: json!({"addqualities": {"addquality": "Toughness"}}),
                    ..Default::default()
                },
                data: json!({"name": "Ring"}),
                ..Default::default()
            },
        ];
        assert_eq!(
            settle(&pool, &mut d, 6.0).await.unwrap(),
            Vec::<Said>::new()
        );
        assert_eq!(names(&d), ["Guts", "Toughness"], "{edition}");
        assert!(d.qualities.iter().all(|q| q.free));
        let fear = |d: &CharacterDraft| d.items.iter().filter(|i| i.name == "Fear").count();
        assert_eq!(fear(&d), 1);
        let powers = usize::from(edition == Edition::SR5);
        assert_eq!(d.adept_powers.len(), powers);

        d.items[0].equipped = false;
        d.items[1].equipped = false;
        settle(&pool, &mut d, 6.0).await.unwrap();
        assert_eq!((names(&d).len(), fear(&d), d.adept_powers.len()), (0, 0, 0));
    }
}
