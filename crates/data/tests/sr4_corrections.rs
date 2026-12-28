//! Every correction of the SR4 data changes what it should on a character.
//! What that is stands in the ignored `vendor/sr4-book/expected/`: nothing from the books is here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use personafix_core::engine::{arms, people, pools};
use personafix_core::model::{
    attributes::RacialLimits,
    build::BuildSettings,
    character::CharacterDraft,
    edition::Edition,
    items::OwnedItem,
    priority::{PriorityLevel, PrioritySelection},
    qualities::Quality,
};
use personafix_core::rules::{sr4::SR4Rules, sr4_priority::special_points, traits::CharacterRules};
use personafix_data::{choices::options, shop};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

#[derive(Deserialize)]
struct Expected {
    kind: String,
    id: String,
    #[serde(default)]
    rating: i32,
    #[serde(default)]
    choice: String,
    /// What is different with it, by the names of [`shown`].
    changes: BTreeMap<String, i64>,
}

fn folder(name: &str) -> PathBuf {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/sr4-book");
    PathBuf::from(root).join(name)
}

fn read<T: for<'a> Deserialize<'a>>(name: &str) -> Vec<T> {
    let mut all = vec![];
    for file in std::fs::read_dir(folder(name)).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        all.extend(serde_json::from_str::<Vec<T>>(&text).unwrap());
    }
    all
}

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    SqlitePool::connect(&url).await.unwrap()
}

fn plain(magic: bool) -> CharacterDraft {
    let magic = magic.then_some(3);
    serde_json::from_value(json!({
        "id": "", "campaign_id": "", "name": "", "edition": "SR4", "metatype": "Human",
        "racial_limits": SR4Rules.racial_limits(&"Human".into()),
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 3, "logic": 3,
            "intuition": 3, "charisma": 3, "edge": 3, "essence": 600, "magic": magic,
            "resonance": null,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
        "tradition_name": magic.map(|_| "Hermetic"),
        "creation_points_spent": 0, "nuyen_spent": 0,
    }))
    .unwrap()
}

fn item(kind: &str, name: &str, rating: i32, data: Value) -> OwnedItem {
    OwnedItem {
        id: name.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        rating: rating as _,
        quantity: 1.0,
        equipped: true,
        data,
        ..Default::default()
    }
}

/// Every number of the character that one of these entries can change.
fn shown(d: &CharacterDraft) -> BTreeMap<String, i64> {
    let mut c = SR4Rules.apply_improvements(&d.as_base(), &[]);
    c.pools = pools::of(&c, &[]);
    c.arms = arms::of(&c, &Default::default());
    c.people = people::of(&c, Default::default());
    assert!(c.unapplied.is_empty(), "{:?}", c.unapplied);
    let mut out = BTreeMap::new();
    for test in &c.pools.tests {
        out.insert(test.name.clone(), test.value.into());
        for s in &test.situational {
            out.insert(
                format!("{}, {:?}", test.name, s.when.to_string()),
                s.value.into(),
            );
        }
    }
    for a in &c.arms.special_armor {
        out.insert(format!("armor: {}", a.against), a.rating.into());
    }
    for e in &c.effects {
        let of_kind = format!("{:?}: {}", e.kind, e.name);
        *out.entry(of_kind).or_default() += e.value as i64;
    }
    for contact in &c.base.contacts {
        out.insert("connection".to_string(), contact.connection.into());
        out.insert("loyalty".to_string(), contact.loyalty.into());
    }
    out.insert("income".to_string(), c.people.income.into());
    out.insert("wound offset".to_string(), c.pools.wound_offset.into());
    // What the lifestyles cost, with whatever changes that.
    let mut rest = d.clone();
    rest.items.retain(|i| i.file() != "lifestyles");
    let ((all, problems), (others, _)) = (d.items_price(), rest.items_price());
    assert!(problems.is_empty(), "{problems:?}");
    out.insert("homes".to_string(), (all - others).round() as i64);
    out
}

async fn entry(pool: &SqlitePool, kind: &str, id: &str) -> (String, Value) {
    let found: Option<(String, String)> = sqlx::query_as(
        "SELECT name, data_json FROM catalog WHERE edition = 'SR4' AND kind = ? AND id = ?",
    )
    .bind(kind)
    .bind(id)
    .fetch_optional(pool)
    .await
    .unwrap();
    let (name, data) = found.unwrap_or_else(|| panic!("no {kind} {id}"));
    (name, serde_json::from_str(&data).unwrap())
}

