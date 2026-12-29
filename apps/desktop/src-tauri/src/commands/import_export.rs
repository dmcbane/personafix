use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{character::CharacterBase, condition::Condition, edition::Edition};

use super::character::{
    add_marked_character, add_played_character, get_character_base_db, get_character_db,
};
use super::details::{SavedExtras, load_extras_db};
use super::ledger::{get_ledger_db, written_db};
use super::plugin_data::{self, PluginData};
use super::{game_master_only, get_pool, original_data, parse_edition};
use crate::error::AppError;
use crate::state::AppState;

// -- JSON character backup / restore --
//
// Version 1 files hold the character with its history already applied. Since version 2 it is as it
// was at creation, so that the history applies once.

pub async fn export_character_json_db(
    pool: &SqlitePool,
    character_id: &str,
    out_path: &str,
) -> Result<(), AppError> {
    let base = get_character_base_db(pool, character_id).await?;
    let events = get_ledger_db(pool, character_id).await?;

    #[derive(Serialize)]
    struct CharacterExport<'a> {
        version: u8,
        character: &'a CharacterBase,
        ledger: &'a [LedgerEvent],
        written: &'a [String],
        #[serde(flatten)]
        extras: SavedExtras,
        plugins: Vec<PluginData>,
        /// The players don't know of it.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        gm_only: bool,
    }

    let export = CharacterExport {
        version: 2,
        character: &base,
        ledger: &events,
        written: &written_db(pool, character_id).await?,
        extras: load_extras_db(pool, character_id).await?.into(),
        plugins: plugin_data::load_db(pool, character_id).await?,
        gm_only: game_master_only::marked(pool).await?.contains(character_id),
    };
    let json = serde_json::to_string_pretty(&export)?;
    std::fs::write(out_path, json).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    Ok(())
}

pub async fn import_character_json_db(
    pool: &SqlitePool,
    campaign_id: &str,
    file_path: &str,
) -> Result<String, AppError> {
    #[derive(Deserialize)]
    struct CharacterImport {
        version: u8,
        character: CharacterBase,
        ledger: Vec<LedgerEvent>,
        /// When each was written down. Older files don't say.
        #[serde(default)]
        written: Vec<String>,
        #[serde(flatten)]
        extras: SavedExtras,
        #[serde(default)]
        plugins: Vec<PluginData>,
        #[serde(default)]
        gm_only: bool,
    }

    let json = std::fs::read_to_string(file_path).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    let import: CharacterImport = serde_json::from_str(&json).map_err(|e| AppError {
        said: None,
        kind: "json_parse".to_string(),
        message: e.to_string(),
    })?;

    let mut base = import.character;
    match import.version {
        1 => forget_additions(&mut base, &import.ledger),
        2 => {}
        other => {
            return Err(AppError {
                said: None,
                kind: "unsupported".to_string(),
                message: format!("This file has version {other}; this app reads 1 and 2"),
            });
        }
    }
    let new_id = uuid::Uuid::new_v4().to_string();
    base.id = new_id.clone();
    base.campaign_id = campaign_id.to_string();
    let extras = import.extras.read()?;
    plugin_data::check_all(&import.plugins)?;
    let (ledger, written) = (&import.ledger, &import.written);
    add_marked_character(pool, &base, ledger, written, &extras, import.gm_only).await?;
    let mut db = pool.acquire().await?;
    for kept in &import.plugins {
        plugin_data::save_db(&mut db, &new_id, kept).await?;
    }

    Ok(new_id)
}

/// Takes out what the history adds, as it will be added again.
fn forget_additions(base: &mut CharacterBase, history: &[LedgerEvent]) {
    for event in history {
        match event {
            LedgerEvent::ContactAdded { contact_id, .. } => {
                base.contacts.retain(|c| c.id != *contact_id);
            }
            LedgerEvent::GearAcquired { item_id, .. } => {
                base.gear.retain(|g| g.id != *item_id);
            }
            LedgerEvent::QualityAdded { quality_id, .. } => {
                base.qualities.retain(|q| q.id != *quality_id);
            }
            _ => {}
        }
    }
}

