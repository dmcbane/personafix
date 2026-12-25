use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{character::CharacterBase, edition::Edition};

use super::character::{create_character_db, get_character_db, save_character_base_db};
use super::ledger::{apply_event_db, get_ledger_db};
use super::{get_game_pool, get_pool};
use crate::error::AppError;
use crate::state::AppState;

// -- JSON character backup / restore --

pub async fn export_character_json_db(
    pool: &SqlitePool,
    character_id: &str,
    out_path: &str,
) -> Result<(), AppError> {
    let computed = get_character_db(pool, character_id).await?;
    let events = get_ledger_db(pool, character_id).await?;

    #[derive(Serialize)]
    struct CharacterExport<'a> {
        version: u8,
        character: &'a CharacterBase,
        ledger: &'a [LedgerEvent],
    }

    let export = CharacterExport {
        version: 1,
        character: &computed.base,
        ledger: &events,
    };
    let json = serde_json::to_string_pretty(&export)?;
    std::fs::write(out_path, json).map_err(|e| AppError {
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
        #[allow(dead_code)]
        version: u8,
        character: CharacterBase,
        ledger: Vec<LedgerEvent>,
    }

    let json = std::fs::read_to_string(file_path).map_err(|e| AppError {
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    let import: CharacterImport = serde_json::from_str(&json).map_err(|e| AppError {
        kind: "json_parse".to_string(),
        message: e.to_string(),
    })?;

    let new_id = uuid::Uuid::new_v4().to_string();
    let mut new_base = import.character;

    create_character_db(
        pool,
        &new_id,
        campaign_id,
        &new_base.edition,
        &new_base.name,
        &new_base.metatype,
        new_base.racial_limits.as_ref(),
    )
    .await?;

    new_base.id = new_id.clone();
    new_base.campaign_id = campaign_id.to_string();
    save_character_base_db(pool, &new_base).await?;

    for event in import.ledger {
        apply_event_db(pool, &new_id, &event).await?;
    }

    Ok(new_id)
}

// -- Chummer character import / export --

pub async fn import_chummer_character_db(
    campaign_pool: &SqlitePool,
    game_data_pool: &SqlitePool,
    campaign_id: &str,
    chum_path: &str,
) -> Result<String, AppError> {
    use personafix_import_export::{sr4, sr5};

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
                kind: "import".to_string(),
                message: e.to_string(),
            })?;
            // Convert before writing anything, so a failed import leaves no empty character.
            let base = sr5::map::import_sr5(&chum, game_data_pool, campaign_id, &new_id)
                .await
                .map_err(|e| AppError {
                    kind: "import".to_string(),
                    message: e.to_string(),
                })?;
            create_character_db(
                campaign_pool,
                &new_id,
                campaign_id,
                &Edition::SR5,
                &base.name,
                &base.metatype,
                base.racial_limits.as_ref(),
            )
            .await?;
            save_character_base_db(campaign_pool, &base).await?;
        }
        "chum" => {
            let import_error = |e: personafix_import_export::error::ImportError| AppError {
                kind: "import".to_string(),
                message: e.to_string(),
            };
            let chum = sr4::parse_file(path).map_err(import_error)?;
            let base = sr4::import_sr4(&chum, game_data_pool, campaign_id, &new_id)
                .await
                .map_err(import_error)?;
            create_character_db(
                campaign_pool,
                &new_id,
                campaign_id,
                &Edition::SR4,
                &base.name,
                &base.metatype,
                base.racial_limits.as_ref(),
            )
            .await?;
            save_character_base_db(campaign_pool, &base).await?;
        }
        _ => {
            return Err(AppError {
                kind: "unsupported".to_string(),
                message: format!("Unsupported file type: .{ext}"),
            });
        }
    }

    Ok(new_id)
}

pub async fn export_chummer_character_db(
    campaign_pool: &SqlitePool,
    game_data_pool: &SqlitePool,
    character_id: &str,
    out_path: &str,
) -> Result<(), AppError> {
    use personafix_import_export::export::sr5::export_sr5;

    let computed = get_character_db(campaign_pool, character_id).await?;
    let xml = export_sr5(&computed.base, game_data_pool)
        .await
        .map_err(|e| AppError {
            kind: "export".to_string(),
            message: e.to_string(),
        })?;
    std::fs::write(out_path, xml).map_err(|e| AppError {
        kind: "io".to_string(),
        message: e.to_string(),
    })?;
    Ok(())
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
pub async fn import_chummer_character(
    campaign_id: String,
    chum_path: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let pool = get_pool(&state).await?;
    let game_pool = get_game_pool(&state).await?;
    import_chummer_character_db(&pool, &game_pool, &campaign_id, &chum_path).await
}

#[tauri::command]
pub async fn export_chummer_character(
    character_id: String,
    out_path: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let pool = get_pool(&state).await?;
    let game_pool = get_game_pool(&state).await?;
    export_chummer_character_db(&pool, &game_pool, &character_id, &out_path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::list_characters_db;
    use crate::commands::test_support::{dryad, setup_game_data_db, setup_test_db};
    use personafix_core::model::attributes::Metatype;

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