#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn each_correction_changes_what_it_should() {
    let pool = game().await;
    let all: Vec<Expected> = read("expected");
    assert!(!all.is_empty());
    for e in &all {
        let (name, data) = entry(&pool, &e.kind, &e.id).await;
        let mut d = plain(e.changes.contains_key("Drain"));
        if e.changes.contains_key("Drain") {
            let own = json!({"drain": "WIL + CHA"});
            d.items.push(item("traditions/traditions", "Ours", 0, own));
        }
        for (home, cost) in [("Middle", "1000"), ("High", "3000")] {
            let data = json!({"name": home, "cost": cost});
            d.items.push(item("lifestyles/lifestyles", home, 1, data));
        }
        let coat = json!({"name": "Coat", "b": "6", "i": "4"});
        d.items.push(item("armor/armors", "Coat", 0, coat));
        let before = shown(&d);
        let mut new = item(&e.kind, &name, e.rating, data.clone());
        new.choice = e.choice.clone();
        // Drugs do nothing until taken, and some have no effects to test.
        new.active = !new.data["bonus"].is_null();
        match e.kind.as_str() {
            "qualities/qualities" => d.qualities.push(Quality {
                id: "it".to_string(),
                name: name.clone(),
                data: Some(data),
                choice: e.choice.clone(),
                ..Default::default()
            }),
            "metatypes/metatypes" => {
                let mut limits = d.racial_limits.clone().unwrap();
                limits.bonus = data.get("bonus").cloned();
                d.racial_limits = Some(limits);
            }
            "armor/mods" => d.items.last_mut().unwrap().children.push(new),
            _ => d.items.push(new),
        }
        people::contacts::settle(&mut d.contacts, &d.qualities);
        let mut changed = shown(&d);
        changed.retain(|what, now| {
            *now -= before.get(what).copied().unwrap_or(0);
            *now != 0
        });
        // Bonuses themselves are named only where no number shows them.
        let bonus = |what: &str| what.contains(": ") && !what.starts_with(['R', 'a']);
        changed.retain(|what, _| e.changes.contains_key(what) || !bonus(what));
        assert_eq!(changed, e.changes, "{} {name}", e.kind);
    }
}

