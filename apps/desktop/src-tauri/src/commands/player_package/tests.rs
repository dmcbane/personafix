use super::*;
use crate::commands::campaign::create_campaign_db;
use crate::commands::house_rules::set_campaign_start_db;
use crate::commands::test_support::{game_file, setup_test_db};
use std::io::ErrorKind;

const SECRET: &str = "Zqxsecret";

struct Computer {
    folder: tempfile::TempDir,
    here: Here,
}

impl Computer {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        let here = Here {
            list: at("own/custom_data.json"),
            games: at("own/game_data"),
            campaigns: at("own/campaigns"),
            places: Places::at(folder.path()),
        };
        Computer { folder, here }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// All files the app has made.
    fn files(&self) -> Vec<PathBuf> {
        let (mut all, mut open) = (vec![], vec![self.at("own")]);
        while let Some(folder) = open.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => open.push(path),
                    false => all.push(path),
                }
            }
        }
        all
    }

    async fn custom(&self, id: &str, game: &SqlitePool, rope: &str) -> CustomRef {
        let own = own_folders(&self.here.list);
        let about = About {
            name: "Ours".to_string(),
            ..Default::default()
        };
        if !own.has(id) {
            own.make(id, Edition::SR5, &about).unwrap();
        }
        let entry = custom::Entry {
            file: String::new(),
            kind: "gear/gears".to_string(),
            adds: true,
            data: serde_json::json!({"id": rope, "name": rope}),
        };
        own.draft(id, None, Some(&entry)).unwrap().keep().unwrap();
        let path = own.place(id).unwrap();
        let all = add(&self.here.list, game, Edition::SR5, &path).await;
        let all = all.unwrap().into_iter().map(|c| c.data);
        all.into_iter().find(|d| d.id == id).unwrap()
    }
}

/// A campaign with something in every place where the game master writes.
async fn campaign(house: Option<HouseRules>) -> SqlitePool {
    let pool = setup_test_db().await;
    create_campaign_db(&pool, "c1", "Rain City", "SR5")
        .await
        .unwrap();
    let method = Some("Street Level".to_string());
    let start = Start { house, method };
    set_campaign_start_db(&pool, &start).await.unwrap();
    for sql in [
        "INSERT INTO characters (id, campaign_id, edition, name) VALUES ('a', 'c1', 'SR5', '?')",
        "INSERT INTO character_base (character_id, metatype, attributes_json, notes) \
         VALUES ('a', 'Elf', '{}', '?')",
        "INSERT INTO opponents VALUES ('c1', 'o', '\"?\"')",
        "INSERT INTO fights VALUES ('c1', '\"?\"')",
        "INSERT INTO surroundings VALUES ('c1', '\"?\"')",
    ] {
        let sql = sql.replace('?', SECRET);
        sqlx::query(&sql).execute(&pool).await.unwrap();
    }
    pool
}

async fn game_data(folder: &Path) -> SqlitePool {
    let game = game_file(folder).await;
    let sql = format!(
        "INSERT INTO catalog (edition, kind, id, name, category, source, page, data_json) \
         VALUES ('SR5', 'opponents/opponents', 'o', '{SECRET}', '', 'SR5', '', '{{}}')"
    );
    sqlx::query(&sql).execute(&game).await.unwrap();
    game
}

fn entries(file: &Path) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(File::open(file).unwrap()).unwrap();
    let mut all = vec![];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).unwrap();
        let mut bytes = vec![];
        entry.read_to_end(&mut bytes).unwrap();
        all.push((entry.name().unwrap().to_string(), bytes));
    }
    all
}

