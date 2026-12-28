//! Files for virtual tabletops.

use personafix_core::engine::two_forms;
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
    let mut character = with_pools(get_character_db(pool, id).await?, game).await?;
    character.arms.weapons = two_forms::every_weapon(&character);
    let mut unloaded = get_character_db(pool, id).await?;
    for item in &mut unloaded.base.items {
        empty(item);
    }
    let unloaded = two_forms::every_weapon(&with_pools(unloaded, game).await?);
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

    use personafix_core::engine::arms::WeaponStats;
    use personafix_core::engine::{armor, magic, resonance, sheet};
    use personafix_core::model::attributes::{Metatype, RacialLimits};
    use personafix_core::model::character::{CharacterBase, ComputedCharacter};
    use personafix_core::model::edition::Edition;
    use personafix_core::model::{condition::Condition, magic::MagicTradition};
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
        let (file, notes) = written(edition, data, Target::Sr5).await?;
        let file: Value = serde_json::from_str(&file).unwrap();
        Ok((file["characters"]["character"].clone(), notes))
    }

    fn human_of_sr6() -> RacialLimits {
        serde_json::from_value(json!({
            "metatype": "Human", "edition": "SR6", "body": [1, 6], "agility": [1, 6],
            "reaction": [1, 6], "strength": [1, 6], "willpower": [1, 6], "logic": [1, 6],
            "intuition": [1, 6], "charisma": [1, 6], "edge": [1, 5],
        }))
        .unwrap()
    }

    async fn written(
        edition: Edition,
        data: Value,
        target: Target,
    ) -> Result<(String, Vec<String>), AppError> {
        let (pool, game) = (setup_test_db().await, setup_game_data_db().await);
        if edition == Edition::SR6 {
            // Dice pools need a skill at least.
            sqlx::query(
                "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
                 VALUES ('SR6', 'skills/skills', 's', 'Firearms', '', '', '', ?)",
            )
            .bind(json!({"name": "Firearms", "attribute": "AGI", "untrained": true}).to_string())
            .execute(&game)
            .await
            .unwrap();
        }
        create_campaign_db(&pool, "c", "Campaign", &edition.to_string())
            .await
            .unwrap();
        let limits = (edition == Edition::SR6).then(human_of_sr6);
        create_character_db(
            &pool,
            "a",
            "c",
            &edition,
            "Vex",
            &Metatype::Human,
            limits.as_ref(),
        )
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
            export_tabletop_db(&pool, Some(&game), "a", path.to_str().unwrap(), target).await?;
        let file = std::fs::read_to_string(path).unwrap();
        Ok((file, notes.iter().map(|n| n.to_string()).collect()))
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

    /// Whatever the module would get wrong has to be right in the file, or in the notes.
    /// The importers put texts into pages as they are, and a character may be someone else's.
    #[tokio::test]
    async fn no_text_becomes_part_of_a_page() {
        const BAD: &str = "<img src=x onerror=alert(1)></p><script>";
        let item = |id: &str, kind: &str, data: Value, children: Value| {
            json!({"id": id, "kind": kind, "catalog_id": "", "name": format!("{id} {BAD}"),
                "rating": 2, "quantity": 1.0, "choice": BAD, "equipped": true, "data": data,
                "children": children})
        };
        let page = json!({"category": BAD, "source": BAD, "page": BAD, "cost": "1"});
        let licence = item("licence", "gear/gears", page.clone(), json!([]));
        let sin = json!({"category": "ID/Credsticks", "source": BAD, "page": BAD});
        for (edition, target) in [
            (Edition::SR4, Target::Sr4),
            (Edition::SR5, Target::Sr5),
            (Edition::SR6, Target::SixthFoundry),
            (Edition::SR6, Target::SixthWorld),
            (Edition::SR6, Target::SixthGerman),
        ] {
            let mut fake = item("fake", "gear/gears", sin.clone(), json!([licence.clone()]));
            fake["name"] = json!("Fake SIN");
            // What a file only gets once the rest of a thing is written.
            let mut arm = item("arm", "cyberware/cyberwares", page.clone(), json!([]));
            arm["grade"] = json!({"name": BAD, "cost": 1.0, "essence": 1.0});
            let skill = |name: &str, exotic: bool| {
                json!({"id": name, "name": name, "linked_attribute": "AGI", "group": null,
                    "rating": 2, "exotic": exotic,
                    "specializations": [{"name": BAD, "bonus": 2}]})
            };
            let (file, _) = written(
                edition,
                json!({
                    "name": BAD,
                    "notes": BAD,
                    "contacts": [{"id": "c", "name": BAD, "archetype": BAD, "connection": 1,
                        "loyalty": 1, "notes": BAD}],
                    "qualities": [{"id": "q", "name": BAD, "quality_type": "Positive",
                        "cost": 1, "source": BAD, "page": BAD, "choice": BAD,
                        "incompatible_with": [], "improvements": []}],
                    "skills": [skill("Pistols", false), skill("Firearms", false),
                        skill("Exotic Ranged Weapon", true), skill("Exotic Weapons", true)],
                    "items": [
                        fake,
                        arm,
                        item("thing", "gear/gears", page.clone(), json!([licence.clone()])),
                        item("home", "lifestyles/lifestyles", page.clone(), json!([licence.clone()])),
                        item("coat", "armor/armors", page.clone(), json!([licence.clone()])),
                        item("gun", "weapons/weapons", page.clone(), json!([])),
                    ],
                }),
                target,
            )
            .await
            .unwrap();
            // As it reads once the XML is taken apart.
            let texts = match target {
                Target::Sr4 => {
                    let file = file.split('<').filter_map(|p| p.split_once('>'));
                    let texts: String = file.map(|(_, text)| text).collect();
                    texts.replace("&lt;", "<").replace("&gt;", ">")
                }
                _ => file.replace("<p>", "").replace("</p>", ""),
            };
            assert!(texts.contains("onerror"), "{target:?}: nothing to see");
            for tag in ["<img", "<script", "</p>"] {
                assert!(!texts.contains(tag), "{target:?}: {tag} in {texts}");
            }
        }
    }

    #[tokio::test]
    async fn an_sr4_file_has_what_the_module_reads() {
        let item = |id: &str, kind: &str, name: &str, data: Value, children: Value| {
            json!({"id": id, "kind": kind, "catalog_id": "", "name": name, "rating": 2,
                "quantity": 1.0, "choice": "", "equipped": true, "data": data,
                "children": children})
        };
        let bang = json!({"type": "Ranged", "category": "Gear", "damage": "9P", "ap": "-2",
            "useskill": "Pistols", "mode": "SS", "ammo": "0", "rc": "0", "cost": "1"});
        let coat =
            json!({"b": "9", "i": "4", "armorcapacity": "8", "cost": "10", "category": "Coats"});
        let zap = json!({"category": "Ammunition", "cost": "2",
            "weaponbonus": {"damagereplace": "7S(e)", "apreplace": "-half", "pool": "1"}});
        let plate = json!({"b": "+1", "i": "+2", "armorcapacity": "[1]", "cost": "1"});
        let ape = json!({"category": "Cars", "handling": "1", "accel": "10/20", "speed": "100",
            "body": "9", "armor": "3", "pilot": "1", "sensor": "1", "cost": "100", "avail": "0"});
        let gun = json!({"type": "Ranged", "category": "Light Pistols", "damage": "3P", "ap": "-1",
            "mode": "SA", "ammo": "9(c)", "rc": "0", "cost": "1"});
        let skill = |name: &str, rating: u8| {
            json!({"id": name, "name": name, "rating": rating, "linked_attribute": "AGI",
                "group": null, "specializations": []})
        };
        let (file, notes) = written(
            Edition::SR4,
            json!({
                "notes": "Owes <everybody> & more",
                "skills": [skill("Pistols", 4), skill("Juggling", 2)],
                "items": [
                    item("bang", "weapons/weapons", "Banger", bang, json!([])),
                    item("zap", "gear/gears", "Ammo: Zap", zap, json!([])),
                    item("coat", "armor/armors", "Coat", coat, json!([
                        item("plate", "armor/mods", "Plate", plate, json!([])),
                    ])),
                    item("ape", "vehicles/vehicles", "Ape", ape, json!([
                        item("popper", "weapons/weapons", "Popper", gun, json!([])),
                    ])),
                ],
            }),
            Target::Sr4,
        )
        .await
        .unwrap();
        let has = |part: &str| assert!(file.contains(part), "no {part} in {file}");
        // The words of the innermost thing with this name.
        let of = |tag: &str, name: &str, field: &str| -> String {
            let at = file
                .find(&format!("<name>{name}</name>"))
                .unwrap_or_else(|| panic!("{name}"));
            let from = file[..at].rfind(&format!("<{tag}>")).unwrap();
            let one = &file[from..from + file[from..].find(&format!("</{tag}>")).unwrap()];
            let (_, rest) = one.rsplit_once(&format!("<{field}>")).unwrap();
            rest.split('<').next().unwrap().to_string()
        };
        has("Owes &lt; everybody&gt; &amp; more");
        // It knows the skill only by the category, and "Gear" has none.
        assert_eq!(of("weapon", "Banger", "category"), "Light Pistols");
        // With all that is fitted to it, which adds nothing a second time.
        assert_eq!(
            (of("armor", "Coat", "b"), of("armor", "Coat", "i")),
            ("10".into(), "6".into())
        );
        assert_eq!(of("armormod", "Plate", "b"), "0");
        // So much armor that nobody could move. The system takes that off itself.
        assert_eq!(of("attribute", "AGI", "base"), "1");
        // It would drop a skill it doesn't know, and has no weapons for vehicles.
        assert_eq!(of("skill", "Juggling", "knowledge"), "True");
        has("<name>Popper (3P, -1, SA)</name>");
        let said = |text: &str| assert!(notes.iter().any(|n| n.contains(text)), "{notes:?}");
        said("sr4-chummer-import");
        said("among the knowledge skills: Juggling");
        // Not as damage that comes on top of the weapon's.
        has("<damagereplace>7S(e)</damagereplace>");
        assert!(!file.contains("weaponbonusdamage"), "{file}");
        said("Dice of ammunition aren't in the file: Ammo: Zap");
        said("Armor arrives taken off");
        said("Weapons of vehicles");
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
        let limits = human_of_sr6();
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

    /// The module for FoundryVTT and the system it is for take Chummer's own characters.
    #[tokio::test]
    #[ignore = "needs vendor/, game_data.db and Node"]
    async fn the_sr4_module_takes_the_characters_of_chummer() {
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(root().join("game_data.db"))
            .read_only(true);
        let game = SqlitePool::connect_with(options).await.unwrap();
        let folder = tempfile::tempdir().unwrap();
        let mut saves = vec![];
        let mut folders = vec![root().join("vendor/ChummerGenSR4/bin/saves")];
        while let Some(at) = folders.pop() {
            for entry in std::fs::read_dir(at).unwrap() {
                let path = entry.unwrap().path();
                match path.extension() {
                    _ if path.is_dir() => folders.push(path),
                    Some(e) if e == "chum" => saves.push(path),
                    _ => {}
                }
            }
        }
        saves.sort();
        // The examples have some of everything; of the many others each eighth.
        let examples = |p: &Path| p.to_str().unwrap().contains("examples");
        let picked = saves.iter().enumerate();
        let picked = picked.filter(|(n, p)| n % 8 == 0 || examples(p));
        let mut all = vec![];
        let mut others = vec![];
        for (_, from) in picked {
            let pool = setup_test_db().await;
            create_campaign_db(&pool, "c1", "Campaign", "SR4")
                .await
                .unwrap();
            let id = import_chummer_character_db(&pool, &game, "c1", from.to_str().unwrap())
                .await
                .unwrap();
            let hurt = Condition {
                physical: 2,
                stun: 1,
                edge_spent: 1,
                ..Default::default()
            };
            crate::commands::ledger::record_condition_db(&pool, &id, &hurt)
                .await
                .unwrap();
            let base = get_character_base_db(&pool, &id).await.unwrap();
            let mut variants = vec![base.clone()];
            // Its author made no mystic adepts, and nobody who knows everything.
            if base.magic_tradition == Some(MagicTradition::Adept) && others.is_empty() {
                others = vec![mystic(&base), knows_all_of_sr4(&game, &base).await];
                variants.append(&mut others.clone());
            }
            for base in variants {
                save_character_base_db(&pool, &base).await.unwrap();
                let to = folder.path().join(format!("{}.xml", all.len()));
                let path = to.to_str().unwrap();
                let notes = export_tabletop_db(&pool, Some(&game), &id, path, Target::Sr4)
                    .await
                    .unwrap();
                let notes: Vec<_> = notes.iter().map(ToString::to_string).collect();
                let character = get_character_db(&pool, &id).await.unwrap();
                let mut empty_guns = get_character_db(&pool, &id).await.unwrap();
                empty_guns.base.items.iter_mut().for_each(empty);
                let empty_guns = with_pools(empty_guns, Some(&game)).await.unwrap();
                all.push((
                    to,
                    with_pools(character, Some(&game)).await.unwrap(),
                    empty_guns.arms.weapons,
                    notes,
                ));
            }
        }
        assert_eq!(others.len(), 2);
        assert!(all.len() > 40, "{}", all.len());
        let files: Vec<_> = all.iter().map(|(file, ..)| file.clone()).collect();
        let module = root().join("vendor/vtt/fvtt-sr4-chummer-import");
        let system = root().join("vendor/vtt/Shadowrun4-FoundryVTT");
        let folders = [module.to_str().unwrap(), system.to_str().unwrap()];
        let seen = judge("sr4.mjs", &folders, &files);
        let mut wrong = vec![];
        for (file, c, guns, notes) in &all {
            let found = compare_sr4(&seen[file.to_str().unwrap()], c, guns, notes);
            wrong.extend(found.iter().map(|w| format!("{}: {w}", c.base.name)));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    fn mystic(adept: &CharacterBase) -> CharacterBase {
        let mut all = adept.clone();
        all.name = "Mystic".to_string();
        all.magic_tradition = Some(MagicTradition::MysticAdept);
        all.attributes.magic = Some(5);
        all
    }

    /// Two exotic skills of a kind too, of which the system has room for one.
    async fn knows_all_of_sr4(game: &SqlitePool, base: &CharacterBase) -> CharacterBase {
        let known: Vec<(String,)> = sqlx::query_as(
            "SELECT data_json FROM catalog WHERE edition = 'SR4' AND kind = 'skills/skills'",
        )
        .fetch_all(game)
        .await
        .unwrap();
        let mut skills = vec![];
        for (data,) in known {
            let data: Value = serde_json::from_str(&data).unwrap();
            let exotic = data["name"].as_str().unwrap().starts_with("Exotic");
            for (n, what) in ["Whip & <3", "Net & more"].iter().enumerate() {
                if n == 1 && !exotic {
                    continue;
                }
                let spec = json!([{"name": what, "bonus": 2}]);
                skills.push(
                    json!({"id": format!("{}{n}", data["name"]), "name": data["name"],
                    "rating": 3 + n, "linked_attribute": data["attribute"], "exotic": exotic,
                    "specializations": spec}),
                );
            }
        }
        let mut all = serde_json::to_value(base).unwrap();
        all["skills"] = json!(skills);
        all["name"] = json!("Knows <i>everything</i>");
        all["notes"] = json!("First <b>line</b> & more\nSecond line");
        serde_json::from_value(all).unwrap()
    }

    /// Where the sheet differs, the notes have to say so with both numbers, and nowhere else.
    fn compare_sr4(
        seen: &Value,
        c: &ComputedCharacter,
        empty_guns: &[WeaponStats],
        notes: &[String],
    ) -> Vec<String> {
        fn same(wrong: &mut Vec<String>, what: &str, there: &Value, ours: impl Into<f64>) {
            let ours = ours.into();
            if there.as_f64() != Some(ours) {
                wrong.push(format!("{what}: {there} instead of {ours}"));
            }
        }
        let mut wrong = vec![];
        for list in ["problems", "refused"] {
            let all = seen[list].as_array().unwrap();
            wrong.extend(all.iter().map(|p| format!("{list}: {p}")));
        }
        let noted = |what: &str| notes.iter().any(|n| n.contains(what));
        let a = &c.computed_attributes;
        let worn = armor::worn_by(&c.base, a.body.into(), a.strength.into(), &c.effects);
        let slowed = f64::from(-worn.penalty);
        let attributes = [
            ("BOD", "BODY", Some(a.body)),
            ("AGI", "AGILITY", Some(a.agility)),
            ("REA", "REACTION", Some(a.reaction)),
            ("STR", "STRENGTH", Some(a.strength)),
            ("CHA", "CHARISMA", Some(a.charisma)),
            ("INT", "INTUITION", Some(a.intuition)),
            ("LOG", "LOGIC", Some(a.logic)),
            ("WIL", "WILLPOWER", Some(a.willpower)),
            ("EDG", "EDGE", Some(a.edge)),
            ("MAG", "MAGIC", a.magic),
            ("RES", "RESONANCE", a.resonance),
        ];
        let (agility, reaction) = sheet::without_encumbrance(c);
        for (code, name, ours) in attributes {
            if let Some(ours) = ours.filter(|n| *n > 0) {
                let own = match code {
                    "AGI" => agility,
                    "REA" => reaction,
                    _ => ours.into(),
                };
                same(&mut wrong, name, &seen["attributes"][name], own);
            }
        }
        let mut differs = |what: &str, there: String, ours: String, words: &str| {
            let words = words.replace("THERE", &there).replace("OURS", &ours);
            let said = noted(&words);
            if said != (there != ours) {
                wrong.push(format!("{what}: {there}, ours {ours}, noted: {said}"));
            }
        };
        let left = (seen["essence"].as_f64().unwrap() * 100.0 + 1e-6).floor() / 100.0;
        let ours = f64::from(a.essence) / 100.0;
        let shown = |what: &str| format!("{what}: the sheet will show THERE instead of OURS");
        for (what, there, ours) in [
            ("Essence", left.to_string(), ours.to_string()),
            (
                "Physical monitor",
                seen["monitors"][0].to_string(),
                c.physical_condition_monitor.to_string(),
            ),
            (
                "Stun monitor",
                seen["monitors"][1].to_string(),
                c.stun_condition_monitor.to_string(),
            ),
            (
                "Armor",
                format!("{}/{}", seen["armor"]["ballistic"], seen["armor"]["impact"]),
                format!("{}/{}", c.effective_armor, c.impact_armor.unwrap_or(0)),
            ),
            (
                "Initiative",
                (a.reaction + a.intuition).to_string(),
                c.initiative.to_string(),
            ),
        ] {
            differs(what, there, ours, &shown(what));
        }
        differs(
            "Heavy armor",
            seen["armor"]["encumbrance"].to_string(),
            slowed.to_string(),
            "Heavy armor will take THERE from Agility and Reaction there instead of OURS",
        );
        let state = &seen["system"]["conditionMonitor"];
        let meta = &seen["system"]["metaData"];
        for (what, there, ours) in [
            (
                "Physical",
                &state["physical"]["value"],
                c.condition.physical as f64,
            ),
            ("Stun", &state["stun"]["value"], c.condition.stun as f64),
            ("Nuyen", &meta["nuyen"], c.nuyen as f64),
        ] {
            same(&mut wrong, what, there, ours);
        }

        let items = seen["items"].as_array().unwrap();
        let of_type = |kind: &'static str| items.iter().filter(move |i| i["type"] == kind);
        let named = |i: &Value, name: &str| {
            let letters = |s: &str| -> String {
                let s = s.chars().filter(char::is_ascii_alphanumeric);
                s.collect::<String>().to_lowercase()
            };
            letters(i["name"].as_str().unwrap()) == letters(name)
        };
        for p in &c.pools.skills {
            let active = |i: &Value| i["system"]["type"] == "active";
            let mut own = of_type("Skill").filter(|i| !(p.knowledge && active(i)));
            let general = p.name.split(" (").next().unwrap();
            let there = own.find(|i| named(i, &p.name));
            let there = there.or_else(|| {
                let mut kinds = of_type("Skill").filter(|i| active(i) && !p.knowledge);
                kinds.find(|i| named(i, general))
            });
            let named_there = there.map_or("", |i| i["name"].as_str().unwrap());
            let there = there.map_or(&Value::Null, |i| &i["system"]);
            // It has no others that nobody learned.
            if p.rating == 0 && (p.knowledge || there.is_null()) {
                continue;
            }
            same(&mut wrong, &p.name, &there["rating"], p.rating);
            if let Some((_, what)) = p.name.split_once(" (") {
                let shown = format!("{} {}", there["specialization"], named_there);
                if !shown.contains(what.trim_end_matches(')')) {
                    wrong.push(format!("{}: only {shown}", p.name));
                }
            }
            let (code, name, _) = attributes.iter().find(|a| a.0 == p.attribute).unwrap();
            if there["type"] == "knowledge" && there["attribute"] != *name {
                wrong.push(format!("{}: with {}", p.name, there["attribute"]));
            }
            let attribute = match *code {
                "MAG" => &seen["spellpower"],
                _ => &seen["attributes"][name],
            };
            // The system takes off itself what armor costs; a note says so if it is another number.
            let attribute = match *code {
                "AGI" => a.agility.into(),
                "REA" => a.reaction.into(),
                _ => attribute.as_f64().unwrap_or(0.0),
            };
            if let Some(ours) = p.pool {
                let rating = if p.rating > 0 { p.rating } else { -1 };
                let dice = (attribute + f64::from(rating)).max(1.0);
                let more = f64::from(ours.max(1)) - dice;
                if (more != 0.0) != noted(&format!("{} {more:+}", p.name)) {
                    wrong.push(format!("{}: {dice} dice instead of {ours}", p.name));
                }
            }
        }
        let guns = items.iter();
        let guns = guns.filter(|i| i["type"].as_str().unwrap().ends_with(" Weapon"));
        let guns: Vec<_> = guns.collect();
        assert_eq!(guns.len(), c.arms.weapons.len(), "{}", c.base.name);
        assert_eq!(empty_guns.len(), guns.len());
        for (there, w) in guns.iter().zip(empty_guns) {
            assert_eq!(there["name"], w.name, "{}", c.base.name);
            let s = &there["system"];
            let start = w.damage.trim_start_matches(|c: char| !c.is_ascii_digit());
            let digits: String = start.chars().take_while(char::is_ascii_digit).collect();
            let damage: f64 = digits.parse().unwrap_or(0.0);
            let what = format!("{} damage", w.name);
            same(&mut wrong, &what, &s["damage"], damage);
            let ap: f64 = w.ap.trim_start_matches('+').parse().unwrap_or(0.0);
            same(&mut wrong, &format!("{} AP", w.name), &s["ap"], ap);
            // The skill that the system takes for it, once its missing dice are entered.
            let general = |name: &str| name.split(" (").next().unwrap().to_string();
            let trained = c.pools.skills.iter();
            let trained = trained.filter(|p| !p.knowledge && general(&p.name) == general(&w.skill));
            let best = trained.reduce(|a, b| if b.rating > a.rating { b } else { a });
            if let Some((ours, skill)) = w.pool.zip(best.and_then(|p| p.pool)) {
                let smart = if there["smart"] == true && w.reach.is_none() {
                    2
                } else {
                    0
                };
                let special = if w.specialization.is_empty() { 0 } else { 2 };
                let more = ours.max(1) - skill.max(1) - smart - special;
                if (more != 0) != noted(&format!("{} {more:+}", w.name)) {
                    wrong.push(format!("{}: {more:+} dice, not noted", w.name));
                }
            }
            let skill = match w.skill.split(" (").next().unwrap() {
                "Throwing Weapons" => "THROWING".to_string(),
                "Unarmed Combat" => "UNARMED".to_string(),
                "" => "NONE".to_string(),
                name => name
                    .trim_end_matches(" Weapon")
                    .to_uppercase()
                    .replace(' ', "_"),
            };
            if s["attackSkill"] != skill {
                wrong.push(format!("{}: {} for {skill}", w.name, s["attackSkill"]));
            }
            let (field, ours) = match w.reach {
                Some(reach) => ("reach", reach),
                None => ("rc", w.recoil.as_ref().map_or(0, |r| r.normal)),
            };
            same(&mut wrong, &format!("{} {field}", w.name), &s[field], ours);
        }
        // Ammunition adds to the weapon, or takes the place of its damage.
        for item in c
            .base
            .items
            .iter()
            .filter(|i| i.data["weaponbonus"].is_object())
        {
            let bonus = &item.data["weaponbonus"];
            let field = |name: &str| bonus[name].as_str().unwrap_or("");
            let number = |text: &str| -> Option<f64> {
                let end = text.find(|c: char| !c.is_ascii_digit() && c != '-');
                text[..end.unwrap_or(text.len())].parse().ok()
            };
            let Some(there) =
                of_type("Ammo").find(|i| i["name"].as_str().unwrap().starts_with(&item.name))
            else {
                wrong.push(format!("{}: isn't ammunition there", item.name));
                continue;
            };
            let s = &there["system"];
            for (what, there, ours) in [
                (
                    "damage",
                    s["damageBonus"].as_f64(),
                    number(field("damage")).or(Some(0.0)),
                ),
                (
                    "AP",
                    s["apBonus"].as_f64(),
                    number(field("ap")).or(Some(0.0)),
                ),
                (
                    "instead",
                    s["damageOverride"].as_f64(),
                    number(field("damagereplace")),
                ),
            ] {
                if there != ours {
                    wrong.push(format!("{} {what}: {there:?}, not {ours:?}", item.name));
                }
            }
            let dice = field("pool");
            if !dice.is_empty() && !noted("Dice of ammunition") {
                wrong.push(format!("{}: {dice} dice", item.name));
            }
        }
        if c.condition.edge_spent > 0 && !noted("Edge that is spent") {
            wrong.push("spent Edge".to_string());
        }
        if c.base.name == "Mystic" {
            // Of a Magic of 5.
            let needed = c.magic.powers.iter().map(|p| p.cost).sum::<i32>();
            let needed = f64::from(needed) / 100.0;
            same(
                &mut wrong,
                "Power points",
                &seen["powerPoints"],
                needed.ceil(),
            );
            same(
                &mut wrong,
                "Magic for spells",
                &seen["spellpower"],
                5.0 - needed.ceil(),
            );
        }
        // Nothing that is owned is lost without a word.
        let text = seen.to_string();
        let shown = |n: &str| text.contains(json!(n).to_string().trim_matches('"'));
        fn with_inside(items: &[OwnedItem]) -> Vec<&OwnedItem> {
            let all = items.iter();
            all.flat_map(|i| std::iter::once(i).chain(with_inside(&i.children)))
                .collect()
        }
        let own = with_inside(&c.base.items).into_iter();
        let own = own.filter(|i| !i.kind.starts_with("martialarts/") || !noted("martial arts"));
        let lost = own.filter(|i| !shown(&i.name) && !shown(i.called()));
        let lost = lost.map(|i| format!("lost: {} {}", i.kind, i.name));
        wrong.extend(lost.collect::<BTreeSet<_>>());
        for (there, p) in of_type("Power").zip(&c.base.adept_powers) {
            let known = c.magic.powers.iter().find(|k| k.id == p.id).unwrap();
            let s = &there["system"];
            let paid = s["cost"].as_f64().unwrap() * s["rating"].as_f64().unwrap();
            if known.free == 0 && (paid * 100.0).round() != f64::from(known.cost) {
                wrong.push(format!("{}: {paid} points, not {}", p.name, known.cost));
            }
            let levels = p.data.as_ref().is_some_and(|d| d["levels"] != "no");
            if (s["ratingMode"] == "rated") != levels {
                wrong.push(format!("{}: {}", p.name, s["ratingMode"]));
            }
        }
        let contacts = seen["system"]["connections"]
            .as_object()
            .map_or(0, |l| l.len());
        let linked = seen["linked"].as_array().map_or(0, Vec::len);
        let kinds = |of: [&str; 2]| {
            let items = c.base.items.iter();
            items.filter(|i| of.contains(&i.kind.as_str())).count()
        };
        for (what, there, ours) in [
            ("Spell", of_type("Spell").count(), c.base.spells.len()),
            ("Power", of_type("Power").count(), c.base.adept_powers.len()),
            (
                "Quality",
                of_type("Quality").count(),
                c.base.qualities.len(),
            ),
            (
                "Armor",
                of_type("Armor").count(),
                kinds(["armor/armors", ""]),
            ),
            ("Contacts", contacts, c.base.contacts.len()),
            (
                "Linked",
                linked,
                c.vehicles.len() + kinds([magic::SPIRIT, resonance::SPRITE]),
            ),
        ] {
            if there != ours {
                wrong.push(format!("{what}: {there} of {ours}"));
            }
        }
        wrong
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