/// A correction nobody checks could be wrong without anyone noticing.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn every_correction_is_expected() {
    let pool = game().await;
    let expected: Vec<Expected> = read("expected");
    let prices: Vec<Price> = read("prices");
    let mut known: BTreeSet<_> = expected.iter().map(|e| (&e.kind, &e.id)).collect();
    known.extend(prices.iter().map(|p| (&p.kind, &p.id)));
    let corrections: Vec<Value> = read("corrections");
    let mut missing = vec![];
    // What was added has nothing to change; `added_contacts_are_suggested` looks at it.
    for c in corrections.iter().filter(|c| c["add"].is_null()) {
        let text = |field: &str| c[field].as_str().unwrap().to_string();
        let (kind, id) = (text("kind"), text("id"));
        // Those have a test of their own.
        if known.contains(&(&kind, &id))
            || c["field"] == "favoredpowers"
            || kind == "weapons/weapons"
        {
            continue;
        }
        let (_, data) = entry(&pool, &kind, &id).await;
        // Those are replaced by one for each choice, or only have a list to choose from.
        if data.get("hide").is_none() && !data["bonus"].to_string().contains("@excludecategory") {
            missing.push(format!("{kind} {id}"));
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    kind: String,
    id: String,
    quantity: f64,
    price: f64,
    /// "0" too if the book gives none.
    availability: String,
}

/// What the smaller books sell costs what they print, and comes with all its parts.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn additions_have_their_printed_price() {
    let pool = game().await;
    let all: Vec<Price> = read("prices");
    assert!(!all.is_empty());
    for p in &all {
        let (name, data) = entry(&pool, &p.kind, &p.id).await;
        let mut d = plain(true);
        let holder = (p.kind == "vehicles/mods").then_some("Van");
        if holder.is_some() {
            let van = json!({"name": "Van", "body": "10", "cost": "1"});
            d.items.push(item("vehicles/vehicles", "Van", 0, van));
        }
        let order: shop::Order = serde_json::from_value(json!({
            "kind": p.kind, "name": name, "id": p.id, "quantity": p.quantity,
        }))
        .unwrap();
        let mut ids = 0;
        let mut new_id = || {
            ids += 1;
            format!("i{ids}")
        };
        let offer = shop::offer(&pool, &d, &order, holder, &mut new_id).await;
        let offer = offer.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(offer.cost, p.price, "{name}");
        assert_eq!(offer.availability, p.availability, "{name}");
        let named = |part: &Value| match part {
            Value::Null => 0,
            Value::Array(all) => all.len(),
            _ => 1,
        };
        let parts = [
            &data["mods"]["name"],
            &data["mods"]["mod"],
            &data["gears"]["gear"],
            &data["accessories"]["accessory"],
        ];
        let parts: usize = parts.into_iter().map(named).sum();
        assert_eq!(offer.item.children.len(), parts, "{name}");
    }
    // Every thing added that can be bought is among them, and its book can be chosen.
    let priced: BTreeSet<_> = all.iter().map(|p| (p.kind.as_str(), &p.id)).collect();
    let books: Vec<String> = sqlx::query_scalar(
        "SELECT json_extract(data_json, '$.code') FROM catalog \
         WHERE edition = 'SR4' AND kind = 'books/books'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let sold = [
        "gear",
        "weapons",
        "armor",
        "vehicles",
        "cyberware",
        "bioware",
    ];
    for c in read::<Value>("corrections") {
        let Some(id) = c["add"].as_str().map(str::to_string) else {
            continue;
        };
        let (kind, source) = (c["kind"].as_str().unwrap(), c["source"].as_str().unwrap());
        let seen = [
            "contacts/contacts",
            "books/books",
            "ranges/ranges",
            // `characters_by_priorities_add_up_as_printed` does.
            "priorities/sr4",
            // `opponents.rs` does.
            "opponents/opponents",
            // `surroundings.rs` does.
            "surroundings/sight",
        ]
        .contains(&kind);
        if sold.contains(&kind.split('/').next().unwrap()) {
            assert!(priced.contains(&(kind, &id)), "{kind} {id} has no price");
        } else if !seen {
            let (_, data) = entry(&pool, kind, &id).await;
            let price = match kind {
                "qualities/qualities" => &data["bp"],
                "spells/spells" => &data["dv"],
                _ => panic!("no test looks at {kind} {id}"),
            };
            assert!(price.as_str().is_some_and(|p| !p.is_empty()), "{id}");
        }
        if kind != "books/books" {
            assert!(books.iter().any(|b| b == source), "{id}: no book {source}");
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    id: String,
    /// Of every range it has, with Strength 3.
    bands: Vec<Vec<String>>,
}

/// Weapons whose range is only in the text of their book.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn weapons_have_the_range_of_their_text() {
    let pool = game().await;
    let facts = personafix_data::arms::facts(&pool, Edition::SR4, &[])
        .await
        .unwrap();
    let all: Vec<Range> = read("ranges");
    assert!(!all.is_empty());
    for expected in &all {
        let (name, data) = entry(&pool, "weapons/weapons", &expected.id).await;
        let mut d = plain(false);
        d.attributes.strength = 3;
        d.items.push(item("weapons/weapons", &name, 0, data));
        let c = SR4Rules.apply_improvements(&d.as_base(), &[]);
        let arms = arms::of(&c, &facts);
        let weapon = arms.weapons.iter().find(|w| w.name == name).unwrap();
        let bands: Vec<_> = weapon.ranges.iter().map(|r| r.bands.clone()).collect();
        assert_eq!(bands, expected.bands, "{name}: {:?}", weapon.problems);
    }
    let known: BTreeSet<_> = all.iter().map(|r| r.id.as_str()).collect();
    for c in read::<Value>("corrections") {
        if c["field"] == "range" {
            let id = c["id"].as_str().unwrap();
            assert!(known.contains(id), "no test looks at the range of {id}");
        }
    }
}

/// The contacts described in the book can be picked, with what else they can be.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn added_contacts_are_suggested() {
    let pool = game().await;
    let known = personafix_data::people::suggestions(&pool, Edition::SR4).await;
    let known = known.unwrap().known;
    let corrections: Vec<Value> = read("corrections");
    let added = corrections
        .iter()
        .filter(|c| !c["add"].is_null() && c["kind"] == "contacts/contacts");
    let mut count = 0;
    for c in added {
        let one = known.iter().find(|k| c["name"] == k.name.as_str());
        let one = one.unwrap_or_else(|| panic!("{c} isn't suggested"));
        assert!(!one.also.is_empty() && !one.page.trim().is_empty(), "{c}");
        count += 1;
    }
    assert!(count > 0 && count == known.len());
}

