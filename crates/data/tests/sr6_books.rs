//! Every SR6 book besides the core one can be left out, with everything from it.

use personafix_core::engine::sr6_gear::fit;
use personafix_core::engine::{pools::SkillFacts, sr6};
use personafix_core::model::{
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    house_rules::HouseRules,
    items::OwnedItem,
};
use personafix_core::rules::{sr6::SR6Rules, traits::CharacterRules};
use personafix_data::layer::{self, Layer};
use personafix_data::{catalog, shop};
use sqlx::SqlitePool;
use std::collections::BTreeSet;

#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn a_table_without_a_book_is_offered_nothing_from_it() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let books = layer::books(&pool, Edition::SR6).await.unwrap();
    let mut chosen = BTreeSet::new();
    for book in &books {
        assert!(
            chosen.insert(book.code.clone()),
            "{} is there twice",
            book.code
        );
    }
    let kinds = [
        "weapons/weapons",
        "armor/armors",
        "armor/mods",
        "edge/uses",
        "qualities/qualities",
    ];
    let sources = async |pool: &SqlitePool| {
        let mut found = BTreeSet::new();
        for kind in kinds {
            let all = catalog::listed(pool, Edition::SR6, kind).await.unwrap();
            assert!(!all.is_empty(), "{kind}");
            // What the shop has is told apart in the same way.
            if kind.starts_with("weapons") || kind.starts_with("armor") {
                let sold = shop::list(pool, Edition::SR6, kind).await.unwrap();
                found.extend(sold.into_iter().map(|l| l.source));
            }
            for item in all {
                found.insert(item.source);
            }
        }
        found
    };
    let all = sources(&pool).await;
    // Whatever there is something from can be chosen.
    assert!(all.is_subset(&chosen), "{all:?} {chosen:?}");
    assert!(all.len() > 1, "{all:?}");
    let house = HouseRules {
        books: Some(vec![]),
        ..Default::default()
    };
    let few = Layer::new(&pool, Edition::SR6, &[], &house).await.unwrap();
    let core = BTreeSet::from([layer::core_book(Edition::SR6)]);
    assert_eq!(sources(&few.pool).await, core);

    // Steps and choices only come from the other books.
    for kind in ["qualities/paths", "qualities/options", "weapons/mods"] {
        let count = async |pool| {
            catalog::listed(pool, Edition::SR6, kind)
                .await
                .unwrap()
                .len()
        };
        assert!(count(&pool).await > 0, "{kind}");
        assert_eq!(count(&few.pool).await, 0, "{kind}");
    }
    let choices = async |pool| {
        let offers = personafix_data::sr6::qualities(pool).await.unwrap().offers;
        let asked = offers.into_iter().filter(|o| o.quality.source == "SR6");
        asked
            .filter_map(|o| Some(o.ask?.options.len()))
            .sum::<usize>()
    };
    let (every, own) = (choices(&pool).await, choices(&few.pool).await);
    assert!(every > own, "{every} {own}");
}

