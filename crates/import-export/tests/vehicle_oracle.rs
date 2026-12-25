//! Every vehicle in Chummer's sample characters can be worked out. The files keep only a vehicle's
//! own numbers, not what its mods make of them, so only ones without mods can be compared.

mod common;

use common::{sr4_saves, sr5_saves};
use personafix_core::engine::{pools, vehicles};
use personafix_core::model::{edition::Edition, items::OwnedItem};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};

fn find<'a>(items: &'a [OwnedItem], id: &str) -> Option<&'a OwnedItem> {
    let inner = |i: &'a OwnedItem| find(&i.children, id);
    items
        .iter()
        .find_map(|i| if i.id == id { Some(i) } else { inner(i) })
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn vehicles_in_the_samples_can_be_worked_out() {
    let (mut seen, mut plain, mut weapons, mut wrong) = (0, 0, 0, vec![]);
    let (mut rolls, mut jumped, mut others) = (0, 0, vec![]);
    let pool = common::pool().await;
    let facts4 = personafix_data::skills::facts(&pool, Edition::SR4)
        .await
        .unwrap();
    let facts5 = personafix_data::skills::facts(&pool, Edition::SR5)
        .await
        .unwrap();
    let (sr4, sr5) = (sr4_saves("").await, sr5_saves().await);
    for (file, _, base) in sr4.into_iter().chain(sr5) {
        let mut sheet = match base.edition {
            Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
            _ => SR5Rules.apply_improvements(&base, &[]),
        };
        sheet.pools = pools::of(
            &sheet,
            if base.edition == Edition::SR4 {
                &facts4
            } else {
                &facts5
            },
        );
        for v in vehicles::of(&sheet, &Default::default()) {
            seen += 1;
            let all = || {
                v.pools
                    .iter()
                    .chain(v.weapons.iter().flat_map(|w| &w.pools))
            };
            rolls += all().count();
            jumped += all().filter(|p| p.name.ends_with("jumped in")).count();
            // Software that is aboard but for something else.
            let other = all().filter(|p| p.made_of.contains("(it has one for"));
            others.extend(other.map(|p| format!("{file}: {}: {}", v.name, p.name)));
            weapons += v.weapons.len();
            for problem in &v.problems {
                wrong.push(format!("{file}: {}: {problem}", v.name));
            }
            let item = find(&base.items, &v.item_id).unwrap();
            if item
                .children
                .iter()
                .any(|c| c.kind == "vehicles/mods" && !c.included)
            {
                continue;
            }
            plain += 1;
            let s = &v.stats;
            for (field, ours) in [
                ("handling", s.handling),
                ("speed", s.speed),
                ("body", s.body),
                ("armor", s.armor),
                ("pilot", s.pilot),
                ("devicerating", s.device_rating),
            ] {
                if item.field(field) != ours.to_string() {
                    let theirs = item.field(field);
                    wrong.push(format!("{file}: {}: {field} {ours}, not {theirs}", v.name));
                }
            }
        }
    }
    println!(
        "{seen} vehicles, {plain} without mods, {weapons} weapons, {rolls} pools, {jumped} jumped in"
    );
    assert!(jumped > 0);
    // It carries two weapons, and software for the other one.
    assert_eq!(others, ["Serpent: Eagle I (F-B Bumblebee): By itself"]);
    assert!(seen >= 57, "{seen}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The one drone here with upgrades of its numbers, worked by hand: Handling 4 to 8, Acceleration
/// 2 to 4, and a Sensor of 4 traded down to 3.
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn an_upgraded_drone_from_the_samples() {
    let all = sr5_saves().await;
    let (.., base) = all.iter().find(|(f, ..)| f == "Mittens Chargen").unwrap();
    let sheet = vehicles::of(&SR5Rules.apply_improvements(base, &[]), &Default::default());
    let v = &sheet[0];
    let s = &v.stats;
    assert_eq!((s.handling, s.accel, s.sensor, s.speed), (8, 4, 3, 4));
    assert_eq!((s.body, s.armor, s.pilot), (4, 3, 4));
    assert_eq!(
        v.condition_monitor,
        8 + 2 + 2,
        "humanlike, Body 4, two arms"
    );
}
