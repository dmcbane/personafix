//! Prices and combinations here are the ones in the game data's own entries.

use super::*;
use crate::choices::options;
use crate::shop::tests::{add, ask, game, human, order};
use personafix_core::engine::fit::problems;

const MODS: &str = "vehicles/mods";
const GUNS: &str = "weapons/weapons";

async fn names(pool: &SqlitePool, draft: &CharacterDraft, kind: &str, holder: &str) -> Vec<String> {
    let all = list_parts(pool, draft, kind, holder).await.unwrap();
    all.into_iter().map(|l| l.name).collect()
}

fn has(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n == name)
}

/// The names that can be chosen for each part.
async fn choices(
    pool: &SqlitePool,
    draft: &CharacterDraft,
    size: &str,
    holder: &str,
) -> [Vec<String>; 3] {
    let all = mount_options(pool, draft, size, Some(holder))
        .await
        .unwrap();
    all.into_iter()
        .map(|o| o.names)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn mounts_are_built_from_allowed_parts() {
    let (pool, mut draft) = (game().await, human(Edition::SR5));
    let van = order(rules::VEHICLE, "GMC Bulldog Step-Van (Van)", 0);
    let van = add(&pool, &mut draft, &van, None).await;
    let sizes = names(&pool, &draft, rules::MOUNT, &van).await;
    assert_eq!(
        sizes,
        [
            "Heavy",
            "Heavy [SR5]",
            "Light",
            "Standard",
            "Standard [SR5]"
        ]
    );
    let [seen, flexible, control] = choices(&pool, &draft, "Heavy", &van).await;
    assert_eq!(seen, ["External", "Internal", "Concealed"]);
    assert_eq!(flexible, ["Fixed", "Flexible", "Turret"]);
    assert_eq!(control, ["Remote", "Manual", "Armored Manual"]);
    let [_, flexible, control] = choices(&pool, &draft, "Heavy [SR5]", &van).await;
    assert_eq!(flexible, ["Flexible [SR5]"]);
    assert_eq!(control, ["Remote [SR5]", "Manual [SR5]"]);

    let mut heavy = order(rules::MOUNT, "Heavy", 0);
    heavy.choice = "Concealed, Turret, Armored Manual".to_string();
    let offer = ask(&pool, &draft, &heavy, Some(&van)).await.unwrap();
    assert_eq!(offer.cost, 4_000.0 + 4_000.0 + 5_000.0 + 1_500.0);
    assert_eq!(offer.availability, "26F"); // 12F, 4, 6 and 4
    assert_eq!(offer.item.children.len(), 3);
    heavy.choice = "Concealed, Flexible [SR5], Manual".to_string();
    assert!(ask(&pool, &draft, &heavy, Some(&van)).await.is_err());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn drones_have_mounts_of_their_own() {
    let (pool, mut draft) = (game().await, human(Edition::SR5));
    let lynx = order(rules::VEHICLE, "Steel Lynx Combat Drone (Large)", 0);
    let lynx = add(&pool, &mut draft, &lynx, None).await;
    let [seen, flexible, control] = choices(&pool, &draft, "Mini (Drone)", &lynx).await;
    assert_eq!([seen, flexible, control], [["None"], ["None"], ["None"]]);
    let [_, _, control] = choices(&pool, &draft, "Heavy [SR5]", &lynx).await;
    assert_eq!(control, ["Remote [SR5]"]);

    let mini = order(rules::MOUNT, "Mini (Drone)", 0);
    let mini = add(&pool, &mut draft, &mini, Some(&lynx)).await;
    let guns = names(&pool, &draft, GUNS, &mini).await;
    assert!(has(&guns, "Defiance EX Shocker") && has(&guns, "Knife"));
    assert!(
        !has(&guns, "Ares Alpha") && !has(&guns, "Katana"),
        "too big, too long"
    );
    add(
        &pool,
        &mut draft,
        &order(GUNS, "Defiance EX Shocker", 0),
        Some(&mini),
    )
    .await;
    assert_eq!(problems(&draft.items, Edition::SR5), Vec::<String>::new());
    let second = ask(&pool, &draft, &order(GUNS, "Knife", 0), Some(&mini)).await;
    assert_eq!(
        second.unwrap().notes,
        ["Mini (Drone) holds one weapon, not 2"]
    );

    // 100¥ for each slot of the mount: one.
    let hidden = order(
        "vehicles/weaponmountmods",
        "Pop-Out Weapon Mount Add-on (Drone)",
        0,
    );
    assert_eq!(
        ask(&pool, &draft, &hidden, Some(&mini)).await.unwrap().cost,
        100.0
    );
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn vehicles_are_sold_with_real_mounts() {
    let pool = game().await;
    let mut without = vec![];
    for edition in [Edition::SR4, Edition::SR5] {
        let draft = human(edition);
        for vehicle in shop::list(&pool, edition, rules::VEHICLE).await.unwrap() {
            let order = order(rules::VEHICLE, &vehicle.name, 0);
            let item = ask(&pool, &draft, &order, None).await.unwrap().item;
            let mounts = item.children.iter().filter(|c| c.kind == rules::MOUNT);
            for mount in mounts {
                assert_eq!(
                    mount
                        .children
                        .iter()
                        .filter(|c| fit::is_mount_option(c))
                        .count(),
                    3
                );
            }
            if item.children.iter().any(|c| c.kind == GUNS) {
                without.push(vehicle.name);
            }
            // It is sold within its own limits.
            assert_eq!(problems(&[item], edition), Vec::<String>::new());
        }
    }
    println!("no mount for the weapons of: {without:?}");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn parts_suit_the_vehicle() {
    let (pool, mut draft) = (game().await, human(Edition::SR5));
    let van = order(rules::VEHICLE, "GMC Bulldog Step-Van (Van)", 0);
    let van = add(&pool, &mut draft, &van, None).await;
    let lynx = order(rules::VEHICLE, "Steel Lynx Combat Drone (Large)", 0);
    let lynx = add(&pool, &mut draft, &lynx, None).await;
    assert!(!has(
        &names(&pool, &draft, MODS, &van).await,
        "Handling (Drone)"
    ));
    assert!(has(
        &names(&pool, &draft, MODS, &lynx).await,
        "Handling (Drone)"
    ));
    // One more than its Handling of 5, at most double; the first step is free of slots.
    let handling = order(MODS, "Handling (Drone)", 0);
    let offer = ask(&pool, &draft, &handling, Some(&lynx)).await.unwrap();
    assert_eq!(offer.rating_range, Some((6, 10)));

    let arm = add(&pool, &mut draft, &order(MODS, "Drone Arm", 0), Some(&lynx)).await;
    let ware = names(&pool, &draft, "cyberware/cyberwares", &arm).await;
    assert!(
        has(&ware, "Hand Razors") && !has(&ware, "Cybereyes Basic System"),
        "{ware:?}"
    );

    let sensor = find_mut(&mut draft.items, &van).unwrap();
    let sensor = sensor
        .children
        .iter()
        .find(|c| c.name == "Sensor Array")
        .unwrap();
    let sensor = sensor.id.clone();
    let gear = names(&pool, &draft, "gear/gears", &sensor).await;
    assert!(has(&gear, "Cyberware Scanner") && !has(&gear, "Medkit"));
    let gear = names(&pool, &draft, "gear/gears", &van).await;
    assert!(!has(&gear, "Cyberware Scanner") && has(&gear, "Medkit"));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn sr4_limits_are_kept() {
    let (pool, mut draft) = (game().await, human(Edition::SR4));
    let bike = add(
        &pool,
        &mut draft,
        &order(rules::VEHICLE, "Suzuki Mirage (Racing Bike)", 0),
        None,
    )
    .await;
    let mods = names(&pool, &draft, MODS, &bike).await;
    assert!(!has(&mods, "Drone Rack, Large"), "needs a Body of 15");
    let mount = mods
        .iter()
        .find(|n| n.starts_with("Weapon Mount (Normal"))
        .unwrap()
        .clone();
    let mount = add(&pool, &mut draft, &order(MODS, &mount, 0), Some(&bike)).await;
    let guns = names(&pool, &draft, GUNS, &mount).await;
    assert!(has(&guns, "Ares Alpha"));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn consoles_take_autosofts() {
    let (pool, mut draft) = (game().await, human(Edition::SR5));
    let console = order("gear/gears", "Proteus Poseidon", 0);
    let console = add(&pool, &mut draft, &console, None).await;
    let gear = names(&pool, &draft, "gear/gears", &console).await;
    assert!(has(&gear, "Clearsight Autosoft") && has(&gear, "[Weapon] Targeting Autosoft"));
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn software_is_for_a_model_or_weapon() {
    let (pool, draft) = (game().await, human(Edition::SR5));
    for (name, one, other) in [
        (
            "[Model] Evasion Autosoft",
            "GMC Bulldog Step-Van (Van)",
            "Ares Alpha",
        ),
        ("[Weapon] Targeting Autosoft", "Ares Alpha", "Katana"),
        ("[Weapon] Melee Autosoft", "Katana", "Ares Alpha"),
    ] {
        let offer = ask(&pool, &draft, &order("gear/gears", name, 1), None)
            .await
            .unwrap();
        let pick = options(&pool, Edition::SR5, &offer.item.data)
            .await
            .unwrap()
            .unwrap();
        assert!(
            has(&pick.options, one) && !has(&pick.options, other),
            "{name}"
        );
    }
}
