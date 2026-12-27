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
    offer(pool, draft, &pack.id, "", &mut ids()).await.unwrap()
}

/// A kit that isn't in the game data.
async fn fill(draft: &CharacterDraft, data: Value) -> PackOffer {
    let pool = game().await;
    let mut id = ids();
    let mut kit = filling(&pool, draft, &mut id);
    kit.fill(&data, "").await.unwrap();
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
async fn a_martial_art_is_chosen() {
    let pool = game().await;
    let mut draft = human(Edition::SR4);
    let all = list(&pool, Edition::SR4).await.unwrap();
    let id = &all.iter().find(|p| p.name == "Black Belt").unwrap().id;
    let kit = offer(&pool, &draft, id, "", &mut ids()).await.unwrap();
    assert_eq!(kit.refused, ["Choose its martial art."]);
    let art = kit.arts[1].clone();
    let kit = offer(&pool, &draft, id, &art, &mut ids()).await.unwrap();
    assert!(kit.refused.is_empty());
    let own = |d: &CharacterDraft| d.items.iter().find(|i| i.kind == ART).cloned();
    let learned = own(&kit.draft).unwrap();
    assert_eq!((learned.name, learned.rating), (art.clone(), 1));
    // It can't be learned a second time.
    draft.items = kit.draft.items;
    let kit = offer(&pool, &draft, id, "", &mut ids()).await.unwrap();
    assert!(!kit.arts.contains(&art) && !kit.refused.is_empty());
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
    assert!(kit.fill(&data, "").await.is_err());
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
        let kit = offer_items(&pool, &human(edition), &items, false, &mut ids());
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
        !offer_items(&pool, &human(Edition::SR5), &[], false, &mut ids())
            .refused
            .is_empty()
    );
}

/// Kits whose number of points isn't the price of what they name, rounded up, by what the author did
/// instead. It isn't us: these entries had the same prices when the SR5 kits were written (Chummer's
/// history has every version), and since the SR4 data is public. Rounded down:
const ROUNDED_DOWN: [&str; 15] = [
    "Light Augmented Speed Boost Option 2 (Alphaware)",
    "Getaway Car",
    "Hacker Pack",
    "Basic Bowman Pack",
    "Advanced Bowman Pack",
    "Light Security Pack",
    "Box of Grenades #2",
    "Neon Nights Pack",
    "Basic Combat Eyes Pack",
    "Advanced Combat Eyes Pack",
    "Eagle Eyes Pack",
    "Mechanic Shop Pack",
    "Surveillance Pack",
    "Racing Bike Pack",
    "Basic Spy Drone Pack",
];

/// Exactly right without one of the things in them, and what that is.
const LEFT_OUT: [(&str, &str, f64); 9] = [
    ("Focus Addict (Combat)", "a focus", 15000.0),
    ("Focus Addict (Detection)", "a focus", 15000.0),
    ("Focus Addict (Health)", "a focus", 15000.0),
    ("Focus Addict (Illusion)", "a focus", 15000.0),
    ("Focus Addict (Manipulation)", "a focus", 15000.0),
    ("Forging Kit", "two of three Knowsofts", 12000.0),
    ("Advanced Spy Drone Pack", "the sensor", 3000.0),
    ("Basic Combat Drone Pack", "the sensor", 3000.0),
    (
        "Advanced Combat Drone Pack",
        "what is in the sensor",
        3000.0,
    ),
];

