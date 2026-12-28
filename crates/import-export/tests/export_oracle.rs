//! Characters of Chummer5a, exported and read again, against what they were.

mod common;

use std::collections::BTreeMap;

use personafix_core::model::items::find_mut;
use personafix_core::model::{
    character::CharacterBase,
    condition::{Condition, Sustained},
    contacts::Contact,
    details::Extras,
    items::{ByHand, Grade, MADE_UP, OwnedItem},
    life_modules::{LifeModule, ModuleGrant},
    qualities::Quality,
};
use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};
use personafix_data::shop::{Order, offer};
use personafix_import_export::{
    condition, details,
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
    let gave = ModuleGrant::Nuyen { amount: 500 };
    let module = LifeModule {
        id: "one".to_string(),
        module_id: "farm".to_string(),
        name: "Farm Living".to_string(),
        version: "Orc".to_string(),
        stage: "Formative Years".to_string(),
        karma: 40,
        grants: vec![gave],
        notes: vec!["A cow".to_string()],
        ..Default::default()
    };
    // One whose file doesn't say what it gave.
    let plain = LifeModule {
        id: "two".to_string(),
        grants: vec![],
        notes: vec![],
        ..module.clone()
    };
    base.purchases.life_modules = vec![module.clone(), plain];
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
    let found = &back.purchases.life_modules;
    assert_eq!(found[0], module);
    assert!(found[1].notes[0].starts_with("Imported"));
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
async fn what_goes_on_right_now_comes_back() {
    let mut saves = common::sr5_saves().await.into_iter();
    let fits = |b: &CharacterBase| !b.spells.is_empty() && !b.items.is_empty();
    let (.., mut base) = saves.find(|(.., base)| fits(base)).unwrap();
    // The same spell twice, told apart by the id alone.
    let mut twin = base.spells[0].clone();
    twin.id = "22222222-2222-2222-2222-222222222222".to_string();
    base.spells.push(twin.clone());
    let inside = OwnedItem {
        id: "33333333-3333-3333-3333-333333333333".to_string(),
        kind: "gear/gears".to_string(),
        name: "Small deck".to_string(),
        data: json!({"name": "Small deck"}),
        ..Default::default()
    };
    let gear = OwnedItem {
        id: "44444444-4444-4444-4444-444444444444".to_string(),
        name: "Bag".to_string(),
        data: json!({"name": "Bag"}),
        children: vec![inside.clone()],
        ..inside.clone()
    };
    base.items.push(gear);
    base.contacts = vec![Contact {
        id: "55555555-5555-5555-5555-555555555555".to_string(),
        name: "Bo".to_string(),
        connection: 1,
        loyalty: 1,
        colour: "-65536".to_string(),
        ..Default::default()
    }];
    let up = |focus: &str, hits| Sustained {
        name: twin.name.clone(),
        category: twin.category.name().to_string(),
        focus: focus.to_string(),
        force: 5,
        of: twin.id.clone(),
        hits,
        ..Default::default()
    };
    let now = Condition {
        physical: 1,
        matrix: BTreeMap::from([(inside.id.clone(), 3)]),
        sustained: vec![up("", 2), up("other", 0)],
        ..Default::default()
    };
    let pool = common::pool().await;
    let (nobody, extras) = (Career::default(), Extras::default());
    let made = export_played(&base, &now, &nobody, &extras, &pool).await;
    // A power of a critter, which only the file knows of. Its thing has to be there.
    let power = format!(
        "<sustainedobject><linkedobject>{}</linkedobject>\
         <linkedobjecttype>CritterPower</linkedobjecttype></sustainedobject></sustainedobjects>",
        inside.id
    );
    let xml = made.unwrap().xml.replace("</sustainedobjects>", &power);
    let chum = sr5::parse_str(&xml).unwrap();
    let mut back = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
    let extras = details::read(&chum.raw, &mut back.notes);
    assert_eq!(back.contacts[0].colour, "-65536");
    let read = condition::read(&chum.raw, &mut back).unwrap();
    assert_eq!(read, now);
    assert!(back.notes.contains("CritterPower"), "{}", back.notes);

    // Repaired, and one spell dropped: the old file doesn't bring them back, and keeps the power.
    let later = Condition {
        sustained: vec![up("", 2)],
        ..Default::default()
    };
    let made = export_played(&back, &later, &nobody, &extras, &pool).await;
    let xml = made.unwrap().xml;
    assert_eq!(xml.matches("<sustainedobject>").count(), 2);
    assert!(xml.contains("CritterPower"));
    let chum = sr5::parse_str(&xml).unwrap();
    let mut back = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
    assert_eq!(condition::read(&chum.raw, &mut back).unwrap(), later);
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

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn what_is_written_about_a_thing_goes_along() {
    let (.., mut base) = common::sr5_saves().await.remove(0);
    let bonus = json!({
        "composure": "2",
        "specificskill": {"name": "Sneaking", "bonus": "1"},
        "movementreplace": {"category": "Ground"},
    });
    base.items = vec![OwnedItem {
        id: "11111111-1111-1111-1111-111111111111".to_string(),
        kind: "gear/gears".to_string(),
        name: "Torch".to_string(),
        by_hand: ByHand {
            name: "Beacon".to_string(),
            notes: "From an aunt".to_string(),
            price: Some(12),
            bonus,
        },
        data: json!({"name": "Torch", "cost": "9"}),
        ..Default::default()
    }];
    let (nothing, extras) = (Condition::default(), Extras::default());
    let pool = common::pool().await;
    let made = export_played(&base, &nothing, &Career::default(), &extras, &pool).await;
    let made = made.unwrap();
    let told = made.notes.iter().filter(|n| n.contains("movementreplace"));
    assert_eq!(told.count(), 1, "{:?}", made.notes);
    let xml = made.xml;
    let back = again(&xml).await;
    let torch = &back.items[0];
    let own = &torch.by_hand;
    assert_eq!(
        (own.name.as_str(), own.notes.as_str()),
        ("Beacon", "From an aunt")
    );
    assert_eq!(
        (torch.name.as_str(), torch.cost().as_ref()),
        ("Torch", "12")
    );
    // Chummer has them for the character, not for the thing.
    let made_up: Vec<_> = back.items[1..].iter().map(|i| &i.data["bonus"]).collect();
    assert_eq!(made_up.len(), 2);
    assert!(made_up.iter().any(|b| b["composure"] == "2"));
    assert!(made_up.iter().any(|b| b["specificskill"]["bonus"] == "1"));
}

/// Every name, note and made up bonus of the saves.
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn what_players_wrote_is_read() {
    fn all(node: &Value, kinds: &[(&str, &str)], out: &mut (usize, usize)) {
        match node {
            Value::Object(fields) => {
                let list = |v: &Value| match v {
                    Value::Array(all) => all.clone(),
                    one => vec![one.clone()],
                };
                for (tag, value) in fields {
                    if let Some((_, own)) = kinds.iter().find(|(k, _)| k == tag) {
                        for one in list(value) {
                            let text = |f: &str| one[f].as_str().unwrap_or("").trim().to_string();
                            out.0 += usize::from(
                                !own.is_empty()
                                    && !text(own).is_empty()
                                    && text(own) != text("name"),
                            );
                            out.1 += usize::from(!text("notes").is_empty());
                        }
                    }
                    all(value, kinds, out);
                }
            }
            Value::Array(list) => list.iter().for_each(|v| all(v, kinds, out)),
            _ => {}
        }
    }
    fn ours(items: &[OwnedItem], out: &mut (usize, usize)) {
        for i in items {
            out.0 += usize::from(!i.by_hand.name.is_empty());
            out.1 += usize::from(!i.by_hand.notes.is_empty());
            ours(&i.children, out);
        }
    }
    let kinds = [
        ("gear", "gearname"),
        ("armor", "armorname"),
        ("weapon", "weaponname"),
        ("vehicle", "vehiclename"),
        ("cyberware", ""),
        ("accessory", ""),
        ("armormod", ""),
        ("mod", ""),
        ("metamagic", ""),
        ("martialart", ""),
        ("martialartmaneuver", ""),
        ("martialarttechnique", ""),
        ("critterpower", ""),
        ("weaponmount", ""),
        ("drug", ""),
    ];
    let mut made_up = 0;
    for (saves, wanted) in [
        (common::sr4_saves("").await, 6),
        (common::sr5_saves().await, 0),
    ] {
        let (mut file, mut own, mut count) = ((0, 0), (0, 0), 0);
        for (name, raw, base) in &saves {
            let (mut a, mut b) = ((0, 0), (0, 0));
            all(raw, &kinds, &mut a);
            ours(&base.items, &mut b);
            if a != b {
                println!("{name}: {a:?} in the file, {b:?} here");
            }
            (file.0, file.1) = (file.0 + a.0, file.1 + a.1);
            (own.0, own.1) = (own.0 + b.0, own.1 + b.1);
            count += base.items.iter().filter(|i| i.kind == MADE_UP).count();
        }
        println!("names and notes: {file:?} in the files, {own:?} here");
        assert_eq!(file, own);
        assert_eq!(count, wanted);
        made_up += count;
    }
    assert_eq!(made_up, 6);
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

/// Files of new shapeshifters have the animal's attributes, those of others in play both forms'.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn shapeshifters_keep_both_forms() {
    use personafix_core::engine::two_forms::{animal, eight};
    let pool = common::pool().await;
    let known =
        personafix_data::metatypes::list(&pool, personafix_core::model::edition::Edition::SR5)
            .await
            .unwrap();
    for option in known.into_iter().filter(|o| o.limits.animal.is_some()) {
        let mut limits = option.limits;
        let form = limits.metavariant.as_deref().unwrap_or_default();
        if !["Human", "Gnome", "Troll"].contains(&form) {
            continue;
        }
        let name = format!("{}, {:?}", limits.metatype, limits.metavariant);
        let mut base: CharacterBase = serde_json::from_value(json!({
            "id": "id", "campaign_id": "c", "name": "Test", "edition": "SR5",
            "metatype": limits.metatype, "magic_tradition": null,
            "attributes": {
                "body": limits.body.0 + 2, "agility": limits.agility.0 + 1,
                "reaction": limits.reaction.0, "strength": limits.strength.0 + 1,
                "willpower": limits.willpower.0, "logic": limits.logic.0,
                "intuition": limits.intuition.0 + 1, "charisma": limits.charisma.0,
                "edge": 2, "essence": 600, "magic": null, "resonance": null,
            },
            "skills": [], "qualities": [], "augmentations": [], "spells": [], "skill_groups": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "racial_limits": limits,
            "priority_selection": {"metatype": "A", "attributes": "B", "magic_or_resonance": "E",
                "skills": "C", "resources": "D"},
        }))
        .unwrap();
        for raised in [false, true] {
            if raised {
                let form = limits.animal.as_mut().unwrap();
                form.attributes = animal(&base.attributes, base.racial_limits.as_ref());
                form.attributes.as_mut().unwrap()[1] += 1;
                base.racial_limits = Some(limits.clone());
            }
            let xml = export_sr5(&base, &pool).await.unwrap();
            assert_eq!(
                xml.matches("<name>AGI</name>").count(),
                1 + usize::from(raised)
            );
            let read = again(&xml).await;
            assert_eq!(eight(&read.attributes), eight(&base.attributes), "{name}");
            let (now, before) = (read.racial_limits.as_ref(), base.racial_limits.as_ref());
            assert_eq!(now.unwrap().animal, before.unwrap().animal, "{name}");
            assert_eq!(now.unwrap().edge, before.unwrap().edge, "{name}");
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn aspected_magicians_stay_what_they_are() {
    use personafix_core::model::magic::MagicTradition::*;
    let pool = common::pool().await;
    for (kind, group) in [
        (AspectedSorcery, "Sorcery"),
        (AspectedConjuring, "Conjuring"),
        (AspectedEnchanting, "Enchanting"),
    ] {
        let base: CharacterBase = serde_json::from_value(json!({
            "id": "id", "campaign_id": "c", "name": "Test", "edition": "SR5", "metatype": "Human",
            "magic_tradition": kind,
            "attributes": {
                "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
                "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": 4,
                "resonance": null,
            },
            "skills": [], "qualities": [], "augmentations": [], "spells": [],
            "skill_groups": [{"name": group, "skills": [], "rating": 3, "free": 2}],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [],
            "priority_selection": {"metatype": "E", "attributes": "A", "magic_or_resonance": "C",
                "skills": "B", "resources": "D"},
        }))
        .unwrap();
        let first = again(&export_sr5(&base, &pool).await.unwrap()).await;
        let second = again(&export_sr5(&first, &pool).await.unwrap()).await;
        for read in [first, second] {
            assert_eq!(read.magic_tradition, Some(kind));
            assert_eq!(read.attributes.magic, Some(4));
            assert_eq!(read.purchases.special_start, Some(3));
            let own = &read.skill_groups[0];
            assert_eq!((own.name.as_str(), own.rating, own.free), (group, 3, 2));
            let talents = read
                .qualities
                .iter()
                .filter(|q| q.name == "Aspected Magician");
            assert_eq!(
                talents.map(|q| (&*q.choice, q.free)).collect::<Vec<_>>(),
                [(group, true)]
            );
        }
    }
}

/// Files have some of them as magicians, and others with Magic but no talent.
#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn lesser_talents_stay_what_they_are() {
    use personafix_core::engine::{learning, spell_limits};
    use personafix_core::model::magic::MagicTradition;
    let pool = common::pool().await;
    let mut seen = vec![];
    for (name, _, base) in common::sr5_saves().await {
        let mut qualities = base.qualities.iter();
        let Some(kind) = qualities.find_map(|q| MagicTradition::of_quality(&q.name)) else {
            continue;
        };
        seen.push(kind);
        let read = again(&export_sr5(&base, &pool).await.unwrap()).await;
        for one in [&base, &read] {
            assert_eq!(one.magic_tradition, Some(kind), "{name}");
            assert_eq!(one.attributes.magic, base.attributes.magic, "{name}");
            assert_eq!(one.purchases.special_start, base.purchases.special_start);
            assert!(
                !one.build.as_ref().unwrap().sr5_talents.is_empty(),
                "{name}"
            );
            let own = one.qualities.iter();
            let own = own.filter(|q| MagicTradition::of_quality(&q.name).is_some());
            assert_eq!(own.count(), 1, "{name}");
            let now = SR5Rules.apply_improvements(one, &[]);
            let can =
                |group| learning::unlocked(&now.base, &now.effects, "x", "Magical Active", group);
            assert!(!can("Sorcery") && !can("Conjuring"), "{name}");
            assert_eq!(
                can("Enchanting"),
                kind == MagicTradition::Enchanter,
                "{name}"
            );
            let ritual = spell_limits::allows(&now.base, &now.effects, "Rituals", "", "");
            assert!(!ritual, "{name}");
        }
    }
    seen.sort_by_key(|k| format!("{k:?}"));
    assert_eq!(seen, [MagicTradition::Enchanter, MagicTradition::Explorer]);
}

/// Its file has the kind of spirit with the quality, and the kind of spell elsewhere.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_apprentice_keeps_both_choices() {
    use personafix_core::engine::{magic, spell_limits};
    use personafix_core::model::magic::MagicTradition;
    let pool = common::pool().await;
    let data: (String,) = sqlx::query_as(
        "SELECT data_json FROM catalog WHERE edition = 'SR5' AND kind = 'qualities/qualities' \
         AND name = 'Apprentice'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let base: CharacterBase = serde_json::from_value(json!({
        "id": "id", "campaign_id": "c", "name": "Test", "edition": "SR5", "metatype": "Human",
        "magic_tradition": "Apprentice",
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": 3,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "augmentations": [], "spells": [],
        "qualities": [{"id": "q", "name": "Apprentice", "quality_type": "Positive", "cost": 15,
            "source": "FA", "page": "47", "improvements": [], "incompatible_with": [],
            "free": true, "choice": "Spirit of Air",
            "data": serde_json::from_str::<Value>(&data.0).unwrap()}],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [],
        "priority_selection": {"metatype": "E", "attributes": "A", "magic_or_resonance": "C",
            "skills": "B", "resources": "D"},
    }))
    .unwrap();
    let file = export_sr5(&base, &pool).await.unwrap();
    let limit = "<improvement><improvedname>Health</improvedname><val>0</val>\
         <improvementttype>LimitSpellCategory</improvementttype><improvementsource>Quality\
         </improvementsource><enabled>True</enabled></improvement></improvements>";
    let file = file.replacen("</improvements>", limit, 1);
    assert!(file.contains(limit));
    let first = again(&file).await;
    let second = again(&export_sr5(&first, &pool).await.unwrap()).await;
    for read in [first, second] {
        assert_eq!(read.magic_tradition, Some(MagicTradition::Apprentice));
        assert_eq!(read.qualities.len(), 1);
        assert_eq!(read.qualities[0].choice, "Health, Spirit of Air");
        let now = SR5Rules.apply_improvements(&read, &[]);
        let may = |kind| spell_limits::allows(&now.base, &now.effects, kind, "LOS", "");
        assert!(may("Health") && !may("Combat"));
        let spirits = magic::of(&now).spirits;
        let spirits: Vec<_> = spirits.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(spirits, ["Spirit of Air"]);
    }
}

/// The art still brought it when the file is read again, so it costs nothing then either.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn what_came_with_an_art_stays_free() {
    use personafix_core::engine::{arts, magic};
    let pool = common::pool().await;
    let lesson = |id: &str, kind: &str, along: bool, required: Value| {
        json!({"id": id, "kind": kind, "name": id, "rating": 1, "included": along,
            "data": {"name": id, "source": "XX", "page": "1", "required": required}})
    };
    let base: CharacterBase = serde_json::from_value(json!({
        "id": "id", "campaign_id": "c", "name": "Test", "edition": "SR5", "metatype": "Human",
        "magic_tradition": "Magician",
        "attributes": {
            "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
            "intuition": 1, "charisma": 1, "edge": 2, "essence": 600, "magic": 3,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "augmentations": [], "spells": [], "qualities": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "purchases": {"initiations": [{}]},
        "items": [
            lesson("Tides", arts::ART, false, json!(null)),
            lesson("Ebb", arts::METAMAGIC, true, json!({"allof": {"art": "Tides"}})),
        ],
    }))
    .unwrap();
    let read = again(&export_sr5(&base, &pool).await.unwrap()).await;
    assert_eq!(read.items.len(), 2);
    for base in [base, read] {
        assert!(base.items.iter().any(arts::came_along));
        assert!(arts::open(&base).is_empty());
        assert_eq!(magic::learned_karma(&base), 0);
        assert!(arts::problems(&base).is_empty());
    }
}
