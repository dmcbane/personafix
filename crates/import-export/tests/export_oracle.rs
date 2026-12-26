//! Characters of Chummer5a, exported and read again, against what they were.

mod common;

use std::collections::BTreeMap;

use personafix_core::model::items::find_mut;
use personafix_core::model::{
    character::CharacterBase,
    condition::Condition,
    details::Extras,
    items::{Grade, OwnedItem},
    life_modules::LifeModule,
    qualities::Quality,
};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use personafix_data::shop::{Order, offer};
use personafix_import_export::{
    export::{
        people::Career,
        sr5::{export_played, export_sr5},
    },
    sr5,
};
use serde_json::{Value, json};

async fn again(xml: &str) -> CharacterBase {
    let chum = sr5::parse_str(xml).unwrap();
    let pool = common::pool().await;
    sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap()
}

/// Everything about its things but the parts written elsewhere, a line for each.
fn things(items: &[OwnedItem], path: &str, out: &mut Vec<String>) {
    for i in items {
        let line = format!(
            "{path}{} {} r{} {:?} x{} '{}' in:{} on:{} wifi:{} bond:{} act:{} {} {:?} disc:{} {} {}",
            i.kind,
            i.name,
            i.rating,
            i.grade.as_ref().map(|g: &Grade| &g.name),
            i.quantity,
            i.choice,
            i.included,
            i.equipped,
            i.wireless,
            i.bonded,
            i.active,
            i.overclocked,
            i.prototype,
            i.discounted,
            i.loaded,
            i.data["bonus"],
        );
        out.push(line);
        things(&i.children, &format!("{path}{} > ", i.name), out);
    }
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn characters_keep_their_things_and_bonuses() {
    let pool = common::pool().await;
    let (mut count, mut effects, mut wrong) = (0, 0, vec![]);
    for (name, _, base) in common::sr5_saves().await {
        let back = again(&export_sr5(&base, &pool).await.unwrap()).await;
        let list = |base: &CharacterBase| {
            let mut out = vec![];
            things(&base.items, "", &mut out);
            out.sort();
            out
        };
        let (before, after) = (list(&base), list(&back));
        count += before.len();
        for line in before.iter().filter(|l| !after.contains(l)) {
            wrong.push(format!("{name}: lost {line}"));
        }
        for line in after.iter().filter(|l| !before.contains(l)) {
            wrong.push(format!("{name}: new {line}"));
        }
        let sheet = |base: &CharacterBase| {
            let sheet = SR5Rules.apply_improvements(base, &[]);
            let mut effects: Vec<String> = sheet.effects.iter().map(|e| format!("{e:?}")).collect();
            effects.sort();
            (
                effects,
                format!("{:?}", sheet.computed_attributes),
                sheet.unapplied,
            )
        };
        let (before, after) = (sheet(&base), sheet(&back));
        effects += before.0.len();
        if before != after {
            wrong.push(format!("{name}:\n{before:?}\n{after:?}"));
        }
    }
    println!("{count} things and {effects} effects");
    assert!(count > 1000 && effects > 300);
    let wrong: Vec<String> = wrong
        .iter()
        .map(|w| w.chars().take(700).collect())
        .collect();
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn damage_and_life_modules_are_exported() {
    let drives = |b: &CharacterBase| b.items.iter().any(|i| i.kind == "vehicles/vehicles");
    let mut saves = common::sr5_saves().await.into_iter();
    let (.., mut base) = saves.find(|(.., base)| drives(base)).unwrap();
    let module = LifeModule {
        id: "one".to_string(),
        module_id: "farm".to_string(),
        name: "Farm Living".to_string(),
        version: "Orc".to_string(),
        stage: "Formative Years".to_string(),
        karma: 40,
        ..Default::default()
    };
    base.purchases.life_modules = vec![module.clone()];
    let car = base.items.iter().find(|i| i.kind == "vehicles/vehicles");
    let car = car.unwrap().id.clone();
    let hurt = Condition {
        physical: 3,
        stun: 2,
        vehicles: BTreeMap::from([(car.clone(), 4)]),
        ..Default::default()
    };
    let (pool, extras) = (common::pool().await, Extras::default());
    let made = export_played(&base, &hurt, &Career::default(), &extras, &pool).await;
    let xml = made.unwrap().xml;
    assert!(xml.contains("<physicalcmfilled>3</physicalcmfilled>"));
    assert!(xml.contains("<stuncmfilled>2</stuncmfilled>"));
    let back = again(&xml).await;
    let mut found = back.purchases.life_modules.clone();
    assert_eq!(found[0].notes.len(), 1);
    found[0].notes.clear();
    assert_eq!(found, [module]);
    let named = |base: &CharacterBase| -> Vec<String> {
        base.qualities
            .iter()
            .map(|q: &Quality| q.name.clone())
            .collect()
    };
    assert_eq!(named(&back), named(&base));
    let car = back.items.iter().find(|i| i.id == car).unwrap();
    assert_eq!(car.data["physicalcmfilled"], "4");
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn made_up_bonuses_come_back() {
    let (.., mut base) = common::sr5_saves().await.remove(0);
    base.items = vec![OwnedItem {
        kind: "custom/bonuses".to_string(),
        name: "Blessed".to_string(),
        equipped: true,
        data: json!({"name": "Blessed", "bonus": {
            "@unique": "custom",
            "specificattribute": {"name": "STR", "val": "2", "min": "0", "max": "0", "aug": "1"},
        }}),
        ..Default::default()
    }];
    let back = again(&export_sr5(&base, &common::pool().await).await.unwrap()).await;
    let bonus = |b: &CharacterBase| -> Value { b.items[0].data.clone() };
    assert_eq!(bonus(&back), bonus(&base));
}

/// What is bought here has the data of the catalogue, not that of a file.
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn things_bought_here_are_exported_with_their_parts() {
    let pool = common::pool().await;
    let (.., mut base) = common::sr5_saves().await.remove(0);
    base.items.clear();
    let mut number = 0;
    let shopping = [
        (
            "cyberware/cyberwares",
            "Obvious Full Arm",
            0,
            "Greyware",
            None,
        ),
        ("cyberware/cyberwares", "Customized Agility", 6, "", Some(0)),
        ("gear/gears", "Renraku Sensei", 0, "", None),
        ("armor/armors", "Armor Jacket", 0, "", None),
        ("armor/mods", "Fire Resistance", 3, "", Some(3)),
        ("weapons/weapons", "Ares Alpha", 0, "", None),
        ("weapons/accessories", "Laser Sight", 0, "", Some(5)),
        ("vehicles/vehicles", "Dodge Scoot (Scooter)", 0, "", None),
        ("vehicles/mods", "Handling Enhancement", 1, "", Some(7)),
        ("vehicles/weaponmounts", "Standard", 0, "", Some(7)),
    ];
    let mut ids: Vec<String> = vec![];
    for (kind, name, rating, grade, holder) in shopping {
        let order: Order = serde_json::from_value(json!({
            "kind": kind, "name": name, "rating": rating,
            "grade": if grade.is_empty() { None } else { Some(grade) },
        }))
        .unwrap();
        let mut new_id = || {
            number += 1;
            format!("item-{number}")
        };
        let holder = holder.map(|i: usize| ids[i].clone());
        let draft = common::as_draft(&base);
        let offer = offer(&pool, &draft, &order, holder.as_deref(), &mut new_id).await;
        let offer = offer.unwrap_or_else(|e| panic!("{name}: {e}"));
        ids.push(offer.item.id.clone());
        match &holder {
            None => base.items.push(offer.item),
            Some(id) => find_mut(&mut base.items, id)
                .unwrap()
                .children
                .push(offer.item),
        }
    }
    let grade = base.items[0].grade.as_ref().unwrap();
    assert_eq!(grade.bonus["specificattribute"]["name"], "MAG");
    let back = again(&export_sr5(&base, &pool).await.unwrap()).await;
    let list = |base: &CharacterBase| {
        let mut out = vec![];
        things(&base.items, "", &mut out);
        out.sort();
        out
    };
    assert_eq!(list(&back), list(&base));
    let gear = |base: &CharacterBase| common::as_draft(base).gear_account().cost;
    assert_eq!(gear(&back), gear(&base));

    let stray = OwnedItem {
        name: "Stray".to_string(),
        kind: "vehicles/mods".to_string(),
        ..Default::default()
    };
    base.items[0].children.push(OwnedItem {
        kind: "odd/things".to_string(),
        ..stray.clone()
    });
    let error = export_sr5(&base, &pool).await.unwrap_err().to_string();
    assert!(error.contains("Stray"), "{error}");
    base.items = vec![stray];
    assert!(export_sr5(&base, &pool).await.is_err());
}