fn base() -> CharacterBase {
    let draft: CharacterDraft = serde_json::from_value(serde_json::json!({
        "name": "", "edition": "SR6", "metatype": "Human", "magic_tradition": null,
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600,
            "magic": null, "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap();
    draft.as_base()
}

/// The shop finds things by name, so two of a kind with the same name would be one.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn no_two_things_of_a_kind_have_the_same_name() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let twice: Vec<(String, String)> = sqlx::query_as(
        "SELECT kind, name FROM catalog WHERE edition = 'SR6' \
         AND (kind LIKE 'weapons/%' OR kind LIKE 'armor/%' OR kind LIKE 'gear/%' \
         OR kind LIKE 'edge/%' OR kind IN ('qualities/paths', 'qualities/options')) \
         GROUP BY kind, lower(name) HAVING count(*) > 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(twice.is_empty(), "{twice:?}");
}

/// Every weapon can be used, and what it is loaded with can be bought. `SHOW=1` prints them.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn every_weapon_can_be_used() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let skills = personafix_data::sr6::skills(&pool).await.unwrap();
    let all = async |kind: &str| {
        let all = catalog::listed(&pool, Edition::SR6, kind).await.unwrap();
        let item = |i: catalog::CatalogItem| OwnedItem {
            id: i.id.clone(),
            catalog_id: i.id,
            kind: i.kind,
            name: i.name,
            rating: if i.data["rated"] == true { 4 } else { 0 },
            quantity: 7.0,
            wireless: true,
            // Some weapons only take this kind.
            choice: "Flechette".to_string(),
            data: i.data,
            ..Default::default()
        };
        all.into_iter().map(item).collect::<Vec<_>>()
    };
    let weapons = all("weapons/weapons").await;
    let mut ammunition = all("weapons/ammunitionprices").await;
    ammunition.extend(weapons.iter().cloned());
    let (mut wrong, mut seen) = (vec![], 0);
    for weapon in &weapons {
        let mut base = base();
        base.attributes.strength = 9;
        base.items = vec![weapon.clone()];
        let more = ammunition.iter().filter(|a| a.id != weapon.id);
        base.items.extend(more.cloned());
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        c.pools = sr6::pools(&c, &skills);
        sr6::arm(&mut c);
        let sheet = c.sr6.unwrap();
        let Some(own) = sheet.weapons.iter().find(|w| w.id == weapon.id) else {
            continue;
        };
        seen += 1;
        let name = &weapon.name;
        if std::env::var("SHOW").is_ok() {
            let modes: Vec<_> = own.modes.iter().map(|m| (&m.name, &m.damage)).collect();
            let ammunition = own.ammunition.len();
            println!(
                "{name}: {} ({}) {:?} {} {modes:?} {}/{ammunition}",
                own.skill, own.specialization, own.attack_ratings, own.damage, own.magazine
            );
        }
        if own.attack_ratings.iter().all(Option::is_none) {
            wrong.push(format!("{name}: no attack rating"));
        }
        if own.magazine > 0 && own.ammunition.is_empty() {
            wrong.push(format!("{name}: no ammunition"));
        }
        let known = |s: &SkillFacts| s.name == own.skill;
        if !skills.iter().any(known) {
            wrong.push(format!("{name}: no skill {}", own.skill));
        }
        wrong.extend(own.notes.iter().map(|n| format!("{name}: {n}")));
    }
    assert!(seen > 80, "{seen}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whatever goes on a weapon changes a number of it, brings something, or says what it is for.
/// `SHOW=1` prints them.
#[tokio::test]
#[ignore = "needs game_data.db and the user's own SR6 books"]
async fn every_part_of_a_weapon_does_something() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    let pool = SqlitePool::connect(&url).await.unwrap();
    let all = async |kind: &str| {
        let all = catalog::listed(&pool, Edition::SR6, kind).await.unwrap();
        let item = |i: catalog::CatalogItem| OwnedItem {
            id: i.id.clone(),
            catalog_id: i.id,
            kind: i.kind,
            name: i.name,
            rating: if i.data["rated"] == true { 2 } else { 0 },
            data: i.data,
            ..Default::default()
        };
        all.into_iter().map(item).collect::<Vec<_>>()
    };
    let weapons = all("weapons/weapons").await;
    let numbers = |weapon: &OwnedItem| {
        let mut base = base();
        base.items = vec![weapon.clone()];
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        sr6::arm(&mut c);
        let sheet = c.sr6.unwrap();
        let own = sheet.weapons.into_iter().find(|w| w.id == weapon.id);
        own.map(|w| (w.attack_ratings, w.modes, w.damage, w.magazine))
    };
    let mut wrong = vec![];
    let mut parts = all("weapons/mods").await;
    parts.extend(all("weapons/accessories").await);
    assert!(parts.len() > 70, "{}", parts.len());
    for mut part in parts {
        let rules = part.data["rules"].clone();
        let options = rules["pick"]["options"].as_array().cloned();
        let options = options.unwrap_or_else(|| vec!["".into()]);
        let fitting = weapons
            .iter()
            .find(|w| fit::goes_in(&part, w).unwrap() && numbers(w).is_some());
        let Some(weapon) = fitting else {
            // What goes in another part.
            let held = rules["fits"].to_string().contains("mods");
            if !held && !rules["fits"].to_string().contains("Grenades") {
                wrong.push(format!("{}: goes on no weapon", part.name));
            }
            continue;
        };
        let before = numbers(weapon);
        let says = part.data.get("play").is_some();
        let brings = ["holds", "includes", "addsMounts"];
        let brings = brings.iter().any(|b| rules.get(b).is_some());
        let mut changed = false;
        for option in &options {
            part.choice = option.as_str().unwrap_or_default().to_string();
            (part.active, part.wireless) = (true, true);
            let mut with = weapon.clone();
            with.children = vec![part.clone()];
            let after = numbers(&with);
            changed |= after != before;
            if std::env::var("SHOW").is_ok() && after != before {
                let (b, a) = (before.clone().unwrap(), after.unwrap());
                let modes = |all: &[personafix_core::engine::sr6_gear::arms::Sr6Mode]| {
                    let close = all.iter().map(|m| (m.name.clone(), m.attack_ratings[0]));
                    close.collect::<Vec<_>>()
                };
                println!(
                    "{} {} on {}: {:?} {} {} {:?} -> {:?} {} {} {:?}",
                    part.name,
                    part.choice,
                    weapon.name,
                    b.0,
                    b.2,
                    b.3,
                    modes(&b.1),
                    a.0,
                    a.2,
                    a.3,
                    modes(&a.1)
                );
            }
        }
        if !changed && !says && !brings && rules["plain"] != true {
            wrong.push(format!("{}: does nothing", part.name));
        } else if part.data["source"] == "FS" && !changed && !says && !brings {
            println!("{}: only there", part.name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
