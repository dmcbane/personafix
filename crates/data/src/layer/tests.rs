use super::*;
use crate::{catalog, shop};
use serde_json::json;

/// A file, as SQLite can't copy a database in memory to one. It stays until the test is over.
async fn game(folder: &TempDir, rows: &[(&str, &str, &str, Value)]) -> SqlitePool {
    let path = folder.path().join("original.db");
    let url = format!("sqlite:{}?mode=rwc", path.display());
    let pool = SqlitePool::connect(&url).await.unwrap();
    crate::MIGRATOR.run(&pool).await.unwrap();
    let mut db = pool.acquire().await.unwrap();
    for (kind, name, source, data) in rows {
        let put = Change::Put(item(kind, name, source, data.clone()));
        apply(&mut db, Edition::SR5, &put).await.unwrap();
    }
    drop(db);
    pool
}

fn item(kind: &str, name: &str, source: &str, mut data: Value) -> CatalogItem {
    data["name"] = json!(name);
    data["source"] = json!(source);
    CatalogItem {
        kind: kind.to_string(),
        id: name.to_lowercase(),
        name: name.to_string(),
        category: String::new(),
        source: source.to_string(),
        page: String::new(),
        data,
    }
}

fn only(books: &[&str]) -> HouseRules {
    HouseRules {
        books: Some(books.iter().map(|b| b.to_string()).collect()),
        ..Default::default()
    }
}

const GEAR: &str = "gear/gears";

async fn names(pool: &SqlitePool) -> Vec<String> {
    let all = catalog::listed(pool, Edition::SR5, GEAR).await.unwrap();
    all.into_iter().map(|i| i.name).collect()
}

#[tokio::test]
async fn a_layer_changes_its_own_copy() {
    let folder = tempfile::tempdir().unwrap();
    let original = game(
        &folder,
        &[
            (GEAR, "Rope", "SR5", json!({"cost": "5"})),
            (GEAR, "Hook", "SR5", json!({"cost": "3"})),
        ],
    )
    .await;
    let changes = [
        Change::Put(item(GEAR, "Net", "MINE", json!({"cost": "9"}))),
        Change::Put(item(GEAR, "Rope", "SR5", json!({"cost": "6"}))),
        Change::Remove {
            kind: GEAR.to_string(),
            id: "hook".to_string(),
        },
    ];
    let layer = Layer::new(&original, Edition::SR5, &changes, &HouseRules::default())
        .await
        .unwrap();
    assert_eq!(names(&layer.pool).await, ["Rope", "Net"]);
    let (_, rope) = shop::entry(&layer.pool, Edition::SR5, GEAR, "Rope")
        .await
        .unwrap();
    assert_eq!(rope["cost"], "6");
    assert_eq!(names(&original).await, ["Rope", "Hook"]);
}

#[tokio::test]
async fn other_books_are_not_offered_but_can_be_looked_up() {
    let folder = tempfile::tempdir().unwrap();
    let original = game(
        &folder,
        &[
            (GEAR, "Rope", "FAR", json!({"cost": "1"})),
            (GEAR, "Rope", "NEAR", json!({"cost": "2"})),
            (GEAR, "Lamp", "FAR", json!({})),
            (GEAR, "Tape", "", json!({})),
            (GEAR, "Core", "SR5", json!({})),
        ],
    )
    .await;
    // The two ropes need ids of their own.
    let mut near = item(GEAR, "Rope", "NEAR", json!({"cost": "2"}));
    near.id = "rope 2".to_string();
    let far = item(GEAR, "Rope", "FAR", json!({"cost": "1"}));
    let changes = [Change::Put(far), Change::Put(near)];
    let layer = Layer::new(&original, Edition::SR5, &changes, &only(&["NEAR"]))
        .await
        .unwrap();
    let pool = &layer.pool;
    // The core book always counts, and so does what names no book.
    let mut offered = names(pool).await;
    offered.sort();
    assert_eq!(offered, ["Core", "Rope", "Tape"]);
    let list = shop::list(pool, Edition::SR5, GEAR).await.unwrap();
    assert_eq!(list.len(), 3);
    // By name, the one that can be chosen comes first.
    let (_, rope) = shop::entry(pool, Edition::SR5, GEAR, "Rope").await.unwrap();
    assert_eq!(rope["cost"], "2");
    let (_, lamp) = shop::entry(pool, Edition::SR5, GEAR, "Lamp").await.unwrap();
    assert_eq!(lamp.get(UNSELECTED), None);
}

#[tokio::test]
async fn metavariants_go_with_their_own_book() {
    let folder = tempfile::tempdir().unwrap();
    let kind = "metatypes/metatypes";
    let limits = json!({
        "bodmin": "1", "bodmax": "6", "agimin": "1", "agimax": "6", "reamin": "1", "reamax": "6",
        "strmin": "1", "strmax": "6", "wilmin": "1", "wilmax": "6", "logmin": "1", "logmax": "6",
        "intmin": "1", "intmax": "6", "chamin": "1", "chamax": "6", "edgmin": "1", "edgmax": "6",
        "karma": "0", "source": "FAR", "name": "Tall"
    });
    let mut human = limits.clone();
    human["metavariants"] = json!({"metavariant": limits});
    let original = game(&folder, &[(kind, "Human", "SR5", human)]).await;
    let count = async |house: HouseRules| {
        let layer = Layer::new(&original, Edition::SR5, &[], &house);
        let pool = layer.await.unwrap();
        let all = crate::metatypes::list(&pool.pool, Edition::SR5).await;
        all.unwrap().len()
    };
    assert_eq!(count(HouseRules::default()).await, 2);
    assert_eq!(count(only(&[])).await, 1);
    assert_eq!(count(only(&["FAR"])).await, 2);
}