/// More than everything in them costs, or less without one thing accounting for it.
const OTHER: [&str; 10] = [
    "Multi-Shooter",
    "Spy Car",
    "Classic Rigger Van",
    "Clasic Samurai Pack",
    "Monowhip Pack",
    "Advanced Rigger Pack",
    "Street Samurai Classic Pack",
    "Off Road Pack",
    "Advanced Decker Pack",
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
            let kit = offer(&pool, &draft, &pack.id, "", &mut id);
            let kit = kit.await.unwrap();
            let refused = match kit.arts.is_empty() {
                true => vec![],
                false => vec!["Choose its martial art."],
            };
            assert_eq!(kit.refused, refused, "{}", pack.name);
            let unread = |n: &Said| n.contains("isn't a number");
            assert!(!kit.notes.iter().any(unread), "{}", pack.name);
            if kit.notes.iter().any(|n| n.starts_with("It comes without")) {
                incomplete.push(pack.name.clone());
            }
            let Ok(points) = text(&pack.data, "nuyenbp").parse::<f64>() else {
                continue;
            };
            let cost = kit.cost / nuyen;
            let name = pack.name.as_str();
            let left = LEFT_OUT.iter().find(|l| l.0 == name);
            if cost.ceil() == points {
                same += 1;
            } else if ROUNDED_DOWN.contains(&name) {
                assert_eq!(cost.floor(), points, "{name}");
            } else if let Some((_, _, less)) = left {
                assert_eq!((kit.cost - less) / nuyen, points, "{name}");
            } else {
                other.push(pack.name);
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
    assert_eq!(other, OTHER);
    assert_eq!(same, 107);
}

/// Whatever a kit of SR6 lacks or gets differently is said, and so is a price that isn't its own.
/// SR6_KITS names a file for a table of them all.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_sr6_kit_is_complete_or_says_what_is_missing() {
    let pool = game().await;
    let draft = human(Edition::SR6);
    let mut table = String::new();
    let mut count = 0;
    for pack in catalog::listed(&pool, Edition::SR6, PACK).await.unwrap() {
        let mut id = ids();
        let kit = offer(&pool, &draft, &pack.id, "", &mut id).await.unwrap();
        let nothing = many(&pack.data, "/things").is_empty();
        let refused = nothing.then_some("There is nothing in it.");
        let refused: Vec<_> = refused.into_iter().collect();
        assert_eq!(kit.refused, refused, "{}", pack.id);
        let printed = pack.data["nuyen"].as_f64().unwrap();
        let said = |start: &str| kit.notes.iter().any(|n| n.starts_with(start));
        let differs = (printed - kit.cost).abs() >= 1.0;
        assert_eq!(said("The book says"), differs, "{}", pack.id);
        let things = many(&pack.data, "/things").len();
        let lacks = many(&pack.data, "/lacks").len();
        let missing = kit
            .notes
            .iter()
            .filter(|n| n.starts_with("It comes without"));
        assert_eq!(missing.count(), lacks, "{}: {:?}", pack.id, kit.notes);
        assert!(things + lacks > 0, "{}", pack.id);
        let essence = pack.data["essence"].as_f64().unwrap_or(0.0);
        let notes: Vec<_> = kit.notes.iter().map(|n| n.to_string()).collect();
        table += &format!(
            "{}\t{printed}\t{}\t{essence}\t{}\t{}\n",
            pack.name,
            kit.cost,
            kit.essence,
            notes.join(" / ")
        );
        count += 1;
    }
    assert!(count > 0);
    if let Ok(file) = std::env::var("SR6_KITS") {
        std::fs::write(file, table).unwrap();
    }
}

/// Those of SR6 name their things by id, with parts that fill what an item came with.
#[tokio::test]
async fn a_kit_can_name_things_by_id() {
    let pool = crate::sr6_shop::tests::shop(&[
        (
            "vehicles/vehicles",
            json!({"name": "Cart", "cost": 500,
                "rules": {"includes": [{"kind": "vehicles/mods", "name": "Hook"},
                    {"kind": "vehicles/mods", "name": "Hook"}]}}),
        ),
        (
            "vehicles/mods",
            json!({"name": "Hook", "cost": 40, "rules": {"holds": ["Garden"]}}),
        ),
        (
            "weapons/weapons",
            json!({"name": "Hose", "cost": 100, "category": "Garden"}),
        ),
        (
            "gear/gears",
            json!({"name": "Seeds", "cost": "Rating * 5", "rated": true,
                "rules": {"highestRating": 4, "pick": {"open": true}}}),
        ),
    ])
    .await;
    let draft = human(Edition::SR6);
    let mut id = ids();
    let mut kit = filling(&pool, &draft, &mut id);
    let data = json!({
        "nuyen": 999,
        "things": [
            {"id": "vehicles/vehicles-Cart", "parts": [
                {"id": "vehicles/mods-Hook", "there": true, "parts": [{"id": "weapons/weapons-Hose", "wireless": false}]},
                {"id": "vehicles/mods-Hook", "there": true, "parts": [{"id": "weapons/weapons-Hose"}]},
                {"id": "vehicles/mods-Hook", "there": true},
            ]},
            {"id": "gear/gears-Seeds", "rating": 3, "quantity": 2, "choice": "Beans"},
            {"id": "gone"},
        ],
        "lacks": ["a scarecrow"],
        "remarks": ["Or peas."],
    });
    kit.fill(&data, "").await.unwrap();
    let kit = kit.finish(&draft);
    let cart = &kit.draft.items[0];
    let hooks: Vec<_> = cart.children.iter().map(|h| h.children.len()).collect();
    assert_eq!(hooks, [1, 1]);
    assert!(!cart.children[0].children[0].wireless && cart.children[1].children[0].wireless);
    let seeds = &kit.draft.items[1];
    assert_eq!((seeds.rating, seeds.quantity), (3, 2.0));
    assert_eq!((seeds.choice.as_str(), kit.cost), ("Beans", 730.0));
    for note in [
        "It comes without a scarecrow: the game data doesn't have it.",
        "Or peas.",
        "It comes without gone: the game data doesn't have it.",
        "Cart has no free Hook.",
        "The book says 999¥, but its parts cost 730¥.",
    ] {
        assert!(
            kit.notes.iter().any(|n| *n == note),
            "{note}: {:?}",
            kit.notes
        );
    }
}

