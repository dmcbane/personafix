//! Files for virtual tabletops.

use personafix_core::model::{items::OwnedItem, said::Said};
use personafix_import_export::tabletop::{self, Target};
use sqlx::SqlitePool;
use tauri::State;

use super::character::{get_character_base_db, get_character_db, with_pools};
use super::details::load_extras_db;
use super::get_pool;
use super::house_rules::game_of;
use crate::error::AppError;
use crate::state::AppState;

fn empty(item: &mut OwnedItem) {
    item.loaded.clear();
    item.children.iter_mut().for_each(empty);
}

/// What none of the programs can take from the file is in the answer.
pub async fn export_tabletop_db(
    pool: &SqlitePool,
    game: Option<&SqlitePool>,
    id: &str,
    path: &str,
    target: Target,
) -> Result<Vec<Said>, AppError> {
    let character = with_pools(get_character_db(pool, id).await?, game).await?;
    let mut unloaded = get_character_db(pool, id).await?;
    for item in &mut unloaded.base.items {
        empty(item);
    }
    let unloaded = with_pools(unloaded, game).await?.arms.weapons;
    let extras = load_extras_db(pool, id).await?;
    let made =
        tabletop::file(&character, &unloaded, &extras, target).map_err(AppError::validation)?;
    tokio::fs::write(path, made.text).await?;
    Ok(made.notes)
}

