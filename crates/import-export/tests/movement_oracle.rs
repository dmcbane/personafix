//! Compares how fast each metatype moves with what Chummer wrote down for its characters. Files
//! hold the rates of the metatype only, not what comes of them.

mod common;

use personafix_core::engine::movement::Rates;
use personafix_core::model::{character::CharacterBase, edition::Edition};
use personafix_data::metatypes::{rates, sr4_rates};
use sqlx::SqlitePool;

async fn ours(pool: &SqlitePool, base: &CharacterBase, edition: Edition) -> Vec<Rates> {
    let kin = base.racial_limits.as_ref();
    let kin = kin.and_then(|l| l.metavariant.clone());
    rates(pool, edition, base.metatype.name(), kin.as_deref())
        .await
        .unwrap()
}

/// Files from before the game data had swimming speeds leave them out.
#[tokio::test]
#[ignore = "requires vendor data and game_data.db"]
async fn sr4_rates_match_the_saves() {
    let pool = common::pool().await;
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr4_saves("").await {
        // Made as a spirit, then given what its vessel moves at: the data's "Stone Homunculus".
        if name.ends_with("Stone Homunculi.chum") {
            assert_eq!(raw["movement"], "5/10");
            continue;
        }
        let saved = sr4_rates(raw["movement"].as_str().unwrap()).unwrap();
        let ours = ours(&pool, &base, Edition::SR4).await;
        for (way, saved, ours) in (0..3).flat_map(|way| {
            [
                (way, saved[0].walk[way], ours[0].walk[way]),
                (way, saved[0].run[way], ours[0].run[way]),
            ]
        }) {
            let left_out = way == 1 && saved == 0.0;
            if left_out {
                continue;
            }
            checked += 1;
            if saved != ours {
                wrong.push(format!(
                    "{name}: {} {way}: {saved}, ours {ours}",
                    base.metatype
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{checked} checked\n{}", wrong.join("\n"));
    assert!(checked > 1900, "{checked}");
}

#[tokio::test]
#[ignore = "requires vendor data and game_data.db"]
async fn sr5_rates_match_the_saves() {
    let pool = common::pool().await;
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr5_saves().await {
        let ours = ours(&pool, &base, Edition::SR5).await;
        for (n, suffix) in ["", "alt"].iter().enumerate() {
            let Some(rates) = ours.get(n).or(ours.first()) else {
                panic!("{name}: no rates");
            };
            for (field, own) in [
                ("walk", rates.walk),
                ("run", rates.run),
                ("sprint", rates.sprint),
            ] {
                // Chummer loses the second form when it opens a file (`walk/@alt` is empty there),
                // and then saves the first one twice.
                if name == "Mittens Chargen" && *suffix == "alt" {
                    continue;
                }
                let Some(saved) = raw[format!("{field}{suffix}")]
                    .as_str()
                    .filter(|s| !s.is_empty())
                else {
                    assert_eq!(
                        name, "Davis Jones",
                        "an older file, with one number for all"
                    );
                    continue;
                };
                let saved: Vec<f64> = saved.split('/').map(|n| n.parse().unwrap()).collect();
                checked += 3;
                if saved != own {
                    wrong.push(format!("{name}: {field}{suffix} {saved:?}, ours {own:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{checked} checked\n{}", wrong.join("\n"));
    assert!(checked > 550, "{checked}");
}