// -- Chummer character import / export --

/// Every Chummer marks its files as SR4 or SR5, even the fork with a profile for 6th edition, whose
/// characters follow SR5's rules.
const NO_SR6_FILES: &str = "Chummer has no files for SR6 characters. To bring one \
    from another campaign or computer, save it there as JSON and import that";

pub async fn import_chummer_character_db(
    campaign_pool: &SqlitePool,
    game_data_pool: &SqlitePool,
    campaign_id: &str,
    chum_path: &str,
) -> Result<String, AppError> {
    use personafix_import_export::{details, sr4, sr5};

    let edition: Option<(String,)> = sqlx::query_as("SELECT edition FROM campaigns WHERE id = ?")
        .bind(campaign_id)
        .fetch_optional(campaign_pool)
        .await?;
    if let Some((edition,)) = edition
        && parse_edition(&edition)? == Edition::SR6
    {
        return Err(AppError::validation(NO_SR6_FILES));
    }

    let path = std::path::Path::new(chum_path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let new_id = uuid::Uuid::new_v4().to_string();

    match ext.as_str() {
        "chum5" => {
            let chum = sr5::parse_file(path).map_err(|e| AppError {
                said: None,
                kind: "import".to_string(),
                message: e.to_string(),
            })?;
            let mut base = sr5::map::import_sr5(&chum, game_data_pool, campaign_id, &new_id)
                .await
                .map_err(|e| AppError {
                    said: None,
                    kind: "import".to_string(),
                    message: e.to_string(),
                })?;
            let extras = details::read(&chum.raw, &mut base.notes);
            let history = carried_over(&chum.raw, &mut base)?;
            add_played_character(campaign_pool, &base, &history, &[], &extras).await?;
        }
        "chum" => {
            let import_error = |e: personafix_import_export::error::ImportError| AppError {
                said: None,
                kind: "import".to_string(),
                message: e.to_string(),
            };
            let chum = sr4::parse_file(path).map_err(import_error)?;
            let mut base = sr4::import_sr4(&chum, game_data_pool, campaign_id, &new_id)
                .await
                .map_err(import_error)?;
            let extras = details::read(&chum, &mut base.notes);
            let history = carried_over(&chum, &mut base)?;
            add_played_character(campaign_pool, &base, &history, &[], &extras).await?;
        }
        _ => {
            return Err(AppError {
                said: None,
                kind: "unsupported".to_string(),
                message: format!("Unsupported file type: .{ext}"),
            });
        }
    }

    Ok(new_id)
}

/// What a character already in play has gone through, and its damage.
fn carried_over(
    file: &serde_json::Value,
    base: &mut CharacterBase,
) -> Result<Vec<LedgerEvent>, AppError> {
    let import_error = |e: personafix_import_export::error::ImportError| AppError {
        said: None,
        kind: "import".to_string(),
        message: e.to_string(),
    };
    let condition = personafix_import_export::condition::read(file, base).map_err(import_error)?;
    let hurt = condition != Condition::default();
    let hurt = hurt.then_some(LedgerEvent::ConditionChanged {
        now: Box::new(condition),
    });
    let career = personafix_import_export::people::career(file).map_err(import_error)?;
    Ok(career.into_iter().chain(hurt).collect())
}

/// Returns what the player should know about the file.
pub async fn export_chummer_character_db(
    campaign_pool: &SqlitePool,
    game_data_pool: &SqlitePool,
    character_id: &str,
    out_path: &str,
) -> Result<Vec<String>, AppError> {
    use personafix_import_export::export::{people::Career, sr4::export_sr4, sr5::export_played};

    let computed = get_character_db(campaign_pool, character_id).await?;
    let events = get_ledger_db(campaign_pool, character_id).await?;
    let career = Career {
        events: &events,
        written: &written_db(campaign_pool, character_id).await?,
    };
    let extras = load_extras_db(campaign_pool, character_id).await?;
    let (base, condition) = (&computed.base, &computed.condition);
    let made = match base.edition {
        Edition::SR4 => export_sr4(base, condition, &career, &extras, game_data_pool).await,
        Edition::SR5 => export_played(base, condition, &career, &extras, game_data_pool).await,
        Edition::SR6 => {
            return Err(AppError {
                said: None,
                kind: "export".to_string(),
                message: "Chummer has no files for SR6. Save the character as JSON".to_string(),
            });
        }
    };
    let made = made.map_err(|e| AppError {
        said: None,
        kind: "export".to_string(),
        message: e.to_string(),
    })?;
    std::fs::write(out_path, made.xml).map_err(|e| AppError {
        said: None,
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    Ok(made.notes)
}

#[tauri::command]
pub async fn export_character_json(
    character_id: String,
    out_path: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    export_character_json_db(&pool, &character_id, &out_path).await
}

#[tauri::command]
pub async fn import_character_json(
    campaign_id: String,
    file_path: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let pool = get_pool(&state).await?;
    import_character_json_db(&pool, &campaign_id, &file_path).await
}

#[tauri::command]
pub async fn export_chummer_character(
    character_id: String,
    out_path: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, AppError> {
    let pool = get_pool(&state).await?;
    let game_pool = original_data(&state).await?;
    export_chummer_character_db(&pool, &game_pool, &character_id, &out_path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::list_characters_db;
    use crate::commands::character::{create_character_db, save_character_base_db};
    use crate::commands::details::save_extras;
    use crate::commands::ledger::apply_event_db;
    use crate::commands::test_support::{dryad, setup_game_data_db, setup_test_db};
    use personafix_core::model::{
        attributes::Metatype,
        build::{BuildMethod, BuildSettings},
        details::Extras,
    };

    #[tokio::test]
    async fn an_sr6_campaign_takes_no_chummer_files() {
        let pool = setup_test_db().await;
        let campaign = create_campaign_db(&pool, "c1", "Campaign", "SR6").await;
        campaign.unwrap();
        let game = setup_game_data_db().await;
        let refused = import_chummer_character_db(&pool, &game, "c1", "x.chum5").await;
        let message = refused.unwrap_err().message;
        assert!(message.contains("as JSON"), "{message}");
    }

    #[tokio::test]
    async fn sr4_characters_become_chummer_files_and_sr6_ones_do_not() {
        let pool = setup_test_db().await;
        let game = setup_game_data_db().await;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("razor.chum");
        let file = path.to_str().unwrap();
        let limits = dryad();
        for (id, edition, limits) in [
            ("a", Edition::SR4, None),
            ("b", Edition::SR6, Some(&limits)),
        ] {
            let name = format!("{edition:?}");
            let made = create_campaign_db(&pool, id, "Campaign", &name).await;
            made.unwrap();
            let human = Metatype::Human;
            let made = create_character_db(&pool, id, id, &edition, "Razor", &human, limits).await;
            made.unwrap();
        }
        let refused = export_chummer_character_db(&pool, &game, "b", file).await;
        assert!(refused.unwrap_err().message.contains("as JSON"));
        assert!(!path.exists());

        let mut extras = Extras::default();
        extras.details.background = "Born <somewhere>".to_string();
        let mut db = pool.acquire().await.unwrap();
        save_extras(&mut db, "a", &extras).await.unwrap();
        drop(db);
        let notes = export_chummer_character_db(&pool, &game, "a", file).await;
        assert_eq!(notes.unwrap(), Vec::<String>::new());

        // Chummer for SR4 has no priorities.
        let mut base = get_character_db(&pool, "a").await.unwrap().base;
        base.build = Some(BuildSettings {
            method: BuildMethod::Priority,
            ..BuildSettings::standard(Edition::SR4)
        });
        save_character_base_db(&pool, &base).await.unwrap();
        let notes = export_chummer_character_db(&pool, &game, "a", file).await;
        let notes = notes.unwrap();
        assert!(notes[0].contains("priorities"), "{notes:?}");

        let id = import_chummer_character_db(&pool, &game, "a", file).await;
        let id = id.unwrap();
        let back = get_character_db(&pool, &id).await.unwrap();
        assert_eq!(
            (back.base.name.as_str(), back.base.edition),
            ("Razor", Edition::SR4)
        );
        let back = load_extras_db(&pool, &id).await.unwrap();
        assert_eq!(back.details, extras.details);
    }

    #[tokio::test]
    async fn test_export_import_json_roundtrip() {
        use personafix_core::model::skills::Skill;

        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR5,
            "Razor",
            &Metatype::Elf,
            None,
        )
        .await
        .unwrap();

        let mut computed = get_character_db(&pool, "ch1").await.unwrap();
        computed.base.skills.push(Skill {
            id: "pistols".to_string(),
            name: "Pistols".to_string(),
            linked_attribute: "AGI".to_string(),
            group: None,
            rating: 6,
            specializations: vec![],
            ..Default::default()
        });
        save_character_base_db(&pool, &computed.base).await.unwrap();

        apply_event_db(
            &pool,
            "ch1",
            &LedgerEvent::KarmaReceived {
                amount: 10,
                reason: "Run".to_string(),
                run_id: None,
            },
        )
        .await
        .unwrap();

        let tmp_path = std::env::temp_dir().join(format!("pf_test_{}.json", uuid::Uuid::new_v4()));
        export_character_json_db(&pool, "ch1", &tmp_path.to_string_lossy())
            .await
            .unwrap();

        let new_id = import_character_json_db(&pool, "c1", &tmp_path.to_string_lossy())
            .await
            .unwrap();
        assert_ne!(new_id, "ch1");

        let imported = get_character_db(&pool, &new_id).await.unwrap();
        assert_eq!(imported.base.name, "Razor");
        assert_eq!(imported.base.metatype, Metatype::Elf);
        assert_eq!(imported.base.edition, Edition::SR5);
        assert!(
            imported
                .base
                .skills
                .iter()
                .any(|s| s.name == "Pistols" && s.rating == 6),
            "imported character should have Pistols at rating 6"
        );
        assert_eq!(imported.total_karma_earned, 10);

        let _ = std::fs::remove_file(&tmp_path);
    }

    #[tokio::test]
    async fn test_import_chummer_sr5_minimal() {
        use personafix_import_export::sr5;

        const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<character>
  <name>Street Samurai</name>
  <metatype>Human</metatype>
  <adept>false</adept>
  <magician>false</magician>
  <technomancer>false</technomancer>
  <attributes>
    <attribute><name>BOD</name><base>4</base><karma>0</karma></attribute>
    <attribute><name>AGI</name><base>5</base><karma>0</karma></attribute>
  </attributes>
  <newskills>
    <skills>
      <skill>
        <suid></suid>
        <name>Pistols</name>
        <base>5</base>
        <karma>0</karma>
      </skill>
    </skills>
    <knoskills></knoskills>
  </newskills>
  <qualities></qualities>
  <cyberwares></cyberwares>
  <spells></spells>
  <powers></powers>
  <complexforms></complexforms>
  <contacts></contacts>
  <weapons></weapons>
  <armors></armors>
  <gears></gears>
  <vehicles></vehicles>
</character>"#;

        let chum = sr5::parse_str(XML).expect("minimal XML should parse");
        let game_pool = setup_game_data_db().await;
        let base = sr5::map::import_sr5(&chum, &game_pool, "c1", "ch1")
            .await
            .expect("import_sr5 should succeed with seeded game data");

        assert_eq!(base.name, "Street Samurai");
        assert_eq!(base.metatype, Metatype::Human);
        assert!(
            base.skills.iter().any(|s| s.rating > 0),
            "should have at least one skill with rating > 0"
        );
    }

    fn nobody() -> CharacterBase {
        serde_json::from_value(serde_json::json!({
            "id": "", "campaign_id": "", "name": "", "edition": "SR5", "metatype": "Human",
            "attributes": {
                "body": 1, "agility": 1, "reaction": 1, "strength": 1, "willpower": 1, "logic": 1,
                "intuition": 1, "charisma": 1, "edge": 1, "essence": 600,
                "magic": null, "resonance": null,
            },
            "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
            "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
            "gear": [], "vehicles": [], "priority_selection": null,
        }))
        .unwrap()
    }

    #[test]
    fn karma_and_nuyen_are_carried_over_once_in_play() {
        use serde_json::json;
        let read = |created: &str, karma: &str, nuyen: &str| {
            let file = json!({"created": created, "karma": karma, "nuyen": nuyen});
            carried_over(&file, &mut nobody())
        };
        assert!(read("False", "9", "9").unwrap().is_empty());
        let events = serde_json::to_value(read("True", "3", "-150.5").unwrap()).unwrap();
        let entry = &events[0]["EntryRecorded"]["entry"];
        assert_eq!(
            (&entry["karma"], &entry["nuyen"]),
            (&json!(3), &json!(-151))
        );
        assert!(read("True", "lots", "0").is_err());
        let odd = json!({"created": "False", "karma": "9", "stuncmfilled": "some"});
        assert!(carried_over(&odd, &mut nobody()).is_err());
        let hurt = json!({"created": "False", "karma": "9", "stuncmfilled": "2"});
        let events = serde_json::to_value(carried_over(&hurt, &mut nobody()).unwrap()).unwrap();
        assert_eq!(events[0]["ConditionChanged"]["now"]["stun"], 2);
        assert_eq!(events.as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    #[ignore = "needs vendor/ and game_data.db"]
    async fn characters_in_play_bring_the_money_their_file_shows() {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(data)
            .read_only(true);
        let game = SqlitePool::connect_with(options).await.unwrap();
        let vendor = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../vendor");
        let sr4 = "ChummerGenSR4/bin/saves/Montreal 2074";
        let sr5 = "chummer5a/Chummer.Tests/TestFiles";
        for (edition, file) in [
            ("SR4", format!("{vendor}/{sr4}/Black Mass Fixer.chum")),
            ("SR5", format!("{vendor}/{sr5}/Glessner.chum5")),
        ] {
            let pool = setup_test_db().await;
            create_campaign_db(&pool, "c1", "Campaign", edition)
                .await
                .unwrap();
            // Read apart from the importer. SR4 files are UTF-16.
            let bytes = std::fs::read(&file).unwrap();
            let text = match bytes.starts_with(&[0xff, 0xfe]) {
                true => {
                    let (units, _) = bytes.as_chunks::<2>();
                    let units: Vec<u16> = units.iter().map(|u| u16::from_le_bytes(*u)).collect();
                    String::from_utf16(&units).unwrap()
                }
                false => String::from_utf8(bytes).unwrap(),
            };
            let own = |field: &str| -> f64 {
                // The character's own come before those of anything it has.
                let start = format!("<{field}>");
                let mut lines = text.lines().map(str::trim);
                let value = lines.find_map(|l| l.strip_prefix(&start)).unwrap();
                value.split('<').next().unwrap().parse().unwrap()
            };
            let id = import_chummer_character_db(&pool, &game, "c1", &file)
                .await
                .unwrap();
            let computed = get_character_db(&pool, &id).await.unwrap();
            let karma = computed.total_karma_earned - computed.total_karma_spent;
            assert_eq!(f64::from(karma), own("karma"), "{file}");
            assert_eq!(computed.nuyen as f64, own("nuyen").floor(), "{file}");
            assert!(computed.nuyen != 0 || karma != 0, "{file} shows nothing");
        }
    }

    /// What was bought or met in play must not be there twice after a backup is restored.
    #[tokio::test]
    async fn a_backup_restores_what_was_gained_in_play_once() {
        use personafix_core::model::{items::OwnedItem, qualities::Quality};
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        create_character_db(&pool, "a", "c1", &Edition::SR5, "A", &Metatype::Human, None)
            .await
            .unwrap();
        let history = [
            LedgerEvent::ItemAcquired {
                item: Box::new(OwnedItem {
                    id: "i".to_string(),
                    kind: "gear/gears".to_string(),
                    name: "Apple".to_string(),
                    ..Default::default()
                }),
                parent_id: None,
                nuyen: 5,
                karma: 0,
            },
            LedgerEvent::ContactAdded {
                contact_id: "f".to_string(),
                name: "Fixer".to_string(),
                connection: 2,
                loyalty: 1,
            },
            LedgerEvent::QualityAdded {
                quality_id: "q".to_string(),
                quality_name: "Guts".to_string(),
                karma_cost: 10,
                quality: Some(Box::new(Quality {
                    id: "q".to_string(),
                    name: "Guts".to_string(),
                    ..Default::default()
                })),
            },
        ];
        for event in &history {
            apply_event_db(&pool, "a", event).await.unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.json");
        let path = path.to_str().unwrap();
        export_character_json_db(&pool, "a", path).await.unwrap();

        // The same character as version 1 wrote it, which had no items in play.
        let applied = get_character_db(&pool, "a").await.unwrap().base;
        let mut old: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        old["version"] = 1.into();
        old["character"] = serde_json::to_value(&applied).unwrap();
        old["character"]["items"] = serde_json::json!([]);
        let old_path = dir.path().join("old.json");
        std::fs::write(&old_path, old.to_string()).unwrap();

        for file in [path, old_path.to_str().unwrap()] {
            let id = import_character_json_db(&pool, "c1", file).await.unwrap();
            let restored = get_character_db(&pool, &id).await.unwrap();
            assert_eq!(restored.base.items.len(), 1);
            assert_eq!(restored.base.contacts.len(), 1);
            assert_eq!(restored.base.qualities.len(), 1);
            assert_eq!((restored.nuyen, restored.total_karma_spent), (-5, 10));
        }
    }

    #[tokio::test]
    #[ignore = "needs vendor/"]
    async fn sr4_characters_import_and_reopen_as_they_were() {
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR4")
            .await
            .unwrap();
        let game = setup_game_data_db().await;
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../vendor/ChummerGenSR4/bin/saves/examples/Technomancer.chum"
        );
        let id = import_chummer_character_db(&pool, &game, "c1", path)
            .await
            .unwrap();
        let base = get_character_db(&pool, &id).await.unwrap().base;
        assert_eq!(base.name, "Technomancer");
        assert_eq!(base.attributes.resonance, Some(5));
        assert_eq!(base.purchases.nuyen_points, Some(3));
        assert_eq!(base.skill_groups.len(), 3);
        let ratings: u32 = base.complex_forms.iter().map(|f| u32::from(f.rating)).sum();
        assert_eq!(ratings, 35);
        assert!(base.knowledge_skills.iter().any(|k| k.native));
    }

    #[tokio::test]
    async fn failed_chummer_import_leaves_no_character() {
        let pool = setup_test_db().await;
        let game = setup_game_data_db().await;
        create_campaign_db(&pool, "c1", "C", "SR5").await.unwrap();
        let path = std::env::temp_dir().join(format!("pf_test_{}.chum5", uuid::Uuid::new_v4()));
        std::fs::write(&path, "<character><metatype>Naga</metatype></character>").unwrap();
        let result = import_chummer_character_db(&pool, &game, "c1", &path.to_string_lossy()).await;
        std::fs::remove_file(&path).unwrap();
        assert!(result.is_err());
        assert!(list_characters_db(&pool, "c1").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn exported_metavariants_can_be_imported_again() {
        use personafix_import_export::{export::sr5::export_sr5, sr5};
        let pool = setup_test_db().await;
        let game = setup_game_data_db().await;
        create_campaign_db(&pool, "c1", "C", "SR5").await.unwrap();
        let mut limits = dryad();
        limits.edition = Edition::SR5;
        // Only SR4 has one.
        limits.most_initiative = None;
        create_character_db(
            &pool,
            "ch1",
            "c1",
            &Edition::SR5,
            "Ivy",
            &Metatype::Elf,
            Some(&limits),
        )
        .await
        .unwrap();
        let mut base = get_character_db(&pool, "ch1").await.unwrap().base;
        base.attributes.agility = 6;
        let xml = export_sr5(&base, &game).await.unwrap();
        let chum = sr5::parse_str(&xml).unwrap();
        let back = sr5::map::import_sr5(&chum, &game, "c1", "ch2")
            .await
            .unwrap();
        assert_eq!(back.racial_limits, Some(limits));
        assert_eq!(back.attributes.agility, 6);
        assert_eq!(back.attributes.charisma, base.attributes.charisma);
    }
}
