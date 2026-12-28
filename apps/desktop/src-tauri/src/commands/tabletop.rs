//! Files for virtual tabletops.

use personafix_core::model::{items::OwnedItem, said::Said};
use personafix_import_export::tabletop;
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
) -> Result<Vec<Said>, AppError> {
    let character = with_pools(get_character_db(pool, id).await?, game).await?;
    let mut unloaded = get_character_db(pool, id).await?;
    for item in &mut unloaded.base.items {
        empty(item);
    }
    let unloaded = with_pools(unloaded, game).await?.arms.weapons;
    let extras = load_extras_db(pool, id).await?;
    let made = tabletop::file(&character, &unloaded, &extras).map_err(AppError::validation)?;
    tokio::fs::write(path, made.text).await?;
    Ok(made.notes)
}

#[tauri::command]
pub async fn export_tabletop(
    character_id: String,
    out_path: String,
    state: State<'_, AppState>,
) -> Result<Vec<Said>, AppError> {
    let pool = get_pool(&state).await?;
    let base = get_character_base_db(&pool, &character_id).await?;
    let game = game_of(&state, base.edition, base.build.as_ref()).await?;
    export_tabletop_db(&pool, game.as_ref(), &character_id, &out_path).await
}

#[cfg(test)]
mod tests {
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
        let notes = export_tabletop_db(&pool, Some(&game), "a", path.to_str().unwrap()).await?;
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
        assert!(refused.to_string().contains("SR5"), "{refused}");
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
        let refused = export_tabletop_db(&pool, None, "a", path.to_str().unwrap()).await;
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
            export_tabletop_db(&pool, Some(&game), &id, to.to_str().unwrap())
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
}