/// The powers that a Way makes cheaper, and what they are for, are written as the data has them.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn favored_powers_exist() {
    let pool = game().await;
    let corrections: Vec<Value> = read("corrections");
    let all = corrections.iter().filter(|c| c["field"] == "favoredpowers");
    let mut ways = 0;
    for c in all {
        ways += 1;
        let (way, data) = entry(&pool, "qualities/qualities", c["id"].as_str().unwrap()).await;
        let lists = data["favoredpowers"].as_object().unwrap();
        let others: BTreeSet<&String> = lists.keys().filter(|k| !k.is_empty()).collect();
        let pick = options(&pool, Edition::SR4, &data).await.unwrap();
        let offered: BTreeSet<String> = pick.into_iter().flat_map(|p| p.options).collect();
        assert_eq!(offered.iter().collect::<BTreeSet<_>>(), others, "{way}");
        for power in lists.values().flat_map(|l| l.as_array().unwrap()) {
            let name = power.as_str().or(power["name"].as_str()).unwrap();
            let found = shop::describe(&pool, Edition::SR4, "powers/powers", name).await;
            let can_be = found.unwrap().pick.map_or(vec![], |p| p.options);
            for choice in power["choice"].as_array().into_iter().flatten() {
                let choice = choice.as_str().unwrap();
                assert!(
                    can_be.iter().any(|o| o == choice),
                    "{way}: {name} ({choice})"
                );
            }
        }
    }
    assert!(ways > 0);
}

/// A misspelled one would leave out nothing.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn categories_left_out_of_a_choice_exist() {
    let pool = game().await;
    let query = "SELECT name FROM catalog WHERE edition = 'SR4' AND kind = 'skills/categories'";
    let known: Vec<String> = sqlx::query_scalar(query).fetch_all(&pool).await.unwrap();
    assert!(!known.is_empty());
    let query = "SELECT data_json FROM catalog WHERE edition = 'SR4' \
                 AND data_json LIKE '%@excludecategory%'";
    let all: Vec<String> = sqlx::query_scalar(query).fetch_all(&pool).await.unwrap();
    let mut odd = BTreeSet::new();
    for data in &all {
        let mut rest = data.as_str();
        while let Some((_, after)) = rest.split_once("\"@excludecategory\":\"") {
            let (list, more) = after.split_once('"').unwrap();
            let named = list.split(',').map(str::trim);
            odd.extend(
                named
                    .filter(|c| !known.iter().any(|k| k == c))
                    .map(str::to_string),
            );
            rest = more;
        }
    }
    assert!(odd.is_empty(), "{odd:?}");
    assert_eq!(Edition::SR4, plain(false).edition);
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ByPriority {
    #[allow(dead_code)]
    page: String,
    letters: Value,
    /// What is different from a character with nothing.
    draft: BTreeMap<String, Value>,
    /// Spent and available.
    budget: BTreeMap<String, (i64, i64)>,
}

/// A character that a book makes with priorities, step by step, comes out as printed.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn characters_by_priorities_add_up_as_printed() {
    let pool = game().await;
    let presets = personafix_data::build::presets(&pool, Edition::SR4);
    let presets = presets.await.unwrap();
    let build = presets.iter().find(|p| p.settings.sr4.is_some());
    let build = build.expect("a table of priorities").settings.clone();
    let all: Vec<ByPriority> = read("priorities");
    assert!(!all.is_empty());
    for e in all {
        let mut whole = serde_json::to_value(plain(false)).unwrap();
        whole["build"] = serde_json::to_value(&build).unwrap();
        whole["priority_selection"] = e.letters;
        for (field, value) in e.draft {
            whole[field] = value;
        }
        let d: CharacterDraft = serde_json::from_value(whole).unwrap();
        let errors = SR4Rules.validate_creation(&d);
        assert!(errors.is_empty(), "{errors:?}");
        let budget = SR4Rules.budget(&d).into_iter();
        let budget: BTreeMap<_, _> = budget
            .map(|l| (l.key, (l.spent, l.available.unwrap())))
            .collect();
        assert_eq!(budget, e.budget);
    }
}