/// Everything that is listed for a choice, by the book it is from.
async fn sources(pool: &SqlitePool, edition: Edition) -> Vec<(String, String)> {
    let mut out = vec![];
    let kinds: Vec<(String,)> =
        sqlx::query_as("SELECT DISTINCT kind FROM catalog WHERE edition = ?")
            .bind(edition.to_string())
            .fetch_all(pool)
            .await
            .unwrap();
    for (kind,) in kinds {
        let all = shop::catalogue(pool, edition, &kind).await.unwrap();
        out.extend(all.into_iter().map(|(l, _)| (l.name, l.source)));
        let all = catalog::listed(pool, edition, &kind).await.unwrap();
        out.extend(all.into_iter().map(|i| (i.name, i.source)));
    }
    let metatypes = crate::metatypes::list(pool, edition).await.unwrap();
    out.extend(metatypes.into_iter().map(|m| {
        let variant = m.limits.metavariant.unwrap_or_default();
        (format!("{:?} {variant}", m.limits.metatype), m.source)
    }));
    if edition == Edition::SR6 {
        let all = crate::sr6::qualities(pool).await.unwrap().offers;
        out.extend(all.into_iter().map(|o| (o.quality.name, o.quality.source)));
    } else {
        let arts = crate::martial_arts::list(pool, edition).await.unwrap();
        let all = arts.arts.into_iter().map(|a| a.item).chain(arts.maneuvers);
        let source = |i: &personafix_core::model::items::OwnedItem| i.field("source").to_string();
        out.extend(all.map(|i| (i.name.clone(), source(&i))));
    }
    if edition == Edition::SR5 {
        let facts = Default::default();
        for stage in crate::life_modules::list(pool, &facts).await.unwrap() {
            out.extend(stage.modules.into_iter().map(|m| (m.name, m.source)));
        }
    }
    out
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn with_the_core_book_alone_every_list_works_and_names_no_other() {
    let game = shop::tests::game().await;
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let all = sources(&game, edition).await;
        let layer = Layer::new(&game, edition, &[], &only(&[])).await.unwrap();
        let mut left = sources(&layer.pool, edition).await;
        let core = core_book(edition);
        let other: Vec<_> = left
            .iter()
            .filter(|(_, s)| !s.is_empty() && *s != core)
            .collect();
        assert_eq!(other, Vec::<&(String, String)>::new(), "{edition}");
        // Nothing of the core book is lost, and nothing is made up.
        // Forms of a metatype that isn't in use go with it, whatever book they name.
        let without = |name: &str| name.starts_with("Other(\"Shapeshifter");
        let mut expected: Vec<_> = all
            .into_iter()
            .filter(|(n, s)| s.is_empty() || (*s == core && !without(n)))
            .collect();
        // Built from parts, a lifestyle needs another book.
        if edition == Edition::SR4 {
            let mut parts = vec![];
            for kind in [
                "comforts",
                "costs",
                "entertainments",
                "necessities",
                "neighborhoods",
            ]
            .into_iter()
            .chain(["safehousecosts", "securities"])
            {
                let kind = format!("lifestyles/{kind}");
                let all = shop::catalogue(&game, edition, &kind).await.unwrap();
                parts.extend(all.into_iter().map(|(l, _)| (l.name, l.source)));
                let all = catalog::listed(&game, edition, &kind).await.unwrap();
                parts.extend(all.into_iter().map(|i| (i.name, i.source)));
            }
            for part in parts {
                let at = expected.iter().position(|e| *e == part).unwrap();
                expected.remove(at);
            }
        }
        expected.sort();
        left.sort();
        let lost: Vec<_> = expected.iter().filter(|e| !left.contains(e)).collect();
        assert_eq!(lost, Vec::<&(String, String)>::new(), "{edition}");
        assert_eq!(left.len(), expected.len(), "{edition}");
    }
}

/// The tables for building one name no book, but their rules are in one.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn sr4_lifestyles_from_parts_need_their_book() {
    let original = shop::tests::game().await;
    let draft = shop::tests::human(Edition::SR4);
    for (books, there) in [(["RC"], true), (["AR"], false)] {
        let house = only(&books);
        let layer = Layer::new(&original, Edition::SR4, &[], &house);
        let pool = layer.await.unwrap();
        let home = crate::homes::plan(&pool.pool, &draft, Default::default()).await;
        assert_eq!(home.is_ok(), there);
        if let Err(e) = home {
            assert!(e.to_string().contains("needs RC"), "{e}");
        }
        let plain = catalog::listed(&pool.pool, Edition::SR4, "lifestyles/lifestyles");
        assert!(plain.await.unwrap().iter().any(|l| l.name == "Middle"));
    }
}