fn write(file: &Path, all: &[(String, Vec<u8>)]) {
    let mut zip = ZipWriter::new(File::create(file).unwrap());
    for (name, bytes) in all {
        zip.start_file(&**name, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

const ID: &str = "0a1b2c3d-0000-4000-8000-000000000001";

fn house(data: Vec<CustomRef>) -> HouseRules {
    HouseRules {
        name: "Rain".to_string(),
        books: Some(vec!["SG".to_string()]),
        data,
        ..Default::default()
    }
}

/// The game master's computer and the package made there.
async fn sent(with_game_data: bool) -> (Computer, PathBuf) {
    let master = Computer::new();
    let game = game_data(master.folder.path()).await;
    let ours = master.custom(ID, &game, "Rope").await;
    let folder = own_folders(&master.here.list).place(ID).unwrap();
    let opponents = format!(r#"{{"opponents": [{{"id": "o2", "name": "{SECRET}"}}]}}"#);
    std::fs::write(folder.join("custom_opponents.json"), opponents).unwrap();
    let list = add(&master.here.list, &game, Edition::SR5, &folder).await;
    let list = list.unwrap().into_iter().map(|c| c.data);
    let ours = list.into_iter().find(|d| d.id == ours.id).unwrap();
    let campaign = campaign(Some(house(vec![ours]))).await;
    let parts = gather(&master.here.list, Some(&game), &campaign, None).await;
    let parts = parts.unwrap();
    let notes: Vec<_> = parts.notes.iter().map(|n| n.to_string()).collect();
    assert_eq!(notes, ["The opponents of Ours stay with you"]);
    let file = master.at("rain.personafix");
    make(&parts, with_game_data.then_some(&game), &file)
        .await
        .unwrap();
    (master, file)
}

#[tokio::test]
async fn nothing_of_the_game_master_goes_along() {
    let (_master, file) = sent(true).await;
    let all = entries(&file);
    let names: Vec<&str> = all.iter().map(|(n, _)| &**n).collect();
    assert_eq!(names, [MANIFEST, "custom_data/0.json", GAME_DATA]);
    for (name, bytes) in &all {
        let found = bytes.windows(SECRET.len()).any(|w| w == SECRET.as_bytes());
        assert!(!found, "{name}");
    }
    // The test would find it, and what players need is there.
    let tent = all[2].1.windows(4).any(|w| w == b"Tent");
    assert!(tent);
}

#[tokio::test]
async fn a_campaign_loaded_as_game_data_is_not_sent() {
    let master = Computer::new();
    let campaign = campaign(None).await;
    let parts = gather(&master.here.list, None, &campaign, None).await;
    let file = master.at("rain.personafix");
    let refused = make(&parts.unwrap(), Some(&campaign), &file).await;
    assert!(refused.unwrap_err().message.contains("campaign's file"));
    assert!(!file.exists());
}

#[tokio::test]
async fn a_player_begins_with_what_the_game_master_chose() {
    let (_master, file) = sent(true).await;
    let player = Computer::new();
    let (campaign, open) = unpack(&player.here, &file, true, None).await.unwrap();
    assert_eq!((&*campaign.name, &*campaign.edition), ("Rain City", "SR5"));
    let start = campaign_start_db(&open.pool).await.unwrap();
    assert_eq!(start.method.as_deref(), Some("Street Level"));
    let rules = start.house.unwrap();
    assert_eq!((&*rules.name, rules.data[0].id.as_str()), ("Rain", ID));
    let usable = chosen(&player.here.list, Edition::SR5, &rules.data).unwrap();
    assert_eq!((usable.usable.len(), usable.notes.len()), (1, 0));
    assert!(player.here.places.has_usual().unwrap());

    // Once more: another campaign, but the same game data and the same folder.
    let (again, _open) = unpack(&player.here, &file, true, None).await.unwrap();
    assert_ne!(again.id, campaign.id);
    assert_eq!(std::fs::read_dir(&player.here.games).unwrap().count(), 1);
    let list: Vec<CustomData> = read_list(&player.here.list).unwrap();
    assert_eq!(list.len(), 1);
}

#[tokio::test]
async fn a_folder_that_is_there_with_other_content_stays() {
    let (_master, file) = sent(false).await;
    let player = Computer::new();
    let game = game_data(player.folder.path()).await;
    let mine = player.custom(ID, &game, "Ladder").await;
    let (_, open) = unpack(&player.here, &file, false, Some(game))
        .await
        .unwrap();
    let list: Vec<CustomData> = read_list(&player.here.list).unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|c| c.data == mine));
    let rules = campaign_start_db(&open.pool).await.unwrap().house.unwrap();
    assert_ne!(rules.data[0].id, ID);
    assert!(list.iter().any(|c| c.data == rules.data[0]));
}

#[tokio::test]
async fn without_any_game_data_nothing_is_made() {
    let (_master, file) = sent(false).await;
    let player = Computer::new();
    let refused = unpack(&player.here, &file, true, None).await.err().unwrap();
    assert!(refused.message.contains("no game data"), "{refused}");
    assert_eq!(player.files(), Vec::<PathBuf>::new());
}

#[tokio::test]
async fn what_is_wrong_leaves_nothing_behind() {
    let (master, file) = sent(true).await;
    let good = entries(&file);
    let game = good[2].1.clone();
    let with = |at: usize, name: &str, bytes: &[u8]| {
        let mut all = good.clone();
        all[at] = (name.to_string(), bytes.to_vec());
        all
    };
    let manifest = String::from_utf8(good[0].1.clone()).unwrap();
    let changed = |from: &str, to: &str| {
        assert!(manifest.contains(from), "{from}");
        with(0, MANIFEST, manifest.replace(from, to).as_bytes())
    };
    // Game data with something that acts by itself.
    let odd = master.at("odd.db");
    std::fs::write(&odd, &game).unwrap();
    let pool = SqlitePool::connect(&format!("sqlite:{}", odd.display())).await;
    let pool = pool.unwrap();
    let trigger = "CREATE TRIGGER t AFTER INSERT ON catalog BEGIN DELETE FROM catalog; END";
    sqlx::query(trigger).execute(&pool).await.unwrap();
    pool.close().await;

    // Each could be read, but not all of them.
    let mut big = good[1].1.clone();
    big.resize(12 << 20, b' ');
    let mut many = good.clone();
    many[1].1 = big.clone();
    many.extend([1, 2].map(|n| (custom_file(n), big.clone())));
    let commas = [b"[0", &b",0".repeat(MOST_PARTS)[..], b"]"].concat();
    let mut more = good.clone();
    more.push(("../../evil".to_string(), vec![]));
    for (what, all) in [
        (
            "half a database",
            with(2, GAME_DATA, &game[..game.len() / 2]),
        ),
        ("no database", with(2, GAME_DATA, b"Nothing")),
        (
            "a trigger",
            with(2, GAME_DATA, &std::fs::read(&odd).unwrap()),
        ),
        ("another file", more),
        ("no custom data", with(1, "custom_data/0.json", b"{}")),
        ("a newer format", changed("\"format\": 1", "\"format\": 2")),
        ("another kind", changed(KNOWN_AS, "campaign")),
        ("another edition", changed("\"SR5\"", "\"SR4\"")),
        ("a name of two lines", changed("Rain City", "Rain\\nCity")),
        ("many big texts", many),
        ("many parts", with(1, "custom_data/0.json", &commas)),
        ("no manifest", with(0, "custom_data/1.json", b"{}")),
    ] {
        let bad = master.at("bad.personafix");
        write(&bad, &all);
        let player = Computer::new();
        assert!(
            unpack(&player.here, &bad, true, None).await.is_err(),
            "{what}"
        );
        assert_eq!(player.files(), Vec::<PathBuf>::new(), "{what}");
    }
}

#[tokio::test]
async fn another_file_is_not_written_over() {
    let (master, file) = sent(false).await;
    let campaign = campaign(None).await;
    let parts = gather(&master.here.list, None, &campaign, None).await;
    let parts = parts.unwrap();
    make(&parts, None, &file).await.unwrap();
    let other = master.at("mine.txt");
    std::fs::write(&other, "Mine").unwrap();
    assert!(make(&parts, None, &other).await.is_err());
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "Mine");
}

#[tokio::test]
async fn any_campaign_can_be_opened_by_the_players() {
    let master = Computer::new();
    let game = game_data(master.folder.path()).await;
    // Only opponents are in it.
    let ours = master.custom(ID, &game, "Rope").await;
    let folder = own_folders(&master.here.list).place(ID).unwrap();
    for file in std::fs::read_dir(&folder).unwrap() {
        let path = file.unwrap().path();
        if path.file_name().unwrap().to_string_lossy().contains("gear") {
            std::fs::remove_file(path).unwrap();
        }
    }
    let opponents = format!(r#"{{"opponents": [{{"id": "o2", "name": "{SECRET}"}}]}}"#);
    std::fs::write(folder.join("custom_opponents.json"), opponents).unwrap();
    let list = add(&master.here.list, &game, Edition::SR5, &folder).await;
    let list = list.unwrap().into_iter().map(|c| c.data);
    let ours = list.into_iter().find(|d| d.id == ours.id).unwrap();
    let campaign = campaign(Some(house(vec![ours]))).await;
    // Longer than a name on a hub, and with a joined emoji.
    let name = format!("{} 👩\u{200d}🚀", "Rain City ".repeat(15));
    sqlx::query("UPDATE campaigns SET name = ?")
        .bind(&name)
        .execute(&campaign)
        .await
        .unwrap();
    let parts = gather(&master.here.list, Some(&game), &campaign, None).await;
    let mut parts = parts.unwrap();
    let notes: Vec<_> = parts.notes.iter().map(|n| n.to_string()).collect();
    assert_eq!(notes, ["The opponents of Ours stay with you"]);
    let file = master.at("rain.personafix");
    make(&parts, Some(&game), &file).await.unwrap();
    assert_eq!(Package::read(&file).unwrap().manifest.name, name);
    let player = Computer::new();
    unpack(&player.here, &file, true, None).await.unwrap();

    // What the players couldn't open isn't written, and what was there stays.
    let before = std::fs::read(&file).unwrap();
    let one = Bundle::of(&custom::read(&folder).unwrap(), Edition::SR5).unwrap();
    parts.custom = vec![one; MOST_FOLDERS + 1];
    assert!(make(&parts, None, &file).await.is_err());
    assert_eq!(std::fs::read(&file).unwrap(), before);
    let new = master.at("new.personafix");
    assert!(make(&parts, None, &new).await.is_err());
    assert!(!new.exists());
}

/// On Windows a file can be in use for a moment after everybody seems to be done with it.
#[tokio::test]
async fn a_file_in_use_is_tried_again() {
    let after = |times: usize, kind: ErrorKind| {
        let mut tried = 0;
        move || {
            tried += 1;
            match tried > times {
                true => Ok(tried),
                false => Err(std::io::Error::from(kind)),
            }
        }
    };
    let busy = ErrorKind::PermissionDenied;
    assert_eq!(patiently(after(3, busy)).await.unwrap(), 4);
    assert_eq!(
        patiently(after(usize::MAX, busy)).await.unwrap_err().kind(),
        busy
    );
    // Nothing that waiting helps.
    let gone = ErrorKind::NotFound;
    assert_eq!(patiently(after(1, gone)).await.unwrap_err().kind(), gone);
}
