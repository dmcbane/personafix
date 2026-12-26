use super::*;
use personafix_core::model::build::BuildMethod;

const VENDOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor");

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    let url = format!("sqlite:{path}?mode=ro");
    SqlitePool::connect(&url).await.unwrap()
}

fn character(edition: Edition) -> CharacterBase {
    let mut base = crate::shop::tests::human(edition).as_base();
    base.build = Some(BuildSettings::standard(edition));
    base
}

fn utf16(text: &str) -> Vec<u8> {
    let units = std::iter::once(0xFEFF).chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_sr4_file_becomes_house_rules() {
    let folder = tempfile::tempdir().unwrap();
    let settings = folder.path().join("settings");
    std::fs::create_dir(&settings).unwrap();
    let text = "<?xml version=\"1.0\" encoding=\"utf-16\"?><settings><name>Ours</name>\
        <strengthaffectsrecoil>True</strengthaffectsrecoil><nuyenperbp>lots</nuyenperbp>\
        <somethingnew>True</somethingnew><karmacost><karmaspell>7</karmaspell></karmacost>\
        <books><book>SR4</book><book>RC</book></books></settings>";
    std::fs::write(settings.join("ours.xml"), utf16(text)).unwrap();
    let file = locate(folder.path(), "../../ours.xml").unwrap();
    let table = read(&game().await, Edition::SR4, &file).await.unwrap();
    let mut base = character(Edition::SR4);
    table.give_to(&mut base);
    let house = base.build.unwrap().house;
    assert_eq!(house.name, "Ours");
    assert_eq!(house.books.unwrap(), ["SR4", "RC"]);
    let rules = [(Rule::StrengthRecoil, 1), (Rule::SpellKarma, 7)];
    assert_eq!(house.rules, rules.into());
    assert!(base.notes.contains("nuyenperbp is 'lots'"));
    assert!(base.notes.contains("- somethingnew"), "{}", base.notes);
    assert!(locate(folder.path(), "theirs.xml").is_err());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn the_file_beside_the_sample_characters_changes_nothing() {
    let saves = Path::new(VENDOR).join("ChummerGenSR4/bin/saves/examples");
    let file = nearby(&saves.join("Technomancer.chum"), "default.xml").unwrap();
    let table = read(&game().await, Edition::SR4, &file).await.unwrap();
    assert!(table.house.rules.is_empty(), "{:?}", table.house.rules);
    assert_eq!(table.house.books.unwrap(), ["SR4"]);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn settings_that_come_with_chummer_need_no_file() {
    let pool = game().await;
    let find = async |name: &str| built_in(&pool, Edition::SR5, name).await.unwrap();
    assert!(find("default.xml").await.is_none());
    assert!(find("").await.is_none());
    let table = find("Prime Runner").await.unwrap();
    let mut base = character(Edition::SR5);
    table.give_to(&mut base);
    let build = base.build.unwrap();
    assert_eq!(build.name, "Standard");
    assert_eq!(build.house.rules[&Rule::QualityLimit], 35);
    assert_eq!(build.house.rules[&Rule::FreeContacts], 6);
    // One that doesn't say how it was made gets all of it.
    let mut base = character(Edition::SR5);
    base.build = None;
    table.give_to(&mut base);
    let build = base.build.unwrap();
    assert_eq!((build.method, build.points), (BuildMethod::Priority, 35));
    assert!(build.house.rules.is_empty(), "{:?}", build.house.rules);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn other_files_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("x.xml");
    for text in ["<character><name>Glitch</name></character>", "<settings>"] {
        std::fs::write(&file, text).unwrap();
        assert!(read(&game().await, Edition::SR5, &file).await.is_err());
    }
}
