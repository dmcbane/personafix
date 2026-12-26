use super::*;
use crate::shop::tests::{game, human};
use personafix_core::model::attributes::Metatype;
use personafix_core::model::{build::BuildSettings, house_rules::HouseRules};
use serde_json::json;

fn ids() -> impl FnMut() -> String + Send {
    let mut n = 0;
    move || {
        n += 1;
        format!("new-{n}")
    }
}

async fn by_name(pool: &SqlitePool, draft: &CharacterDraft, name: &str) -> PackOffer {
    let all = list(pool, draft.edition).await.unwrap();
    let pack = all.iter().find(|p| p.name == name).unwrap();
    offer(pool, draft, &pack.id, &mut ids()).await.unwrap()
}

/// A kit that isn't in the game data.
async fn fill(draft: &CharacterDraft, data: Value) -> PackOffer {
    let pool = game().await;
    let mut id = ids();
    let mut kit = filling(&pool, draft, &mut id);
    kit.fill(&data).await.unwrap();
    kit.finish(draft)
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn attributes_follow_the_metatype() {
    let data = json!({"attributes": {"bod": "5", "cha": "3", "mag": "4"}});
    let mut draft = human(Edition::SR4);
    let edge = draft.attributes.edge;
    let kit = fill(&draft, data.clone()).await;
    let a = &kit.draft.attributes;
    assert_eq!((a.body, a.charisma, a.edge), (5, 3, edge));
    assert_eq!(a.magic, None);
    assert!(kit.notes[0].contains("Magic 4"), "{:?}", kit.notes);

    draft.metatype = Metatype::Ork;
    draft.racial_limits = SR4Rules.racial_limits(&draft.metatype);
    draft.attributes.magic = Some(1);
    let kit = fill(&draft, data).await;
    let a = &kit.draft.attributes;
    assert_eq!((a.body, a.charisma, a.magic), (8, 2, Some(4)));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn skills_arent_bought_twice() {
    let mut draft = human(Edition::SR4);
    let single =
        json!({"skills": {"skill": {"name": "Pistols", "rating": "40", "spec": "Tasers"}}});
    let kit = fill(&draft, single.clone()).await;
    let pistols = &kit.draft.skills[0];
    assert_eq!((pistols.rating, pistols.specializations.len()), (6, 1));
    assert_eq!(kit.contents, ["Pistols (Tasers) 6"]);

    draft.skills = kit.draft.skills.clone();
    let group = json!({"skills": {"skillgroup": {"name": "Firearms", "rating": "3"}}});
    let kit = fill(&draft, group).await;
    assert!(kit.draft.skills.is_empty());
    assert_eq!(kit.draft.skill_groups[0].skills.len(), 3);
    let again = fill(&kit.draft, single).await;
    assert!(again.draft.skills.is_empty());
    assert_eq!(again.notes, ["Pistols is in the group Firearms already."]);
    assert_eq!(again.refused, ["There is nothing in it."]);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_lower_rating_is_said() {
    let skill = |rating: &str| json!({"skills": {"skill": {"name": "Pistols", "rating": rating}}});
    let high = fill(&human(Edition::SR4), skill("5")).await;
    assert!(high.notes.is_empty());
    let low = fill(&high.draft, skill("2")).await;
    assert_eq!(low.notes, ["Pistols goes down from 5 to 2."]);
}

/// Some entries share a name, such as the cameras of SR5.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn the_category_says_which() {
    for category in ["Vision Devices", "Sensor Functions"] {
        let gear = json!({"name": "Camera", "category": category, "rating": "many"});
        let kit = fill(&human(Edition::SR5), json!({"gears": {"gear": gear}})).await;
        assert_eq!(kit.draft.items[0].field("category"), category);
        assert_eq!(kit.notes[0], "Camera: many isn't a number, so it is 1.");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn talents_wake_the_magic() {
    let magician = json!({"qualities": {"positive": {"quality": "Magician"}}});
    let kit = fill(&human(Edition::SR4), magician.clone()).await;
    assert_eq!(kit.draft.attributes.magic, Some(1));
    assert_eq!(kit.draft.magic_tradition, Some(MagicTradition::Magician));
    assert!(!kit.draft.qualities[0].free);
    // Once is enough.
    let again = fill(&kit.draft, magician).await;
    assert_eq!(again.draft.qualities.len(), 1);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn whats_in_a_kit_belongs_to_the_right_things() {
    let pool = game().await;
    let draft = human(Edition::SR4);
    let kit = by_name(&pool, &draft, "Air Combat Drones II").await;
    let tower = kit
        .draft
        .items
        .iter()
        .find(|i| i.name.starts_with("GTS"))
        .unwrap();
    let mounts = tower
        .children
        .iter()
        .filter(|c| c.name.starts_with("Weapon Mount"));
    assert_eq!(
        mounts.flat_map(|m| &m.children).next().unwrap().name,
        "Walther MA-2100"
    );
    assert!(draft.items.is_empty());
    let kit = by_name(&pool, &draft, "Light Mage Gear").await;
    assert!(kit.draft.items.iter().any(|i| i.name == "Spirit of Air"));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn other_books_refuse_a_kit() {
    let mut draft = human(Edition::SR4);
    let sword = json!({"weapons": {"weapon": {"name": "Bayonet"}}});
    assert!(fill(&draft, sword.clone()).await.refused.is_empty());
    let build = draft.build.insert(BuildSettings::standard(Edition::SR4));
    build.house = HouseRules {
        books: Some(vec!["SR4".to_string()]),
        ..Default::default()
    };
    let kit = fill(&draft, sword).await;
    assert!(
        kit.refused[0].contains("Bayonet is from AR"),
        "{:?}",
        kit.refused
    );
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_kit_that_never_ends_is_an_error() {
    let clubs = vec![json!({"name": "Club"}); 600];
    let pool = game().await;
    let draft = human(Edition::SR5);
    let mut id = ids();
    let mut kit = filling(&pool, &draft, &mut id);
    let data = json!({"weapons": {"weapon": clubs}});
    assert!(kit.fill(&data).await.is_err());
}

#[tokio::test]
async fn own_kits_are_copies() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    let item = |id: &str, kind: &str| OwnedItem {
        id: id.to_string(),
        kind: kind.to_string(),
        name: id.to_string(),
        quantity: 1.0,
        data: json!({"cost": "100"}),
        ..Default::default()
    };
    let gun = OwnedItem {
        loaded: "ammo".to_string(),
        children: vec![item("scope", "weapons/accessories")],
        ..item("gun", "weapons/weapons")
    };
    let items = [
        gun,
        item("ammo", "gear/gears"),
        item("spirit", "traditions/spirits"),
        item("granted:1", "gear/gears"),
    ];
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let kit = offer_items(&pool, &human(edition), &items, &mut ids());
        assert_eq!(kit.contents, ["gun", "ammo"]);
        assert_eq!(kit.cost, 300.0);
        let (gun, ammo) = (&kit.draft.items[0], &kit.draft.items[1]);
        assert_eq!(
            (gun.id.as_str(), gun.children[0].id.as_str()),
            ("new-1", "new-2")
        );
        assert_eq!(gun.loaded, ammo.id);
    }
    assert!(
        !offer_items(&pool, &human(Edition::SR5), &[], &mut ids())
            .refused
            .is_empty()
    );
}

/// Kits whose number of points isn't the price of what they name. Listed thing by thing, each has
/// the entry's own price, times rating and number; the points were set by whoever wrote the kit.
const OTHER_PRICE: [&str; 34] = [
    "Light Augmented Speed Boost Option 2 (Alphaware)",
    "Multi-Shooter",
    "Focus Addict (Combat)",
    "Focus Addict (Detection)",
    "Focus Addict (Health)",
    "Focus Addict (Illusion)",
    "Focus Addict (Manipulation)",
    "Forging Kit",
    "Spy Car",
    "Classic Rigger Van",
    "Getaway Car",
    "Hacker Pack",
    "Clasic Samurai Pack",
    "Monowhip Pack",
    "Basic Bowman Pack",
    "Advanced Bowman Pack",
    "Light Security Pack",
    "Box of Grenades #2",
    "Neon Nights Pack",
    "Basic Combat Eyes Pack",
    "Advanced Combat Eyes Pack",
    "Eagle Eyes Pack",
    "Advanced Rigger Pack",
    "Street Samurai Classic Pack",
    "Mechanic Shop Pack",
    "Surveillance Pack",
    "Racing Bike Pack",
    "Off Road Pack",
    "Advanced Decker Pack",
    "Basic Spy Drone Pack",
    "Advanced Spy Drone Pack",
    "Basic Combat Drone Pack",
    "Advanced Combat Drone Pack",
    "Runnerhub Pennypincher Pack",
];

/// Kits say how many points of nuyen they take, which is a price somebody else worked out.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_kit_is_complete_and_costs_what_it_says() {
    let pool = game().await;
    let (mut incomplete, mut other, mut same) = (vec![], vec![], 0);
    for (edition, count, nuyen) in [(Edition::SR4, 172, 5000.0), (Edition::SR5, 80, 2000.0)] {
        let all = catalog::listed(&pool, edition, PACK).await.unwrap();
        assert_eq!(all.len(), count);
        let draft = human(edition);
        for pack in all {
            let mut id = ids();
            let kit = offer(&pool, &draft, &pack.id, &mut id);
            let kit = kit.await.unwrap();
            assert_eq!(kit.refused, Vec::<String>::new(), "{}", pack.name);
            let unread = |n: &String| n.contains("isn't a number");
            assert!(!kit.notes.iter().any(unread), "{}", pack.name);
            if kit.notes.iter().any(|n| n.starts_with("It comes without")) {
                incomplete.push(pack.name.clone());
            }
            match text(&pack.data, "nuyenbp").parse::<f64>() {
                Ok(points) if (kit.cost / nuyen).ceil() == points => same += 1,
                Ok(_) => other.push(pack.name),
                Err(_) => {}
            }
        }
    }
    // Two want an accessory, and one a helmet, that the game data doesn't have.
    let lacking = [
        "Neon Nights Pack",
        "Runnerhub Basic Gear Pack",
        "Runnerhub Pennypincher Pack",
    ];
    assert_eq!(incomplete, lacking);
    assert_eq!(other, OTHER_PRICE);
    assert_eq!(same, 107);
}
