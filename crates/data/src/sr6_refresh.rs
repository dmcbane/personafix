//! Owned things keep their game data as it was when they were bought. What the data says about how
//! they work can come later, for example when the user's corrections say more. It is filled in when
//! the character is shown; prices and what was picked stay.

use personafix_core::engine::sr6_gear::data::rules_of;
use personafix_core::model::{items::OwnedItem, magic::Spell, qualities::Quality};
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    DataError, DataResult,
    catalog::unmarked,
    sr6::{prices, with_options},
    sr6_shop,
};

/// Never changed by what is picked, so the newest counts.
const NEWEST: [&str; 9] = [
    "rules",
    "effects",
    "play",
    "bonuses",
    "weapon",
    "arts",
    "tests",
    "infectedMaximums",
    "cast",
];
/// Can come from what was picked, so only a missing one is filled in.
const MISSING: [&str; 3] = ["matrix", "magic", "autosoft"];

/// Where qualities come from.
const QUALITIES: [&str; 4] = [
    "qualities/qualities",
    "metatypes/infectedpowers",
    "metatypes/changelings",
    "critterpowers/powers",
];

/// Returns whether anything changed.
fn fill(own: &mut Value, now: &Value, fields: &[&str]) -> bool {
    fill_or_replace(own, now, fields, &NEWEST)
}

/// Those in `replaced` change even if there is something already.
fn fill_or_replace(own: &mut Value, now: &Value, fields: &[&str], replaced: &[&str]) -> bool {
    let Some(own) = own.as_object_mut() else {
        return false;
    };
    let mut changed = false;
    for field in fields {
        let newest = replaced.contains(field);
        let Some(value) = now.get(field) else {
            continue;
        };
        if own.get(*field) != Some(value) && (newest || !own.contains_key(*field)) {
            own.insert(field.to_string(), value.clone());
            changed = true;
        }
    }
    changed
}

/// The text no longer has more than the data. Returns whether that is new.
fn settled(own: &mut Value, now: &Value) -> bool {
    let own = own
        .as_object_mut()
        .filter(|_| now.get("effectInProse").is_none());
    own.is_some_and(|own| own.remove("effectInProse").is_some())
}

/// Which kind it is wasn't always saved. When only one has the price that was paid, it is that one.
fn name_kind(quality: &mut Quality, now: &Value) -> DataResult<bool> {
    if !quality.option.is_empty() || quality.level > 0 {
        return Ok(false);
    }
    let prices = prices(now)?.unwrap_or_default();
    let mut same = prices.iter().filter(|p| p.karma == quality.cost);
    let (Some(only), None) = (same.next(), same.next()) else {
        return Ok(false);
    };
    if only.level > 0 || only.label.is_empty() {
        return Ok(false);
    }
    quality.option = only.label.clone();
    Ok(true)
}

async fn entry(pool: &SqlitePool, kind: &str, id: &str) -> DataResult<Option<Value>> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ? AND id = ?",
    )
    .bind(kind)
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.map(|(json,)| serde_json::from_str(&json).map(unmarked))
        .transpose()
        .map_err(|e| DataError::Invalid(format!("{id}: its game data can't be read: {e}")))
}

async fn refresh_item(pool: &SqlitePool, item: &mut OwnedItem) -> DataResult<bool> {
    // Things from other sources, or that the data no longer has, stay as they are.
    let Some(now) = entry(pool, &item.kind, &item.catalog_id).await? else {
        return Ok(false);
    };
    let mut changed = fill(&mut item.data, &now, &NEWEST) | fill(&mut item.data, &now, &MISSING);
    let silent = |data: &Value| data.get("effectInProse").is_none();
    // What was picked can have brought the mark with it.
    let mut works = silent(&now);
    if !item.choice.is_empty() {
        let rules = rules_of(&item.data, &item.name)?;
        let kind = rules.pick.as_ref().map_or("", |p| p.kind.as_str());
        let ammunition = kind == "weapons/ammunition";
        let program = kind.starts_with("programs/");
        works &= kind.is_empty() || program || ammunition;
        if let Some(wanted) = rules.pick.filter(|_| program || ammunition) {
            let (_, entries) = sr6_shop::picks(pool, &[], &wanted).await?;
            if let Some((_, data)) = sr6_shop::picked(&entries, &item.choice) {
                changed |= match ammunition {
                    true => fill(&mut item.data, data, &["play"]),
                    // Nothing else says what a program does.
                    false => fill_or_replace(&mut item.data, data, &MISSING, &MISSING),
                };
                works &= silent(data);
            }
        }
    }
    if works {
        changed |= settled(&mut item.data, &now);
    }
    Ok(changed)
}

