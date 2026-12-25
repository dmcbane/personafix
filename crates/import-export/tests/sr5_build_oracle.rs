//! Imports Chummer5a's sample characters and checks what their priorities give against the totals
//! Chummer saved in the same files.

use std::path::Path;

use personafix_core::model::{
    build::{Budget, BuildMethod},
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
};
use personafix_core::rules::{
    sr5::SR5Rules, sr5_priority::validate_priority_selection, traits::CharacterRules,
};
use personafix_data::catalog::xml_to_json;
use personafix_import_export::{export::sr5::export_sr5, sr5};
use sqlx::SqlitePool;

fn as_draft(base: &CharacterBase) -> CharacterDraft {
    let mut json = serde_json::to_value(base).unwrap();
    json["creation_points_spent"] = 0.into();
    json["nuyen_spent"] = 0.into();
    serde_json::from_value(json).unwrap()
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn priorities_give_what_chummer_saved() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let url = format!("sqlite:{}?mode=ro", root.join("game_data.db").display());
    let pool = SqlitePool::connect(&url).await.unwrap();
    let (mut checked, mut sum_to_ten, mut wrong) = (0, 0, Vec::new());
    for entry in std::fs::read_dir(root.join("vendor/chummer5a/Chummer.Tests/TestFiles")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("chum5") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let chum = sr5::parse_file(&path).unwrap();
        let base = sr5::map::import_sr5(&chum, &pool, "c", "id")
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let build = base
            .build
            .clone()
            .unwrap_or_else(|| panic!("{name}: no build"));
        checked += 1;
        sum_to_ten += i32::from(build.method == BuildMethod::SumToTen);

        for error in validate_priority_selection(base.priority_selection.as_ref().unwrap(), &build)
        {
            wrong.push(format!("{name}: {error}"));
        }
        let raw = xml_to_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let saved = |field: &str| raw[field].as_str().unwrap().parse::<i64>().unwrap();
        let budget = SR5Rules.budget(&as_draft(&base));
        let line = |key: &str| -> &Budget { budget.iter().find(|b| b.key == key).unwrap() };
        for (key, field) in [
            ("attributes", "totalattributes"),
            ("special", "totalspecial"),
        ] {
            let ours = line(key).available.unwrap();
            if ours != saved(field) {
                wrong.push(format!("{name}: {key} {ours}, Chummer {}", saved(field)));
            }
        }

        // The build survives an export and a new import.
        let xml = export_sr5(&base, &pool).await.unwrap();
        let again = sr5::map::import_sr5(&sr5::parse_str(&xml).unwrap(), &pool, "c", "id")
            .await
            .unwrap();
        assert_eq!(again.build, base.build, "{name}");
        assert_eq!(base.edition, Edition::SR5);
    }
    assert_eq!((checked, sum_to_ten), (34, 31));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