/// A kit may ask for more than the rules allow, which is said and not hidden.
#[tokio::test]
async fn a_kit_says_what_it_gets_differently() {
    let pool = crate::sr6_shop::tests::shop(&[
        (
            "gear/gears",
            json!({"name": "Seeds", "cost": "Rating * 5", "rated": true,
                "rules": {"highestRating": 4}}),
        ),
        (
            "gear/gears",
            json!({"name": "Nails", "cost": 3, "costPer": 10}),
        ),
        (
            "weapons/weapons",
            json!({"name": "Hose", "cost": 100, "rules": {"mounts": ["Top"],
                "includes": [{"kind": "weapons/accessories", "name": "Nozzle"}]}}),
        ),
        ("weapons/accessories", json!({"name": "Nozzle", "cost": 10})),
        (
            "weapons/accessories",
            json!({"name": "Sprinkler", "cost": 10, "mounts": ["Top", "Under"]}),
        ),
    ])
    .await;
    let draft = human(Edition::SR6);
    let mut id = ids();
    let mut kit = filling(&pool, &draft, &mut id);
    let data = json!({"things": [
        {"id": "gear/gears-Seeds", "rating": 6},
        {"id": "gear/gears-Nails", "quantity": 25},
        {"id": "weapons/weapons-Hose", "throwback": true, "parts": [
            {"id": "weapons/accessories-Sprinkler", "mount": "Under"},
        ]},
    ]});
    kit.fill(&data, "").await.unwrap();
    let kit = kit.finish(&draft);
    for note in [
        "Seeds has rating 4 here, not 6.",
        "Nails: 30 of them, not 25.",
        "Sprinkler doesn't go where the kit has it (Under).",
    ] {
        assert!(
            kit.notes.iter().any(|n| *n == note),
            "{note}: {:?}",
            kit.notes
        );
    }
    let hose = &kit.draft.items[2];
    assert_eq!(hose.children.len(), 2);
    assert!(!hose.wireless && hose.children.iter().all(|c| !c.wireless));
}

/// Every text of a kit can be put together again in another language.
#[tokio::test]
async fn what_is_said_of_a_kit_keeps_its_parts() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::MIGRATOR.run(&pool).await.unwrap();
    let mut id = ids();
    let draft = human(Edition::SR4);
    let mut kit = filling(&pool, &draft, &mut id);
    let data = json!({
        "attributes": {"bod": "5", "mag": "4"},
        "gears": {"gear": {"name": "Hum Box", "rating": "loud"}},
    });
    kit.fill(&data, "").await.unwrap();
    let mut kit = kit.finish(&draft);
    let bodily = kit.contents.remove(0);
    assert_eq!(bodily, "BOD 5");
    let Some(Arg::List { list, .. }) = bodily.args().get("name") else {
        panic!("{bodily:?}");
    };
    let Arg::Said(first) = &list[0] else {
        panic!("{list:?}");
    };
    let parts = joined([word("BOD"), 5.into_arg()], Joint::Space);
    assert_eq!(first.args()["name"], parts);

    let magic = &kit.notes[0];
    assert_eq!(magic.args()["attribute"], word("Magic"));
    let loud = &kit.notes[1];
    assert_eq!(*loud, "Hum Box: loud isn't a number, so it is 1.");
    assert_eq!(
        loud.template(),
        "{name}: {written} isn't a number, so it is 1."
    );
    assert_eq!(loud.args()["name"], name("gear/gears", "Hum Box"));
    let missing = &kit.notes[2];
    assert_eq!(missing.template(), "It comes without {name}: {why}.");

    let thing = OwnedItem {
        kind: "gear/gears".to_string(),
        name: "Hum Box".to_string(),
        rating: 3,
        quantity: 2.0,
        choice: "Blue".to_string(),
        ..Default::default()
    };
    assert_eq!(shown(&thing), "2 × Hum Box 3 (Blue)");
}