/// What is wrong with someone at Heritage A who has spent nothing, but has all that the metatype
/// brings.
async fn with_nothing(pool: &SqlitePool, build: &BuildSettings, who: &RacialLimits) -> Vec<String> {
    let mut d = plain(false);
    d.metatype = who.metatype.clone();
    d.racial_limits = Some(who.clone());
    d.build = Some(build.clone());
    let letter = |l: &str| serde_json::from_value(json!(l)).unwrap();
    d.priority_selection = Some(PrioritySelection {
        metatype: letter("A"),
        attributes: letter("B"),
        skills: letter("C"),
        resources: letter("D"),
        magic_or_resonance: letter("E"),
    });
    let a = &mut d.attributes;
    (a.body, a.agility, a.reaction) = (who.body.0, who.agility.0, who.reaction.0);
    (a.strength, a.willpower, a.logic) = (who.strength.0, who.willpower.0, who.logic.0);
    (a.intuition, a.charisma, a.edge) = (who.intuition.0, who.charisma.0, who.edge.0);
    personafix_data::grants::settle(pool, &mut d, 6.0)
        .await
        .unwrap();
    let errors = SR4Rules.validate_creation(&d).into_iter();
    errors.map(|e| e.message.to_string()).collect()
}

/// Metavariants share the points of their metatype, a letter lower; what isn't a metahuman or a
/// sapient critter can't be had with priorities.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn priorities_know_every_metatype() {
    let pool = game().await;
    let presets = personafix_data::build::presets(&pool, Edition::SR4);
    let presets = presets.await.unwrap();
    let build = presets.iter().find(|p| p.settings.sr4.is_some());
    let build = build.expect("a table of priorities").settings.clone();
    let table = build.sr4.as_ref().unwrap();
    let at_all = |who: &RacialLimits| special_points(table, who, PriorityLevel::A).is_some();
    let all = personafix_data::metatypes::list(&pool, Edition::SR4);
    let mut seen = BTreeSet::new();
    for one in all.await.unwrap() {
        let who = &one.limits;
        if at_all(who) {
            let errors = with_nothing(&pool, &build, who).await;
            assert!(errors.is_empty(), "{:?} {errors:?}", who.metavariant);
        }
        let at = |letter| special_points(table, who, letter);
        let can = match who.category.as_str() {
            "Metahuman" | "Sapient Critter" => true,
            "Shapeshifter" | "Special" => false,
            other => panic!("{other}: what is that?"),
        };
        assert_eq!(at(PriorityLevel::A).is_some(), can, "{:?}", who.metatype);
        assert!(!can || at(PriorityLevel::A) > at(PriorityLevel::B));
        seen.insert((who.category.clone(), who.metavariant.is_some()));
    }
    assert!(seen.contains(&("Metahuman".to_string(), true)), "{seen:?}");
}

/// A quality with a choice in it is replaced by one for each: they can be picked, and only one.
#[tokio::test]
#[ignore = "needs game_data.db and vendor/sr4-book"]
async fn one_of_the_variants_can_be_taken() {
    let pool = game().await;
    let corrections: Vec<Value> = read("corrections");
    let mut families: BTreeMap<String, Vec<(String, Value)>> = BTreeMap::new();
    for c in corrections
        .iter()
        .filter(|c| c["set"].get("hide").is_none())
    {
        let Some(original) = c["copy"].as_str() else {
            continue;
        };
        let (kind, id) = (c["kind"].as_str().unwrap(), c["id"].as_str().unwrap());
        let (name, data) = entry(&pool, kind, id).await;
        assert!(data.get("hide").is_none(), "{name} can't be picked");
        let (_, old) = entry(&pool, kind, original).await;
        if old.get("hide").is_some() {
            let family = families.entry(original.to_string()).or_default();
            family.push((name, data));
        }
    }
    assert!(!families.is_empty());
    for (name, data) in families.values().flatten() {
        let family = families.values().find(|f| f.iter().any(|v| &v.0 == name));
        let against = &data["forbidden"]["oneof"]["quality"];
        let against = against.as_array().cloned().unwrap_or_default();
        for (other, _) in family.unwrap().iter().filter(|v| &v.0 != name) {
            assert!(against.contains(&json!(other)), "{name} and {other}");
        }
    }
}