/// Brings what a character owns up to date. Returns whether anything changed.
pub async fn refresh(
    pool: &SqlitePool,
    items: &mut [OwnedItem],
    qualities: &mut [Quality],
) -> DataResult<bool> {
    let mut changed = false;
    let mut open: Vec<&mut OwnedItem> = items.iter_mut().collect();
    while let Some(item) = open.pop() {
        changed |= refresh_item(pool, item).await?;
        open.extend(item.children.iter_mut());
    }
    for quality in qualities {
        let Some(data) = &mut quality.data else {
            continue;
        };
        let mut kinds = None;
        let id = data["id"].as_str().unwrap_or_default().to_string();
        for kind in QUALITIES {
            if let Some(mut now) = entry(pool, kind, &id).await? {
                if kind == QUALITIES[0] {
                    now = with_options(pool, now).await?;
                }
                changed |= fill(data, &now, &NEWEST) | fill(data, &now, &["matrix", "magic"]);
                if kind == QUALITIES[0] {
                    kinds = Some(now);
                }
            }
        }
        if let Some(now) = kinds {
            changed |= name_kind(quality, &now)?;
        }
    }
    Ok(changed)
}

/// The same for spells and rituals.
pub async fn refresh_spells(pool: &SqlitePool, spells: &mut [Spell]) -> DataResult<bool> {
    let mut changed = false;
    for data in spells.iter_mut().filter_map(|s| s.data.as_mut()) {
        let id = data["id"].as_str().unwrap_or_default().to_string();
        if let Some(now) = entry(pool, "spells/spells", &id).await? {
            changed |= fill(data, &now, &["magic", "objectResistance", "cast"]);
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shop::tests::{ask, game, order};
    use crate::sr6_shop::tests::{runner, shop};
    use serde_json::json;

    #[test]
    fn a_price_tells_which_kind_a_quality_is() {
        let now = json!({"prices": [{"label": "Mild", "karma": 2}, {"label": "Bad", "karma": 5},
            {"label": "Rare", "karma": 5}]});
        for (cost, kind) in [(2, "Mild"), (5, ""), (9, "")] {
            let mut own = Quality {
                cost,
                ..Default::default()
            };
            assert_eq!(name_kind(&mut own, &now).unwrap(), !kind.is_empty());
            assert_eq!(own.option, kind);
        }
    }

    /// Bought from one catalogue, then shown with another.
    async fn later(before: Value, after: Value, choice: &str, more: &[(&str, Value)]) -> OwnedItem {
        let entries = |own: Value| {
            let mut all = vec![("gear/gears", own)];
            all.extend(more.iter().cloned());
            all
        };
        let old = shop(&entries(before)).await;
        let mut wanted = order("gear/gears", "Box", 0);
        wanted.choice = choice.to_string();
        let mut item = ask(&old, &runner(), &wanted, None).await.unwrap().item;
        // As if the picked entry had said nothing yet either.
        item.data.as_object_mut().unwrap().remove("matrix");
        let now = shop(&entries(after)).await;
        let mut items = [item];
        assert!(refresh(&now, &mut items, &mut []).await.unwrap());
        assert!(!refresh(&now, &mut items, &mut []).await.unwrap());
        let [item] = items;
        item
    }

    #[tokio::test]
    async fn what_a_thing_does_comes_later_and_its_price_stays() {
        let before = json!({"name": "Box", "cost": 9, "effectInProse": true});
        let after = json!({"name": "Box", "cost": 70, "matrix": {"noise": 1},
            "rules": {"plain": true}});
        let item = later(before, after, "", &[]).await;
        assert_eq!(item.data["matrix"]["noise"], 1);
        assert_eq!(item.data["rules"]["plain"], true);
        assert_eq!(item.data["cost"], 9);
        assert!(item.data.get("effectInProse").is_none());
    }

    #[tokio::test]
    async fn a_program_picked_earlier_works_too() {
        let own =
            json!({"name": "Box", "cost": 9, "rules": {"pick": {"kind": "programs/programs"}}});
        let hum = (
            "programs/programs",
            json!({"name": "Hum", "matrix": {"noise": 2}}),
        );
        let item = later(own.clone(), own, "Hum", &[hum]).await;
        assert_eq!(item.data["matrix"]["noise"], 2);
    }

    #[tokio::test]
    async fn what_works_now_no_longer_says_that_it_does_not() {
        let own = |prose: bool| {
            let mut own = json!({"name": "Box", "cost": 9,
                "rules": {"pick": {"options": ["Red"], "open": true}}});
            if prose {
                own["effectInProse"] = json!(true);
            }
            [("gear/gears", own)]
        };
        let mut wanted = order("gear/gears", "Box", 0);
        wanted.choice = "Blue".to_string();
        let old = shop(&own(true)).await;
        let item = ask(&old, &runner(), &wanted, None).await.unwrap().item;
        assert_eq!(item.data["effectInProse"], true);
        let mut items = [item];
        assert!(!refresh(&old, &mut items, &mut []).await.unwrap());
        let now = shop(&own(false)).await;
        assert!(refresh(&now, &mut items, &mut []).await.unwrap());
        assert!(items[0].data.get("effectInProse").is_none());
    }

    #[tokio::test]
    async fn a_program_does_what_the_newest_data_says() {
        let own =
            json!({"name": "Box", "cost": 9, "rules": {"pick": {"kind": "programs/programs"}}});
        let hum = |noise| json!({"name": "Hum", "matrix": {"noise": noise}});
        let both = |noise| {
            [
                ("gear/gears", own.clone()),
                ("programs/programs", hum(noise)),
            ]
        };
        let mut wanted = order("gear/gears", "Box", 0);
        wanted.choice = "Hum".to_string();
        let old = shop(&both(1)).await;
        let item = ask(&old, &runner(), &wanted, None).await.unwrap().item;
        assert_eq!(item.data["matrix"]["noise"], 1);
        let mut items = [item];
        let now = shop(&both(2)).await;
        assert!(refresh(&now, &mut items, &mut []).await.unwrap());
        assert_eq!(items[0].data["matrix"]["noise"], 2);
    }

    #[tokio::test]
    async fn a_ritual_learned_earlier_knows_its_spells() {
        let now = json!({"id": "r", "name": "Dance", "magic": {"ritualOf": "Noise"}, "cast": {"effect": ["Dances"]}});
        let now = shop(&[("spells/spells", now)]).await;
        let known: (String,) =
            sqlx::query_as("SELECT id FROM catalog WHERE kind = 'spells/spells'")
                .fetch_one(&now)
                .await
                .unwrap();
        let mut spells = [Spell {
            data: Some(json!({"id": known.0, "name": "Dance"})),
            ..Default::default()
        }];
        assert!(refresh_spells(&now, &mut spells).await.unwrap());
        assert!(!refresh_spells(&now, &mut spells).await.unwrap());
        assert_eq!(
            spells[0].data.as_ref().unwrap()["magic"]["ritualOf"],
            "Noise"
        );
        let cast = &spells[0].data.as_ref().unwrap()["cast"];
        assert_eq!(cast["effect"][0], "Dances");
    }

    #[tokio::test]
    async fn parts_are_brought_up_to_date_and_unknown_things_left_alone() {
        let now = shop(&[("gear/gears", json!({"name": "Box", "matrix": {"noise": 1}}))]).await;
        let own = |id: &str| OwnedItem {
            kind: "gear/gears".to_string(),
            catalog_id: id.to_string(),
            data: json!({"name": "Box"}),
            ..Default::default()
        };
        let mut unknown = own("gone");
        unknown.children.push(own("gear/gears-Box"));
        let mut items = [unknown];
        assert!(refresh(&now, &mut items, &mut []).await.unwrap());
        assert_eq!(items[0].data, json!({"name": "Box"}));
        assert_eq!(items[0].children[0].data["matrix"]["noise"], 1);
    }

    /// Removes what [`refresh`] fills in.
    fn forget(item: &mut OwnedItem) {
        for field in NEWEST.iter().chain(&MISSING) {
            item.data.as_object_mut().unwrap().remove(*field);
        }
        item.children.iter_mut().for_each(forget);
    }

    #[tokio::test]
    async fn ammunition_learns_what_its_type_does() {
        let kind = "weapons/ammunition";
        let rounds = json!({"name": "Box", "cost": 5, "rules": {"pick": {"kind": kind}}});
        let slug = |field: &str, value: Value| {
            let mut data = json!({"name": "Slug", "costMultiplier": 3, "page": "7"});
            data[field] = value;
            [("gear/gears", rounds.clone()), (kind, data)]
        };
        let old = shop(&slug("effectInProse", json!(true))).await;
        let mut wanted = order("gear/gears", "Box", 0);
        wanted.choice = "Slug".to_string();
        let item = ask(&old, &runner(), &wanted, None).await.unwrap().item;
        assert_eq!(item.data["effectInProse"], true);
        let play = json!({"lines": [{"at": ["Attacks"], "text": "sticks"}]});
        let now = shop(&slug("play", play.clone())).await;
        let mut items = [item];
        assert!(refresh(&now, &mut items, &mut []).await.unwrap());
        assert!(!refresh(&now, &mut items, &mut []).await.unwrap());
        let [item] = items;
        assert_eq!(item.data["play"], play);
        assert_eq!(item.data.get("effectInProse"), None);
    }

    #[tokio::test]
    async fn qualities_learn_what_they_do() {
        let now = json!({"id": "qualities/qualities-Calm", "name": "Calm", "karma": "9",
            "play": {"lines": [{"at": ["Edge"], "text": "when it rains"}]}});
        let game = shop(&[("qualities/qualities", now.clone())]).await;
        let mut old = now.clone();
        old.as_object_mut().unwrap().remove("play");
        old["karma"] = json!("5");
        let mut own = [Quality {
            data: Some(old),
            ..Default::default()
        }];
        assert!(refresh(&game, &mut [], &mut own).await.unwrap());
        assert!(!refresh(&game, &mut [], &mut own).await.unwrap());
        let data = own[0].data.as_ref().unwrap();
        assert_eq!((&data["play"], &data["karma"]), (&now["play"], &json!("5")));
    }

    #[tokio::test]
    #[ignore = "needs game_data.db and the user's own SR6 book"]
    async fn everything_bought_early_ends_up_as_if_bought_today() {
        let game = game().await;
        let mut wrong = vec![];
        let (mut seen, mut programs) = (0, 0);
        for kind in [
            "weapons/weapons",
            "armor/armors",
            "gear/gears",
            "vehicles/vehicles",
            "cyberware/cyberwares",
            "bioware/biowares",
        ] {
            for listing in sr6_shop::list(&game, kind).await.unwrap() {
                let mut wanted = order(kind, &listing.name, 200);
                wanted.id = listing.id.clone();
                let data = entry(&game, kind, &listing.id).await.unwrap().unwrap();
                let pick = rules_of(&data, &listing.name).unwrap().pick;
                let mut choices = vec![String::new()];
                if let Some(pick) = pick {
                    let (_, entries) = sr6_shop::picks(&game, &[], &pick).await.unwrap();
                    if pick.kind.starts_with("programs/") {
                        choices = entries.iter().map(|(l, _)| l.name.clone()).collect();
                        programs += choices.len();
                    } else if let Some((first, _)) = entries.first() {
                        choices = vec![first.name.clone()];
                    }
                }
                for choice in choices {
                    wanted.choice = choice;
                    // Others need a drone or a weapon first; the shop's own test covers them.
                    let Ok(offer) = ask(&game, &runner(), &wanted, None).await else {
                        wrong.push(format!("{} {}: not sold", listing.name, wanted.choice));
                        continue;
                    };
                    let bought = offer.item;
                    let mut old = [bought.clone()];
                    if refresh(&game, &mut old, &mut []).await.unwrap() {
                        wrong.push(format!("{} {}: changed", listing.name, wanted.choice));
                    }
                    old = [bought.clone()];
                    forget(&mut old[0]);
                    refresh(&game, &mut old, &mut []).await.unwrap();
                    if old[0] != bought {
                        wrong.push(format!("{} {}: differs", listing.name, wanted.choice));
                    }
                    seen += 1;
                }
            }
        }
        assert!(seen > 300 && programs > 10, "{seen} {programs}");
        assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    }
}
