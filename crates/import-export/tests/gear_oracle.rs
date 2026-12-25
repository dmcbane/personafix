//! Gear and augmentations compared with what Chummer saved.

mod common;

use common::{sr4_saves, sr5_saves};
use personafix_core::engine::availability;

#[tokio::test]
#[ignore = "needs vendor/"]
async fn characters_in_creation_could_get_their_gear() {
    let mut wrong = vec![];
    let mut checked = [0, 0];
    let (sr4, sr5) = (sr4_saves("").await, sr5_saves().await);
    for (i, saves) in [sr4, sr5].into_iter().enumerate() {
        for (name, raw, base) in saves {
            // Chummer checks nothing in files that say so.
            if raw["created"] == "True" || raw["ignorerules"] == "True" {
                continue;
            }
            checked[i] += 1;
            let problems = availability::problems(&base.as_draft());
            wrong.extend(problems.into_iter().map(|p| format!("{name}: {p}")));
        }
    }
    // Unfinished characters that do have too much: a drone with Handling 8 at "Rating * 2" and
    // Acceleration 4 at "Rating * 4", and a mask of 6 with +0, +1, +2 and +6 in it.
    let known = [
        "Mittens Chargen: Handling (Drone) 8 has availability 16",
        "Mittens Chargen: Acceleration (Drone) 4 has availability 16",
        "Rez0luti0n2.0: Ballistic Mask has availability 15",
    ];
    for start in known {
        let found = wrong.iter().position(|w| w.starts_with(start));
        wrong.remove(found.unwrap_or_else(|| panic!("no longer so: {start}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(checked, [23, 27]);
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn drugs_survive_an_export() {
    use personafix_core::model::items::OwnedItem;
    use personafix_data::drugs::{Recipe, make};
    let edition = personafix_core::model::edition::Edition::SR5;
    let pool = common::pool().await;
    let (.., mut base) = sr5_saves().await.remove(0);
    let parts = [("Genius", 0), ("Brute", 1)].map(|(name, level)| (name.to_string(), level));
    let recipe = Recipe {
        parts: parts.to_vec(),
        grade: "Pharmaceutical".to_string(),
    };
    let item = |name: &str, data| OwnedItem {
        id: name.to_string(),
        kind: "drugs/drugs".to_string(),
        name: name.to_string(),
        quantity: 3.0,
        data,
        ..Default::default()
    };
    let own = make(&pool, edition, "Night Shift", &recipe).await.unwrap();
    base.items = vec![
        item("Night Shift", own),
        item("Jazz", serde_json::json!({})),
    ];
    let xml = personafix_import_export::export::sr5::export_sr5(&base, &pool);
    let chum = personafix_import_export::sr5::parse_str(&xml.await.unwrap()).unwrap();
    let again = personafix_import_export::sr5::map::import_sr5(&chum, &pool, "c", "id");
    let again = again.await.unwrap();
    let drug = |name: &str| again.items.iter().find(|i| i.name == name).unwrap();
    assert_eq!(drug("Night Shift").data, base.items[0].data);
    assert_eq!(drug("Jazz").quantity, 3.0);
    assert_eq!(drug("Jazz").data["bonus"]["initiativedice"], "2");
}
