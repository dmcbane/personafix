use super::*;
use crate::catalog::{entry, identify};
use crate::custom::{self, Folder};
use crate::layer::apply;
use serde_json::json;
use tempfile::TempDir;

/// A few entries in a file of their own.
pub(crate) async fn data(edition: Edition) -> (TempDir, SqlitePool) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("original.db");
    let url = format!("sqlite:{}?mode=rwc", file.display());
    let pool = SqlitePool::connect(&url).await.unwrap();
    crate::MIGRATOR.run(&pool).await.unwrap();
    let mut db = pool.acquire().await.unwrap();
    for (kind, data) in [
        (
            "books/books",
            json!({"id": "book", "name": "Book of Toys", "code": "TOY"}),
        ),
        (
            "gear/gears",
            json!({"id": "G1", "name": "Big Rope", "cost": "FixedValues(10,20)", "avail": "2", "rating": "4",
                "source": "TOY", "page": "7", "bonus": {"composure": "Rating",
                "disablequality": "12345678-aaaa-bbbb-cccc-1234567890ab"}}),
        ),
        (
            "gear/gears",
            json!({"id": "G2", "name": "Rope", "cost": "5", "rating": "0"}),
        ),
        (
            "gear/gears",
            json!({"id": "G3", "name": "Lamp", "cost": "9", "rating": "0"}),
        ),
        (
            "qualities/qualities",
            json!({"id": "12345678-AAAA-bbbb-cccc-1234567890ab", "name": "Glow"}),
        ),
        ("gear/categories", json!("Ropes")),
        (
            "armor/armors",
            json!({"id": "A1", "name": "Rope Vest", "armor": "2"}),
        ),
    ] {
        let (name, id) = identify(kind, &data).unwrap();
        let put = Change::Put(entry(kind, id, name, data));
        apply(&mut db, edition, &put).await.unwrap();
    }
    drop(db);
    (folder, pool)
}

fn folder(files: &[(&str, &str)]) -> (TempDir, Folder) {
    let dir = tempfile::tempdir().unwrap();
    for (name, content) in files {
        std::fs::write(dir.path().join(name), content).unwrap();
    }
    let read = custom::read(dir.path()).unwrap();
    (dir, read)
}

async fn brought(pool: &SqlitePool, files: &[(&str, &str)]) -> Brought {
    let (_dir, folder) = folder(files);
    let changes = custom::changes(pool, Edition::SR5, &[folder])
        .await
        .unwrap();
    Brought {
        id: "mine".to_string(),
        name: "Mine".to_string(),
        changes: changes.0,
    }
}

const FILES: [(&str, &str); 3] = [
    (
        "override_gear.json",
        r#"{"gears": [{"id": "G1", "name": "Big Rope", "cost": "12", "rating": "4"}]}"#,
    ),
    (
        "custom_gear.json",
        r#"{"gears": [{"id": "own", "name": "Rope of Mine", "cost": "1"}]}"#,
    ),
    (
        "amend_gear.xml",
        "<c><gears><gear amendoperation=\"remove\"><name>Lamp</name></gear></gears></c>",
    ),
];

#[tokio::test]
async fn names_are_searched_and_filtered() {
    let (_dir, pool) = data(Edition::SR5).await;
    let find = async |query: Query, folders: &[Brought]| {
        search(&pool, Edition::SR5, &query, folders).await.unwrap()
    };
    let names = |f: &Found| -> Vec<String> { f.entries.iter().map(|e| e.name.clone()).collect() };
    let text = |text: &str| Query {
        text: text.to_string(),
        ..Default::default()
    };
    let ropes = find(text("rope"), &[]).await;
    // What it is called exactly, then what starts with it.
    assert_eq!(names(&ropes), ["Rope", "Rope Vest", "Ropes", "Big Rope"]);
    assert_eq!(ropes.total, 4);
    let kinds: Vec<(&str, usize)> = (ropes.kinds.iter()).map(|k| (&*k.label, k.count)).collect();
    assert_eq!(kinds, [("Armor", 1), ("Gear", 2), ("Gear: categories", 1)]);

    let armor = Query {
        kind: "armor/armors".to_string(),
        ..text("rope")
    };
    let armor = find(armor, &[]).await;
    assert_eq!(
        (names(&armor), armor.kinds.len()),
        (vec!["Rope Vest".to_string()], 3)
    );
    let book = Query {
        book: "TOY".to_string(),
        ..text("ROPE big")
    };
    assert_eq!(names(&find(book, &[]).await), ["Big Rope"]);

    let mine = brought(&pool, &FILES).await;
    let own = Query {
        folder: "mine".to_string(),
        ..Default::default()
    };
    let own = find(own, &[mine]).await;
    let own: Vec<_> = (own.entries.iter())
        .map(|e| (e.name.as_str(), e.changed, e.removed, e.from.as_str()))
        .collect();
    assert_eq!(
        own,
        [
            ("Big Rope", true, false, "Mine"),
            ("Lamp", true, true, "Mine"),
            ("Rope of Mine", false, false, "Mine"),
        ]
    );
}

#[tokio::test]
async fn an_entry_is_explained() {
    let (_dir, pool) = data(Edition::SR5).await;
    let mine = brought(&pool, &FILES).await;
    let told = async |id: &str, folder: Option<&Brought>| {
        explain(&pool, Edition::SR5, "gear/gears", id, folder).await
    };
    let rope = told("g1", None).await.unwrap();
    assert_eq!((&*rope.kind, rope.book.as_str()), ("Gear", "Book of Toys"));
    let facts = |e: &Explained| -> Vec<(Said, Said, Option<Said>)> {
        let all = e.facts.iter();
        all.map(|f| (f.label.clone(), f.value.clone(), f.was.clone()))
            .collect()
    };
    let fact = |l: &str, v: &str, w: Option<&str>| {
        let said = |text: &str| Said::untranslated(text);
        (said(l), said(v), w.map(said))
    };
    assert_eq!(
        facts(&rope),
        [
            fact("Availability", "2", None),
            fact("Price", "10, 20, by rating", None),
            fact("Rating", "4", None),
        ]
    );
    assert_eq!(
        rope.meaning.does,
        [
            "Composure: +1 die (at 4: Composure: +4 dice)",
            "Switches a quality off: Glow",
        ]
    );
    assert_eq!(rope.meaning.not, Vec::<String>::new());

    let changed = told("g1", Some(&mine)).await.unwrap();
    assert!(changed.entry.changed);
    assert_eq!(
        facts(&changed),
        [
            fact("Availability", "", Some("2")),
            fact("Price", "12", Some("10, 20, by rating")),
            fact("Rating", "4", None),
        ]
    );
    assert!(told("g3", Some(&mine)).await.unwrap().entry.removed);
    assert!(told("g2", Some(&mine)).await.is_err());
    assert!(told("nothing", None).await.is_err());
}