#[tauri::command]
pub async fn export_tabletop(
    character_id: String,
    out_path: String,
    target: Target,
    state: State<'_, AppState>,
) -> Result<Vec<Said>, AppError> {
    let pool = get_pool(&state).await?;
    let base = get_character_base_db(&pool, &character_id).await?;
    let game = game_of(&state, base.edition, base.build.as_ref()).await?;
    export_tabletop_db(&pool, game.as_ref(), &character_id, &out_path, target).await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use personafix_core::model::character::ComputedCharacter;
    use personafix_core::model::{attributes::Metatype, edition::Edition};
    use serde_json::{Value, json};

    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::{create_character_db, save_character_base_db};
    use crate::commands::import_export::import_chummer_character_db;
    use crate::commands::test_support::{setup_game_data_db, setup_test_db};

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    /// All entries of a list of the file, which is an object if there is only one.
    fn each<'a>(within: &'a Value, list: &str, one: &str) -> Vec<&'a Value> {
        match &within[list][one] {
            Value::Array(all) => all.iter().collect(),
            Value::Null => vec![],
            single => vec![single],
        }
    }

    async fn made(edition: Edition, data: Value) -> Result<(Value, Vec<String>), AppError> {
        let (pool, game) = (setup_test_db().await, setup_game_data_db().await);
        create_campaign_db(&pool, "c", "Campaign", &edition.to_string())
            .await
            .unwrap();
        create_character_db(&pool, "a", "c", &edition, "Vex", &Metatype::Human, None)
            .await
            .unwrap();
        let base = get_character_base_db(&pool, "a").await.unwrap();
        let mut all = serde_json::to_value(&base).unwrap();
        for (field, value) in data.as_object().unwrap() {
            all[field] = value.clone();
        }
        let base = serde_json::from_value(all).unwrap();
        save_character_base_db(&pool, &base).await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("vex.json");
        let notes =
            export_tabletop_db(&pool, Some(&game), "a", path.to_str().unwrap(), Target::Sr5)
                .await?;
        let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let notes = notes.iter().map(|n| n.to_string()).collect();
        Ok((file["characters"]["character"].clone(), notes))
    }

    /// The importers read lists of one, of many and of none in three ways, and count attributes.
    #[tokio::test]
    async fn a_file_has_the_finished_numbers() {
        let gun = json!({
            "id": "gun", "kind": "weapons/weapons", "catalog_id": "entry-of-gun", "name": "Popper",
            "rating": 0, "quantity": 1.0, "choice": "", "equipped": true, "loaded": "rounds",
            "data": {"type": "Ranged", "category": "Heavy Pistols", "damage": "4P", "ap": "-1",
                     "accuracy": "5", "ammo": "9(c)", "mode": "SA", "cost": "100", "weapontype": "gun"},
            "children": [{
                "id": "scope", "kind": "weapons/accessories", "catalog_id": "", "name": "Scope",
                "rating": 0, "quantity": 1.0, "choice": "",
                "data": {"mount": "Top/Side", "cost": "10"}, "children": [],
            }],
        });
        let rounds = json!({
            "id": "rounds", "kind": "gear/gears", "catalog_id": "", "name": "Ammo: Pop",
            "rating": 0, "quantity": 30.0, "choice": "",
            "data": {"category": "Ammunition", "cost": "2", "ammoforweapontype": "gun",
                     "weaponbonus": {"ap": "-3", "damage": "1"}},
            "children": [],
        });
        let coat = json!({
            "id": "coat", "kind": "armor/armors", "catalog_id": "", "name": "Coat", "rating": 0,
            "quantity": 1.0, "choice": "", "equipped": true,
            "data": {"category": "Armor", "armor": "7", "cost": "50", "avail": "4"},
            "children": [{
                "id": "pads", "kind": "armor/mods", "catalog_id": "", "name": "Pads", "rating": 3,
                "quantity": 1.0, "choice": "", "equipped": true,
                "data": {"armor": "+Rating", "cost": "Rating * 5", "avail": "+2R"},
                "children": [],
            }],
        });
        let way = json!({
            "id": "way", "kind": "traditions/traditions", "catalog_id": "", "name": "Way",
            "rating": 0, "quantity": 1.0, "choice": "", "data": {"drain": "{WIL} + {CHA}"},
            "children": [],
        });
        let arm = json!({
            "id": "arm", "kind": "cyberware/cyberwares", "catalog_id": "", "name": "Arm",
            "rating": 0, "quantity": 1.0, "choice": "",
            "data": {"category": "Cyberlimb", "ess": "1", "capacity": "15", "cost": "900"},
            "children": [{
                "id": "hook", "kind": "cyberware/cyberwares", "catalog_id": "", "name": "Hook",
                "rating": 2, "quantity": 1.0, "choice": "",
                "data": {"category": "Cyberlimb", "ess": "0", "capacity": "[Rating]", "cost": "70"},
                "children": [],
            }],
        });
        let deck = json!({
            "id": "deck", "kind": "gear/gears", "catalog_id": "", "name": "Deck", "rating": 0,
            "quantity": 1.0, "choice": "", "data": {"category": "Cyberdecks", "cost": "500"},
            "children": [{
                "id": "tool", "kind": "gear/gears", "catalog_id": "", "name": "Tool", "rating": 0,
                "quantity": 1.0, "choice": "",
                "data": {"category": "Common Programs", "cost": "80"}, "children": [],
            }],
        });
        let (c, notes) = made(
            Edition::SR5,
            json!({
                "items": [gun, rounds, coat, way, arm, deck],
                "magic_tradition": "Magician",
            }),
        )
        .await
        .unwrap();

        let attributes = c["attributes"][1]["attribute"].as_array().unwrap();
        let codes: Vec<_> = attributes
            .iter()
            .map(|a| a["name"].as_str().unwrap())
            .collect();
        // Magic and Resonance only of those who have them.
        let order = [
            "BOD", "AGI", "REA", "STR", "CHA", "INT", "LOG", "WIL", "EDG", "ESS",
        ];
        assert_eq!(codes, order);
        assert!(each(&c, "skills", "skill").len() > 1);
        assert_eq!(c["alias"], Value::Null);
        assert_eq!(c["spells"], Value::Null);

        let gears = each(&c, "gears", "gear");
        let named = |name: &str| *gears.iter().find(|g| g["name"] == name).unwrap();
        let gear = named("Ammo: Pop");
        assert_eq!(
            (&gear["qty"], &gear["isammo"]),
            (&json!("30"), &json!("True"))
        );
        // One importer reads programs in a device and beside it: each is there once.
        assert_eq!(named("Deck")["children"], Value::Null);
        assert_eq!(
            (&named("Deck")["cost"], &named("Tool")["cost"]),
            (&json!("500"), &json!("80"))
        );

        // Foundry takes the first of the list that isn't "willpower", and a sheet the second here.
        assert_eq!(c["tradition"]["drainattributes"], "WIL + CHA");
        assert_eq!(
            c["tradition"]["drainattribute"]["attr"],
            json!(["willpower", "CHA"])
        );

        // One entry stands alone. Parts without these are dropped.
        let arm = &c["cyberwares"]["cyberware"];
        assert_eq!(
            (&arm["owncost"], &arm["capacity"]),
            (&json!("900"), &json!("15"))
        );
        assert_eq!(arm["children"]["cyberware"]["capacity"], "[2]");
        // With a quantity, Foundry counts the price of parts twice.
        for thing in [arm, &c["armors"]["armor"]] {
            assert!(thing.get("qty").is_none());
        }
        let weapons = each(&c, "weapons", "weapon");
        let gun = weapons.iter().find(|w| w["name"] == "Popper").unwrap();
        assert_eq!(gun["sourceid"], "entry-of-gun");
        assert_eq!(gun["accessories"]["accessory"]["mount"], "Top");
        // Both with what is in it and without, as some add it again.
        assert_eq!((&gun["damage"], &gun["ap"]), (&json!("5P"), &json!("-4")));
        assert_eq!(gun["damage_noammo_english"], "4P");
        assert_eq!(gun["ap_noammo"], "-1");
        let clip = &gun["clips"]["clip"];
        assert_eq!((&clip["id"], &clip["count"]), (&gear["guid"], &json!("9")));
        assert_eq!(clip["ammotype"]["weaponbonusdamage"], "+1");
        assert_eq!(gun["currentammo"], clip["name"]);
        // With its modifications, which are listed as well.
        let coat = &c["armors"]["armor"];
        assert_eq!(coat["armor"], "10");
        assert_eq!(coat["armormods"]["armormod"]["armor"], "3");
        // Each with what is in it, and by itself.
        assert_eq!(
            (&coat["cost"], &coat["owncost"]),
            (&json!("65"), &json!("50"))
        );
        assert_eq!(coat["armormods"]["armormod"]["cost"], "15");
        assert_eq!(coat["avail"], "6R");
        assert!(!notes.is_empty());
    }

    #[tokio::test]
    async fn other_editions_are_refused() {
        let refused = made(Edition::SR4, json!({})).await.unwrap_err();
        assert!(refused.to_string().contains("edition"), "{refused}");
    }

    /// Without the game data the skills would be missing, and nobody would notice.
    #[tokio::test]
    async fn no_file_without_game_data() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c", "Campaign", "SR5")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "a",
            "c",
            &Edition::SR5,
            "Vex",
            &Metatype::Human,
            None,
        )
        .await
        .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("vex.json");
        let refused =
            export_tabletop_db(&pool, None, "a", path.to_str().unwrap(), Target::Sr5).await;
        assert!(refused.is_err());
        assert!(!path.exists());
    }

    /// Runs a script of `tools/tabletop` with something from `vendor/vtt`.
    fn judge(script: &str, args: &[&str], files: &[PathBuf]) -> Value {
        let mut run = Command::new("node");
        run.current_dir(root())
            .arg(format!("tools/tabletop/{script}"));
        let out = run.args(args).args(files).output().unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{script}: {error}");
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn number(value: &Value) -> f64 {
        let text = value.as_str().map(str::to_string);
        let text = text.unwrap_or_else(|| value.to_string());
        text.parse()
            .unwrap_or_else(|_| panic!("{value} is no number"))
    }

    /// What a sheet holds afterwards, against the character.
    fn compare(sheet: &str, seen: &Value, c: &ComputedCharacter, name: &str) {
        let v = &seen["values"];
        let a = &c.computed_attributes;
        for (long, short, total) in [
            ("body", "bod", a.body),
            ("agility", "agi", a.agility),
            ("reaction", "rea", a.reaction),
            ("strength", "str", a.strength),
            ("charisma", "cha", a.charisma),
            ("intuition", "int", a.intuition),
            ("logic", "log", a.logic),
            ("willpower", "wil", a.willpower),
        ] {
            let (own, more) = match sheet {
                "a5" => (format!("{long}_base"), format!("{long}_modifier")),
                _ => (format!("{short}_base"), format!("{short}_aug")),
            };
            let there = number(&v[&own]) + number(&v[&more]);
            assert_eq!(there, f64::from(total), "{sheet} {name}: {long}");
        }
        let essence = if sheet == "a5" {
            "essence"
        } else {
            "ess_total"
        };
        let left = f64::from(a.essence) / 100.0;
        assert!(
            (number(&v[essence]) - left).abs() < 0.005,
            "{sheet} {name}: Essence"
        );

        let values = v.as_object().unwrap();
        let count = |ends: &[&str]| {
            let named = |k: &&String| {
                ends.iter()
                    .any(|e| k.starts_with("repeating_") && k.ends_with(e))
            };
            values.keys().filter(named).count()
        };
        let base = &c.base;
        let (qualities, contacts): (&[&str], &str) = match sheet {
            "a5" => (&["_quality"], "_name"),
            _ => (&["_posqualityname", "_negqualityname"], "_contactname"),
        };
        assert_eq!(
            count(qualities),
            base.qualities.len(),
            "{sheet} {name}: qualities"
        );
        let people = values
            .keys()
            .filter(|k| k.starts_with("repeating_contacts_"));
        let people = people.filter(|k| k.ends_with(contacts)).count();
        assert_eq!(people, base.contacts.len(), "{sheet} {name}: contacts");

        let is_program = |i: &&personafix_core::model::items::OwnedItem| {
            ["Common Programs", "Hacking Programs"].contains(&i.field("category"))
        };
        let gear = base.items.iter().filter(|i| i.kind == "gear/gears");
        let gear = gear.flat_map(|i| std::iter::once(i).chain(&i.children));
        let programs = gear.filter(is_program).count();
        let line = if sheet == "a5" {
            "_program"
        } else {
            "_programname"
        };
        let lines = values
            .keys()
            .filter(|k| k.starts_with("repeating_programs_") && k.ends_with(line));
        assert_eq!(lines.count(), programs, "{sheet} {name}: programs");

        if sheet == "a5" {
            let ranges = c.arms.weapons.iter().filter_map(|w| w.ranges.first());
            let furthest = |bands: &[String]| -> Option<String> {
                let ends = bands.iter().map(|b| b.split('-').nth(1));
                ends.collect::<Option<Vec<_>>>().map(|e| e.join("/"))
            };
            for wanted in ranges.filter_map(|r| furthest(&r.bands)) {
                let there = values
                    .iter()
                    .any(|(k, v)| k.ends_with("_range") && *v == *wanted);
                assert!(there, "{sheet} {name}: {wanted}");
            }
        }
        let mut compared = 0;
        for pool in c.pools.skills.iter().filter(|p| !p.knowledge) {
            let Some(dice) = pool.pool else { continue };
            // This sheet lists its skills by number, and takes the attribute from its own.
            let line = seen["skills"].as_object().into_iter().flatten();
            let line = line.into_iter().find(|(_, skill)| **skill == *pool.name);
            let own = match (sheet, line) {
                ("c5", Some((line, _))) => {
                    let n = line.trim_start_matches("skillname");
                    let of = |what: &str| number(&v[format!("{what}{n}")]);
                    of("skillrating") + of("skillbonus")
                }
                ("a5", _) => {
                    let mut lines = values
                        .iter()
                        .filter(|(k, _)| k.starts_with("repeating_active_"));
                    let line = lines.find(|(k, s)| k.ends_with("_skill") && **s == *pool.name);
                    let Some((line, _)) = line else { continue };
                    number(&v[line.replace("_skill", "_dicepool")])
                }
                _ => continue,
            };
            let attribute = match pool.attribute.as_str() {
                "BOD" => a.body,
                "AGI" => a.agility,
                "REA" => a.reaction,
                "STR" => a.strength,
                "CHA" => a.charisma,
                "INT" => a.intuition,
                "LOG" => a.logic,
                "WIL" => a.willpower,
                "MAG" => a.magic.unwrap_or(0),
                "RES" => a.resonance.unwrap_or(0),
                other => panic!("{other}"),
            };
            assert_eq!(
                own + f64::from(attribute),
                f64::from(dice),
                "{sheet} {name}: {}",
                pool.name
            );
            compared += 1;
        }
        assert!(compared > 0, "{sheet} {name}: no skills");
    }

    /// The sheets' own importers and the type that FoundryVTT's declares are the judges.
    #[tokio::test]
    #[ignore = "needs vendor/, game_data.db and Node"]
    async fn the_importers_take_the_characters_of_chummer() {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(root().join("game_data.db"))
            .read_only(true);
        let game = SqlitePool::connect_with(options).await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let saves = root().join("vendor/chummer5a/Chummer.Tests/TestFiles");
        let mut all = vec![];
        for entry in std::fs::read_dir(saves).unwrap() {
            let from = entry.unwrap().path();
            if from.extension().is_none_or(|e| e != "chum5") {
                continue;
            }
            let pool = setup_test_db().await;
            create_campaign_db(&pool, "c1", "Campaign", "SR5")
                .await
                .unwrap();
            let id = import_chummer_character_db(&pool, &game, "c1", from.to_str().unwrap())
                .await
                .unwrap();
            let to = folder.path().join(format!("{}.json", all.len()));
            export_tabletop_db(&pool, Some(&game), &id, to.to_str().unwrap(), Target::Sr5)
                .await
                .unwrap();
            let character = get_character_db(&pool, &id).await.unwrap();
            all.push((to, with_pools(character, Some(&game)).await.unwrap()));
        }
        assert!(all.len() > 30);
        let files: Vec<_> = all.iter().map(|(file, _)| file.clone()).collect();

        for sheet in ["a5", "c5"] {
            let page = format!("vendor/vtt/r20/{sheet}.html");
            let seen = judge("roll20.mjs", &[sheet, &page], &files);
            for (file, character) in &all {
                let seen = &seen[file.to_str().unwrap()];
                let name = &character.base.name;
                assert_eq!(seen["problems"], json!([]), "{sheet} {name}");
                compare(sheet, seen, character, name);
            }
        }

        let importer = "vendor/vtt/SR5-FoundryVTT/src/module/apps/actorImport";
        let found = judge("foundry.mjs", &[importer, "ActorSchema"], &files);
        let found = found.as_array().unwrap().iter();
        // It asks whether these are there before it uses them, or never uses them.
        let harmless = [
            "sourceid: null",
            "skillgroup: null",
            "skillgroup_english: null",
            "skillcategory: null",
            "skillcategory_english: null",
            "descriptors: null",
            "descriptors_english: null",
            "ranges.name_english: missing",
        ];
        let wrong = found.filter_map(|f| f["what"].as_str());
        let wrong = wrong.filter(|w| !harmless.iter().any(|h| w.contains(h)));
        // Never read, or only when they are there. A new name here has to be looked up first.
        #[rustfmt::skip]
        let unread = [
            "action", "ap", "availableammo", "bp", "capacity", "conditionmonitor", "currentammo",
            "damage", "dice", "extra", "extra_english", "gears", "grade", "group", "guid", "karma",
            "limit", "matrixcoldinitdice", "max", "maxrating", "metamagics", "min", "otherarmors",
            "page", "settings", "slots", "source", "sourceid", "special", "suid", "type",
        ];
        let wrong = wrong.filter(|w| {
            let field = w
                .strip_suffix(": missing")
                .and_then(|w| w.rsplit('.').next());
            // But a part of an augmentation, an accessory and what a weapon does are lost without.
            let needed = ["cyberware.capacity:", "weapon.damage:", "accessory.mount:"];
            field.is_none_or(|f| !unread.contains(&f)) || needed.iter().any(|n| w.contains(n))
        });
        assert_eq!(wrong.collect::<Vec<_>>(), Vec::<&str>::new());
    }

    /// For Roll20's two sheets for SR6, from an invented character.
    async fn sixth(target: Target) -> (Value, Vec<String>) {
        let pool = setup_test_db().await;
        for (id, name, attribute) in [
            ("s1", "Firearms", "AGI"),
            ("s2", "Close Combat", "AGI"),
            ("s3", "Influence", "CHA"),
        ] {
            let data = json!({"name": name, "attribute": attribute, "untrained": true});
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', 'skills/skills', ?, ?, '', '', '', ?)",
            )
            .bind(id)
            .bind(name)
            .bind(data.to_string())
            .execute(&pool)
            .await
            .unwrap();
        }
        let limits = serde_json::from_value(json!({
            "metatype": "Human", "edition": "SR6", "body": [1, 6], "agility": [1, 6],
            "reaction": [1, 6], "strength": [1, 6], "willpower": [1, 6], "logic": [1, 6],
            "intuition": [1, 6], "charisma": [1, 6], "edge": [1, 5],
        }))
        .unwrap();
        create_campaign_db(&pool, "c", "Campaign", "SR6")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "a",
            "c",
            &Edition::SR6,
            "Vex",
            &Metatype::Human,
            Some(&limits),
        )
        .await
        .unwrap();
        let base = get_character_base_db(&pool, "a").await.unwrap();
        let mut all = serde_json::to_value(&base).unwrap();
        let item = |id: &str, kind: &str, name: &str, data: Value, children: Vec<Value>| {
            json!({"id": id, "kind": kind, "catalog_id": "", "name": name, "rating": 2,
                "quantity": 1.0, "choice": "", "data": data, "children": children})
        };
        let gun = item(
            "gun",
            "weapons/weapons",
            "Popper",
            json!({
                "category": "Rifles", "attackRatings": [4, 11, null, null, null], "damageValue": 12,
                "damageType": "S", "damageText": "12S", "firingModes": ["SA", "FA"],
                "rules": {"skill": "Firearms", "plain": true, "ammunition": ["Pop"]}, "source": "X", "page": "7",
            }),
            vec![item(
                "sight",
                "weapons/accessories",
                "Smartgun toy",
                json!({}),
                vec![],
            )],
        );
        let ride = |id: &str, name: &str, drone: bool, handling: i32| {
            item(
                id,
                "vehicles/vehicles",
                name,
                json!({
                    "isDrone": drone, "category": if drone { "Small Drones" } else { "Cars" },
                    "handlingThreshold": handling, "handlingThresholdOffRoad": 8, "bodyRating": 5,
                    "armorRating": 6, "pilotRating": 2, "sensorRating": 3, "seatCount": 1,
                    "speedInterval": 20, "topSpeed": 160, "acceleration": 9,
                }),
                vec![],
            )
        };
        let sin = |id: &str| {
            item(
                id,
                "gear/gears",
                "Fake SIN",
                json!({}),
                vec![item(
                    &format!("{id}-l"),
                    "gear/gears",
                    "Fake license",
                    json!({}),
                    vec![],
                )],
            )
        };
        all["items"] = json!([
            gun,
            ride("z", "Zebra", true, 1),
            ride("a", "Ape", false, 4),
            sin("one"),
            sin("two"),
            item(
                "vest",
                "armor/armors",
                "Vest",
                json!({"category": "Armor", "defenseRating": 2}),
                vec![item(
                    "wool",
                    "armor/mods",
                    "Fire resistance",
                    json!({}),
                    vec![]
                )]
            ),
            item(
                "coat",
                "armor/armors",
                "Coat",
                json!({"category": "Armor", "defenseRating": 3}),
                vec![]
            ),
        ]);
        let skill = |name: &str, special: Value| {
            json!({"id": name, "name": name, "rating": 3,
            "linked_attribute": "AGI", "group": null, "specializations": special})
        };
        all["skills"] = json!([
            skill(
                "Firearms",
                json!([{"name": "Tasers", "bonus": 2}, {"name": "Rifles", "bonus": 3}])
            ),
            skill("Influence", json!([])),
        ]);
        let person = |name: &str, favors: i32| {
            json!({"id": name, "name": name, "connection": 2,
            "loyalty": 3, "archetype": "Fixer", "notes": "", "favors": favors})
        };
        all["contacts"] = json!([person("SFPD detective", 0), person("Aunt", 2)]);
        all["knowledge_skills"] = json!([
            {"name": "Or'zet", "category": "Language", "rating": 0, "native": true},
            {"name": "Bars", "category": "Knowledge", "rating": 0},
        ]);
        save_character_base_db(&pool, &serde_json::from_value(all).unwrap())
            .await
            .unwrap();
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("vex.json");
        let to = path.to_str().unwrap();
        let notes = export_tabletop_db(&pool, Some(&pool), "a", to, target)
            .await
            .unwrap();
        let file = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        (file, notes.iter().map(ToString::to_string).collect())
    }

    #[tokio::test]
    async fn an_sr6_file_speaks_the_words_of_its_sheet() {
        let (en, notes) = sixth(Target::SixthWorld).await;
        let (de, german) = sixth(Target::SixthGerman).await;
        let gun = |file: &Value| file["longRangeWeapons"][0].clone();
        assert_eq!(gun(&en)["name"], "Popper");
        assert_eq!(
            (&gun(&en)["damage"], &gun(&en)["mode"]),
            (&json!("12S"), &json!("SA/FA"))
        );
        assert_eq!(gun(&en)["attackRating"], "4/11/-/-/-");
        // That sheet takes the first and the last sign, so there are only two.
        assert_eq!(
            (&gun(&de)["damage"], &gun(&de)["mode"]),
            (&json!(["12", "G"]), &json!("HM/AM"))
        );
        // One sheet would give another die for it.
        assert_eq!(gun(&en)["accessories"], json!([]));
        assert!(
            gun(&en)["description"]
                .as_str()
                .unwrap()
                .contains("Smartgun toy")
        );

        let skill = &en["skills"][0];
        assert_eq!(
            (&skill["id"], &skill["attribute"]),
            (&json!("firearms"), &json!("Agility"))
        );
        assert_eq!(
            skill["specializations"][0],
            json!({"name": "Rifles", "expertise": true})
        );
        assert_eq!(de["skills"][0]["attribute"], "Geschicklichkeit");
        let speech = en["skills"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "language");
        assert_eq!(speech.unwrap()["rating"], 4);

        // The sheet stops at an "FP" that isn't in brackets with a number.
        let named = |file: &Value, at: usize| file["contacts"][at]["name"].clone();
        assert_eq!(
            (named(&en, 0), named(&en, 1)),
            (json!("SFPD detective (0 FP)"), json!("Aunt (2 FP)"))
        );
        assert_eq!(named(&de, 1), "Aunt");
        assert_eq!(en["notes"], " ");
        // The other sheet takes the page for the description.
        assert_eq!(de["sins"][0]["quality"], 2);

        // Licenses find their SIN by its name.
        let names: Vec<_> = en["sins"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| &s["name"])
            .collect();
        assert_eq!(names, ["Fake SIN", "Fake SIN 2"]);
        assert_eq!(en["licenses"][1]["sin"], "Fake SIN 2");

        let armors = en["armors"].as_array().unwrap();
        let armor = |name: &str| armors.iter().find(|a| a["name"] == name).unwrap();
        assert_eq!(
            (&armor("Coat")["primary"], &armor("Coat")["isIgnored"]),
            (&json!(true), &json!(false))
        );
        assert_eq!(
            (&armor("Vest")["primary"], &armor("Vest")["isIgnored"]),
            (&json!(false), &json!(true))
        );
        assert!(
            armor("Vest")["accessories"][0]["name"]
                .as_str()
                .unwrap()
                .starts_with("Fire Resistance")
        );

        assert_eq!(
            (
                en["vehicles"][0]["name"].as_str(),
                en["drones"][0]["name"].as_str()
            ),
            (Some("Ape"), Some("Zebra"))
        );
        assert_eq!(
            (
                &en["vehicles"][0]["handlOn"],
                &en["vehicles"][0]["handlOff"]
            ),
            (&json!("4"), &json!("8"))
        );
        assert_eq!(en["vehicles"][0]["speed"], "160");
        // It reads the handling of a drone from the vehicle in its place.
        for at in 0..2 {
            assert_eq!(de["vehicles"][at]["handling"], de["drones"][at]["handling"]);
        }
        assert_eq!(de["drones"][0]["speed"], "160/20");

        let has = |notes: &[String], text: &str| notes.iter().any(|n| n.contains(text));
        assert!(
            has(&german, "Charisma") && has(&german, "drone"),
            "{german:?}"
        );
        assert!(
            !has(&notes, "Charisma") && has(&notes, "Copy the whole text"),
            "{notes:?}"
        );
    }

    #[tokio::test]
    async fn an_sr6_actor_for_foundry_has_what_its_system_adds_up() {
        let (file, notes) = sixth(Target::SixthFoundry).await;
        assert_eq!(file["type"], "Player");
        let system = &file["system"];
        assert_eq!(system["mortype"], "mundane");
        assert_eq!(system["skills"]["firearms"]["expertise"], "rifles");
        let items = file["items"].as_array().unwrap();
        let ids: BTreeSet<_> = items.iter().map(|i| i["_id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), items.len());
        assert!(ids.iter().all(|id| id.len() == 16));
        let one = |name: &str| {
            let found = items.iter().find(|i| i["name"] == name);
            &found.unwrap_or_else(|| panic!("{name} isn't there"))["system"]
        };
        let gun = one("Popper");
        assert_eq!(
            (&gun["type"], &gun["dmg"]),
            (&json!("WEAPON_FIREARMS"), &json!(12))
        );
        assert_eq!(gun["stun"], true);
        assert_eq!(gun["attackRating"], json!([4, 11, 0, 0, 0]));
        assert_eq!(
            (&gun["modes"]["SA"], &gun["modes"]["BF"]),
            (&json!(true), &json!(false))
        );
        // Only what is worn counts for the Defense Rating.
        assert_eq!(one("Coat")["usedForPool"], true);
        assert_eq!(one("Vest")["usedForPool"], false);
        assert_eq!(
            (&one("Ape")["type"], &one("Zebra")["type"]),
            (&json!("VEHICLES"), &json!("DRONES"))
        );
        assert_eq!(
            (&one("Ape")["handlOn"], &one("Ape")["handlOff"]),
            (&json!(4), &json!(8))
        );
        assert_eq!(one("Ape")["tspd"], 160);
        assert_eq!(one("Aunt")["favors"], 2);
        assert_eq!(one("Or'zet")["genesisID"], "language");
        let has = |text: &str| notes.iter().any(|n| n.contains(text));
        assert!(
            has("Import Data") && !has("Copy the whole text"),
            "{notes:?}"
        );
    }

    fn rows<'a>(values: &'a Value, list: &str, field: &str) -> Vec<(&'a str, &'a Value)> {
        let start = format!("repeating_{list}_");
        let all = values.as_object().unwrap().iter();
        let all = all.filter_map(|(k, v)| {
            let row = k
                .strip_prefix(&start)?
                .strip_suffix(field)?
                .strip_suffix('_')?;
            (!row.contains('_')).then_some((row, v))
        });
        all.collect()
    }

    /// The system for FoundryVTT works out its own numbers from the file: they have to be ours.
    #[tokio::test]
    #[ignore = "needs vendor/, game_data.db and Node"]
    async fn the_sr6_system_of_foundry_works_out_the_same() {
        let (game, everyone) = crate::commands::sr6_walk::everyone().await;
        let folder = tempfile::tempdir().unwrap();
        let mut all = vec![];
        let mut everyone = everyone;
        everyone.push(knows_everything(&game, everyone[0].clone()).await);
        for base in &everyone {
            let pool = setup_test_db().await;
            create_campaign_db(&pool, "c1", "Campaign", "SR6")
                .await
                .unwrap();
            let mut base = base.clone();
            (base.id, base.campaign_id) = ("a".to_string(), "c1".to_string());
            crate::commands::character::add_character_db(&pool, &base, &[])
                .await
                .unwrap();
            // Hurt, with Edge spent, and a cyberdeck with Attack and Sleaze changed over.
            let plain = with_pools(get_character_db(&pool, "a").await.unwrap(), Some(&game));
            let plain = plain.await.unwrap();
            let mut state = plain.condition.clone();
            (state.physical, state.stun, state.edge_spent) = (2, 1, 1);
            let persona = plain.sr6.as_ref().and_then(|s| s.matrix.persona.as_ref());
            if persona.is_some_and(|p| p.attributes[0].base > 0 && p.attributes[1].base > 0) {
                state.sr6_matrix.order = vec![1, 0, 2, 3];
            }
            crate::commands::ledger::record_condition_db(&pool, "a", &state)
                .await
                .unwrap();
            let to = folder.path().join(format!("{}.json", base.name));
            let path = to.to_str().unwrap();
            export_tabletop_db(&pool, Some(&game), "a", path, Target::SixthFoundry)
                .await
                .unwrap();
            let c = get_character_db(&pool, "a").await.unwrap();
            all.push((to, with_pools(c, Some(&game)).await.unwrap()));
        }
        let files: Vec<_> = all.iter().map(|(file, _)| file.clone()).collect();
        let system = root().join("vendor/vtt/foundry-shadowrun6-eden");
        let seen = judge("eden.mjs", &[system.to_str().unwrap()], &files);
        let mut wrong = vec![];
        for (file, c) in &all {
            let found = compare_eden(&seen[file.to_str().unwrap()], c);
            wrong.extend(found.iter().map(|w| format!("{}: {w}", c.base.name)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Every skill with each of its specializations, wounds, and notes that look like HTML.
    async fn knows_everything(
        game: &SqlitePool,
        base: personafix_core::model::character::CharacterBase,
    ) -> personafix_core::model::character::CharacterBase {
        let known: Vec<(String,)> = sqlx::query_as(
            "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = 'skills/skills'",
        )
        .fetch_all(game)
        .await
        .unwrap();
        let skills = known.iter().map(|(data,)| {
            let data: Value = serde_json::from_str(data).unwrap();
            let all = data["specializations"].as_array().unwrap();
            let all: Vec<_> = all.iter().map(|s| json!({"name": s, "bonus": 2})).collect();
            json!({"id": data["name"], "name": data["name"], "rating": 3,
                "linked_attribute": data["attribute"], "specializations": all})
        });
        let skills: Vec<_> = skills.collect();
        let mut all = serde_json::to_value(base).unwrap();
        all["skills"] = json!(skills);
        all["name"] = json!("Knows everything");
        all["notes"] = json!("First <b>line</b> & more\nSecond line");
        serde_json::from_value(all).unwrap()
    }

    fn compare_eden(seen: &Value, c: &ComputedCharacter) -> Vec<String> {
        let name = &c.base.name;
        let (a, sr6) = (&c.computed_attributes, c.sr6.as_ref().unwrap());
        let problems = seen["problems"].as_array().unwrap();
        let mut wrong: Vec<_> = problems.iter().map(Value::to_string).collect();
        let mut same = |what: &str, there: &Value, ours: i32| {
            if there.as_f64() != Some(f64::from(ours)) {
                wrong.push(format!("{what}: {there} instead of {ours}"));
            }
        };
        let magic = sr6.magic.as_ref();
        let resonance = sr6.matrix.resonance.as_ref();
        for (id, ours) in [
            ("bod", i32::from(a.body)),
            ("agi", i32::from(a.agility)),
            ("rea", i32::from(a.reaction)),
            ("str", i32::from(a.strength)),
            ("wil", i32::from(a.willpower)),
            ("log", i32::from(a.logic)),
            ("int", i32::from(a.intuition)),
            ("cha", i32::from(a.charisma)),
            ("mag", magic.map_or(0, |m| m.magic)),
            ("res", resonance.map_or(0, |r| r.resonance)),
        ] {
            same(id, &seen["attributes"][id], ours);
        }
        let essence = seen["essence"].as_f64().unwrap() * 100.0;
        same("Essence", &json!(essence.round()), a.essence);
        for pool in c.pools.skills.iter().filter(|p| !p.knowledge) {
            // There it has dice only for its specializations.
            if pool.name == "Exotic Weapons" {
                continue;
            }
            let there = &seen["skills"][pool.name.to_lowercase().replace(' ', "_")];
            same(&pool.name, &there[0], pool.pool.unwrap_or(0).max(0));
            for s in &pool.specializations {
                let at = if s.bonus > 2 { 2 } else { 1 };
                let more = if s.bonus > 2 { 3 } else { 2 };
                same(&s.name, &there[at], pool.pool.unwrap_or(0) + more);
            }
        }
        same(
            "Physical",
            &seen["monitors"][0],
            i32::from(c.physical_condition_monitor),
        );
        same(
            "Stun",
            &seen["monitors"][1],
            i32::from(c.stun_condition_monitor),
        );
        same("Initiative", &seen["initiative"]["physical"], c.initiative);
        same(
            "Initiative Dice",
            &seen["initiativeDice"],
            i32::from(c.initiative_dice),
        );
        same(
            "Defense Rating",
            &seen["defenseRating"]["physical"],
            sr6.defense_rating,
        );
        same(
            "Unarmed",
            &seen["attackRating"]["physical"],
            sr6.unarmed_attack_rating,
        );
        if let Some(m) = magic {
            m.attack_rating
                .inspect(|r| same("Magic Attack Rating", &seen["attackRating"]["astral"], *r));
            m.drain
                .inspect(|d| same("Drain", &seen["defense"]["drain"], *d));
        }
        if let Some(r) = resonance {
            same("Fading", &seen["defense"]["fading"], r.form_fading);
        }
        let state = &c.condition;
        same("Physical damage", &seen["damage"][0], state.physical as i32);
        same("Stun damage", &seen["damage"][1], state.stun as i32);
        same("Edge", &seen["edge"][0], i32::from(a.edge));
        same(
            "Edge left",
            &seen["edge"][1],
            i32::from(a.edge) - state.edge_spent as i32,
        );
        same("Nuyen", &seen["nuyen"], c.nuyen as i32);
        same("Karma", &seen["karma"][1], c.total_karma_earned);
        if let Some(r) = sr6.social_rating {
            same("Social Attack Rating", &seen["attackRating"]["social"], r);
            same("Social Defense Rating", &seen["defenseRating"]["social"], r);
        }
        if let Some(astral) = magic.and_then(|m| m.astral.as_ref()) {
            let there = &seen["defenseRating"]["astral"];
            same("Astral Defense Rating", there, astral.defense_rating);
        }
        if let Some(p) = &sr6.matrix.persona {
            for (at, ours) in ["a", "s", "d", "f"].iter().zip(&p.attributes) {
                same(&format!("persona {at}"), &seen["persona"][at], ours.value);
            }
            same(
                "Matrix Attack Rating",
                &seen["attackRating"]["matrix"],
                p.attack_rating,
            );
            same(
                "Matrix Defense Rating",
                &seen["defenseRating"]["matrix"],
                p.defense_rating,
            );
        }
        for (test, list, id) in [
            ("Defense", "defense", "physical"),
            ("Resist damage", "defense", "damage_physical"),
            ("Toxin resistance", "defense", "toxin"),
            ("Composure", "derived", "composure"),
            ("Judge intentions", "derived", "judge_intentions"),
            ("Memory", "derived", "memory"),
            ("Lift and carry", "derived", "lift_carry"),
        ] {
            let ours = c.pools.tests.iter().find(|t| t.name == test);
            same(
                test,
                &seen[list][id],
                ours.unwrap_or_else(|| panic!("{test}")).value,
            );
        }
        let html = |t: &str| t.contains("<b>") || t.contains("& ");
        assert!(
            !html(seen["notes"].as_str().unwrap()),
            "{name}: {}",
            seen["notes"]
        );
        let items = seen["items"].as_array().unwrap();
        let gun = |i: &&Value| i["kind"].as_str().unwrap().starts_with("WEAPON");
        let guns: Vec<_> = items.iter().filter(gun).collect();
        assert_eq!(guns.len(), sr6.weapons.len(), "{name}");
        let count = |kind: &str| items.iter().filter(|i| i["type"] == kind).count();
        let magic_things = magic.map_or((0, 0, 0), |m| {
            (m.spells.len(), m.rituals.len(), m.powers.len())
        });
        let there = (count("spell"), count("ritual"), count("adeptpower"));
        assert_eq!(there, magic_things, "{name}");
        assert_eq!(count("contact"), c.base.contacts.len(), "{name}");
        assert_eq!(count("quality"), c.base.qualities.len(), "{name}");
        assert_eq!(count("skill"), c.base.knowledge_skills.len(), "{name}");
        for (there, w) in guns.iter().zip(&sr6.weapons) {
            assert_eq!(there["name"], w.name, "{name}");
            same(&w.name, &there["pool"], w.pool.unwrap_or(0));
            for (n, ours) in w.attack_ratings.iter().enumerate() {
                same(
                    &format!("{} at {n}", w.name),
                    &there["ratings"][n],
                    ours.unwrap_or(-1),
                );
            }
            let start: String = w.damage.chars().take_while(char::is_ascii_digit).collect();
            let boxes = start.parse().unwrap_or(0);
            same(&format!("{} damage", w.name), &there["damage"][0], boxes);
            let stun = w.damage[start.len()..].starts_with('S');
            assert_eq!(there["damage"][1], stun, "{name}: {}", w.name);
        }
        // Nothing that is owned is lost without a word.
        let shown = |n: &str| {
            let has = |i: &Value| {
                [&i["name"], &i["text"]]
                    .iter()
                    .any(|t| t.as_str().unwrap().contains(n))
            };
            items.iter().any(has) || seen.to_string().contains(n)
        };
        let own = c.base.items.iter().filter(|i| i.kind != "mentors/mentors");
        let own = own
            .filter(|i| !["traditions/traditions", "streams/streams"].contains(&i.kind.as_str()));
        let lost = own.filter(|i| !shown(&i.name) && (i.choice.is_empty() || !shown(&i.choice)));
        let missing: BTreeSet<_> = lost.map(|i| format!("{} {}", i.kind, i.name)).collect();
        wrong.extend(missing.iter().map(|m| format!("lost: {m}")));
        // And nothing is there twice.
        let ware = c.base.items.iter().filter(|i| i.is_ware());
        let mut ware: Vec<_> = ware.map(|i| i.title()).collect();
        ware.sort();
        ware.dedup();
        for title in ware {
            let starts = |n: &str| n == title || n.starts_with(&format!("{title} "));
            let own = c.base.items.iter().filter(|i| starts(&i.title())).count();
            let guns = sr6.weapons.iter().filter(|w| starts(&w.name)).count();
            let there = |i: &&Value| i["type"] == "gear" && starts(i["name"].as_str().unwrap());
            let there = items.iter().filter(there).count();
            if there > own + guns {
                wrong.push(format!("{title}: {there} times instead of {own}"));
            }
        }
        wrong
    }

    #[tokio::test]
    #[ignore = "needs vendor/, game_data.db and Node"]
    async fn the_sheets_for_sr6_take_one_of_each_kind() {
        let (game, everyone) = crate::commands::sr6_walk::everyone().await;
        let folder = tempfile::tempdir().unwrap();
        for (sheet, target) in [("a6", Target::SixthWorld), ("b6", Target::SixthGerman)] {
            let mut all = vec![];
            for base in &everyone {
                let pool = setup_test_db().await;
                create_campaign_db(&pool, "c1", "Campaign", "SR6")
                    .await
                    .unwrap();
                let mut base = base.clone();
                (base.id, base.campaign_id) = ("a".to_string(), "c1".to_string());
                crate::commands::character::add_character_db(&pool, &base, &[])
                    .await
                    .unwrap();
                let to = folder.path().join(format!("{sheet} {}.json", base.name));
                let path = to.to_str().unwrap();
                let notes = export_tabletop_db(&pool, Some(&game), "a", path, target)
                    .await
                    .unwrap();
                let notes: Vec<_> = notes.iter().map(ToString::to_string).collect();
                let c = get_character_db(&pool, "a").await.unwrap();
                all.push((to, with_pools(c, Some(&game)).await.unwrap(), notes));
            }
            let files: Vec<_> = all.iter().map(|(file, ..)| file.clone()).collect();
            let page = format!("vendor/vtt/r20/{sheet}.html");
            let seen = judge("roll20.mjs", &[sheet, &page], &files);
            for (file, c, notes) in &all {
                let seen = &seen[file.to_str().unwrap()];
                assert_eq!(seen["problems"], json!([]), "{sheet} {}", c.base.name);
                compare_sixth(sheet, seen, c, notes);
            }
        }
    }

    fn values_of(values: &Value) -> Vec<String> {
        let all = values.as_object().unwrap().values();
        all.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
            .collect()
    }

    fn is_noted(notes: &[String], weapon: &str) -> bool {
        let mut pools = notes.iter().filter(|n| n.contains("other dice pools"));
        pools.any(|n| n.contains(weapon))
    }

    fn compare_sixth(sheet: &str, seen: &Value, c: &ComputedCharacter, notes: &[String]) {
        let v = &seen["values"];
        let what = format!("{sheet} {}", c.base.name);
        let a = &c.computed_attributes;
        let english = sheet == "a6";
        for (name, now) in [
            ("body", a.body),
            ("agility", a.agility),
            ("reaction", a.reaction),
            ("strength", a.strength),
            ("willpower", a.willpower),
            ("logic", a.logic),
            ("intuition", a.intuition),
            ("charisma", a.charisma),
        ] {
            let mut there = number(&v[format!("{name}_base")]);
            if !english {
                there += number(&v[format!("{name}_modifier")]);
            }
            assert_eq!(there, f64::from(now), "{what}: {name}");
        }
        let sr6 = c.sr6.as_ref().unwrap();
        for pool in c
            .pools
            .skills
            .iter()
            .filter(|p| !p.knowledge && p.rating > 0)
        {
            let there = if english {
                let names = rows(v, "skills", "name");
                let row = names.iter().find(|(_, n)| **n == *pool.name);
                let (row, _) = row.unwrap_or_else(|| panic!("{what}: {}", pool.name));
                number(&v[format!("repeating_skills_{row}_rating")])
            } else {
                let id = match pool.name.as_str() {
                    "Close Combat" => "melee".to_string(),
                    "Tasking" => "task".to_string(),
                    name => name.to_lowercase().replace(' ', "_"),
                };
                number(&v[format!("skill_{id}_total")])
            };
            let attribute = match pool.attribute.as_str() {
                "AGI" => a.agility,
                "REA" => a.reaction,
                "LOG" => a.logic,
                "INT" => a.intuition,
                "CHA" => a.charisma,
                "MAG" => sr6.magic.as_ref().map_or(0, |m| m.magic) as u8,
                "RES" => sr6.matrix.resonance.as_ref().map_or(0, |r| r.resonance) as u8,
                other => panic!("{other}"),
            };
            if let Some(dice) = pool.pool {
                let ours = f64::from(dice);
                // One adds them up when it rolls; the other shows the sum, or has a note.
                if english {
                    assert_eq!(there + f64::from(attribute), ours, "{what}: {}", pool.name);
                } else {
                    let about = |start: &str| {
                        let mut found = notes.iter().filter(|n| n.starts_with(start));
                        found.any(|n| n.contains(&pool.name))
                    };
                    let unskilled = about("The sheet takes these skills for unskilled");
                    let agility = about("The sheet enters Agility for");
                    assert!(
                        there == ours || unskilled || agility,
                        "{what}: {} {there} {ours}",
                        pool.name
                    );
                    assert!(!(unskilled && there == ours), "{what}: {}", pool.name);
                }
            }
        }
        let magic = sr6.magic.as_ref();
        let count = |kind: &str| c.base.items.iter().filter(|i| i.kind == kind).count();
        let guns = |list: &str, field: &str| rows(v, list, field).len();
        let drones = c
            .base
            .items
            .iter()
            .filter(|i| i.data["isDrone"] == true)
            .count();
        assert!(drones <= sr6.vehicles.len());
        let spells = magic.map_or(0, |m| m.spells.len());
        let powers = magic.map_or(0, |m| m.powers.len());
        if english {
            assert_eq!(
                guns("range", "name") + guns("melee", "name"),
                sr6.weapons.len(),
                "{what}"
            );
            assert_eq!(guns("vehicle", "name"), sr6.vehicles.len(), "{what}");
            assert_eq!(guns("spell", "name"), spells, "{what}");
            assert_eq!(
                guns("ritual", "name"),
                magic.map_or(0, |m| m.rituals.len()),
                "{what}"
            );
            assert_eq!(guns("powers", "name"), powers, "{what}");
            assert_eq!(
                guns("metamagic", "name"),
                count("metamagic/metamagics"),
                "{what}"
            );
            assert_eq!(guns("echoes", "name"), count("echoes/echoes"), "{what}");
            let forms = sr6.matrix.resonance.as_ref().map_or(0, |r| r.forms.len());
            assert_eq!(guns("forms", "name"), forms, "{what}");
            let taken = rows(v, "augmentations", "essence_cost");
            let taken: f64 = taken.iter().map(|(_, e)| number(e)).sum();
            let paid = personafix_core::engine::sr6_gear::essence::lost(&c.base);
            assert_eq!((taken * 100.0).round() as i32, paid, "{what}: Essence");
            assert_eq!(guns("quality", "name"), c.base.qualities.len(), "{what}");
            assert_eq!(guns("armor", "name"), count("armor/armors"), "{what}");
            assert_eq!(guns("contacts", "name"), c.base.contacts.len(), "{what}");
            let ware = c.base.items.iter().filter(|i| i.is_ware()).count();
            assert_eq!(guns("augmentations", "name"), ware, "{what}");
            // The sheet works them out by itself.
            for w in &sr6.weapons {
                let list = if w.way == "Melee" { "melee" } else { "range" };
                let names = rows(v, list, "name");
                let same = names
                    .iter()
                    .filter(|(_, n)| **n == *w.name)
                    .any(|(row, _)| {
                        let at = |field: &str| &v[format!("repeating_{list}_{row}_{field}")];
                        let pool = f64::from(w.pool.unwrap_or(0));
                        let first = w.attack_ratings[0].map_or("-".to_string(), |r| r.to_string());
                        *at("damage") == *w.damage
                            && *at("close") == *first
                            && (number(at("dicepool")) == pool || is_noted(notes, &w.name))
                    });
                assert!(same, "{what}: {} {:?} {}", w.name, w.pool, w.damage);
            }
        } else {
            let guns = guns("rangeweapons", "range_name") + guns("meleeweapons", "melee_name");
            assert_eq!(guns, sr6.weapons.len(), "{what}");
            assert_eq!(
                rows(v, "vehicle", "vehicle_name").len(),
                sr6.vehicles.len(),
                "{what}"
            );
            assert_eq!(rows(v, "spells", "spell_name").len(), spells, "{what}");
            assert_eq!(
                rows(v, "adeptpowers", "adept_power_name").len(),
                powers,
                "{what}"
            );
            for w in &sr6.weapons {
                let (list, start) = if w.way == "Melee" {
                    ("melee", "melee")
                } else {
                    ("range", "range")
                };
                let section = format!("{list}weapons");
                let names = rows(v, &section, &format!("{start}_name"));
                let same = names
                    .iter()
                    .filter(|(_, n)| **n == *w.name)
                    .any(|(row, _)| {
                        let pool = &v[format!("repeating_{section}_{row}_{start}_attack_pool")];
                        number(pool) == f64::from(w.pool.unwrap_or(0).max(0))
                            || w.pool.is_none_or(|p| p < 1)
                    });
                assert!(same, "{what}: {} {:?}", w.name, w.pool);
            }
        }
        // Nothing that is owned is lost without a word. Notes name the kinds that aren't in the
        // file at all; a SIN goes by the name on it.
        let mut noted = vec![
            "traditions/traditions",
            "mentors/mentors",
            "streams/streams",
        ];
        if !english {
            noted.extend([
                "metamagic/metamagics",
                "echoes/echoes",
                "martialarts/martialarts",
                "martialarts/techniques",
            ]);
        }
        let all = values_of(v);
        let shown = |name: &str| all.iter().any(|v| v.contains(name));
        let own = c.base.items.iter();
        let own = own.filter(|i| !noted.contains(&i.kind.as_str()));
        let lost = own.filter(|i| !shown(&i.name) && (i.choice.is_empty() || !shown(&i.choice)));
        let missing: BTreeSet<_> = lost.map(|i| format!("{} {}", i.kind, i.name)).collect();
        assert!(missing.is_empty(), "{what}: {missing:#?}");
        let rating = v["defense_rating"].as_f64().unwrap_or(f64::from(a.body));
        let noted = notes.iter().any(|n| n.contains("Defense Rating"));
        let ours = sr6.defense_rating;
        assert_eq!(rating != f64::from(ours), noted, "{what}: {rating} {ours}");
    }
}
