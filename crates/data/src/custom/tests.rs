use super::*;
use crate::{layer::apply, xml::parse_xml};
use serde_json::json;
use tempfile::TempDir;

/// The same few entries in every edition, and the folder of their file.
async fn data() -> (TempDir, SqlitePool) {
    let folder = tempfile::tempdir().unwrap();
    let url = format!(
        "sqlite:{}?mode=rwc",
        folder.path().join("original.db").display()
    );
    let pool = SqlitePool::connect(&url).await.unwrap();
    crate::MIGRATOR.run(&pool).await.unwrap();
    let mut db = pool.acquire().await.unwrap();
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        for (kind, id, data) in [
            (
                "weapons/weapons",
                "a1",
                json!({"id": "A1", "name": "Pea Shooter", "cost": "10"}),
            ),
            (
                "weapons/weapons",
                "b2",
                json!({"id": "B2", "name": "Water Gun", "cost": "20"}),
            ),
            ("weapons/categories", "toys", json!("Toys")),
            ("gear/gears", "rope", json!({"name": "Rope"})),
            ("gear/gears", "rope~2", json!({"name": "Rope", "cost": "2"})),
        ] {
            let (name, _) = identify(kind, &data).unwrap();
            let put = Change::Put(entry(kind, id.to_string(), name, data));
            apply(&mut db, edition, &put).await.unwrap();
        }
    }
    drop(db);
    (folder, pool)
}

fn folder(name: &str, files: &[(&str, &str)]) -> (TempDir, Folder) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::create_dir(&path).unwrap();
    for (name, content) in files {
        std::fs::write(path.join(name), content).unwrap();
    }
    let read = read(&path).unwrap();
    assert_eq!(read.problems, Vec::<String>::new());
    (dir, read)
}

/// The entries of a kind with these folders on top.
async fn with(
    pool: &SqlitePool,
    edition: Edition,
    folders: &[Folder],
    kind: &str,
) -> DataResult<(Vec<CatalogItem>, Vec<Report>)> {
    let (changes, reports) = changes(pool, edition, folders).await?;
    let layer = Layer::new(pool, edition, &changes, &HouseRules::default()).await?;
    Ok((everything(&layer.pool, edition, kind).await?, reports))
}

fn named(all: &[CatalogItem]) -> Vec<(&str, &str)> {
    all.iter()
        .map(|i| (i.id.as_str(), i.name.as_str()))
        .collect()
}

#[test]
fn many_entries_of_one_name_get_their_ids_quickly() {
    let row = |_| Row {
        kind: "gear/gears".to_string(),
        old: None,
        data: json!({"name": "Rope"}),
    };
    let table = || Table {
        before: vec![],
        rows: (0..1_000).map(row).collect(),
    };
    let changes = table().changes(&mut Work(20_000)).unwrap();
    let ids: HashSet<&str> = changes
        .iter()
        .map(|c| match c {
            Change::Put(item) => item.id.as_str(),
            Change::Remove { id, .. } => id,
        })
        .collect();
    assert_eq!(ids.len(), 1_000);
    assert!(ids.contains("rope~1000"));
    assert!(table().changes(&mut Work(500)).is_err());
}

#[test]
fn rebuilding_a_file_costs_what_is_in_it() {
    let costs = |data: Value, work: usize| {
        let mut table = Table {
            before: vec![],
            rows: vec![Row {
                kind: "gear/gears".to_string(),
                old: None,
                data,
            }],
        };
        let changes = parse_xml("<chummer/>").unwrap();
        let (mut work, mut room) = (Work(work), Work(0));
        let report = &mut Report::default();
        table.amend("gear", &changes, &mut work, &mut room, report)
    };
    assert!(costs(json!({"name": "A"}), 5_000).is_ok());
    assert!(costs(json!({"name": "A".repeat(10_000)}), 5_000).is_err());
    let attributes = (0..100).map(|n| (format!("@a{n}"), json!("")));
    assert!(costs(Value::Object(attributes.collect()), 5_000).is_err());
}

#[tokio::test]
async fn folders_checked_together_share_their_work() {
    let (_file, pool) = data().await;
    let content = "<chummer><weapons><weapon><name>Rubber Band</name><cost>3</cost></weapon>\
                   </weapons></chummer>";
    let (_a, one) = folder("One", &[("custom_weapons.xml", content)]);
    let (_b, two) = folder("Two", &[("custom_weapons.xml", content)]);
    let mut budget = Budget::default();
    let all = std::slice::from_ref(&one);
    let within = check_within(&pool, Edition::SR5, all, &mut budget).await;
    assert_eq!(within.unwrap()[0].applied, 1);
    let cost = WORK - budget.work.0;
    assert!(cost > 0);
    for (work, fits) in [(2 * cost + 1, true), (2 * cost - 1, false)] {
        let mut budget = Budget {
            work: Work(work),
            ..Budget::default()
        };
        let all = [one.clone(), two.clone()];
        let done = check_within(&pool, Edition::SR5, &all, &mut budget).await;
        assert_eq!(done.is_ok(), fits);
        if let Err(e) = done {
            assert!(e.to_string().contains("one by one"), "{e}");
        }
    }
    // Alone it is told what is wrong with it.
    let mut budget = Budget {
        work: Work(cost - 1),
        ..Budget::default()
    };
    let told = check_within(&pool, Edition::SR5, all, &mut budget).await;
    let told = told.unwrap_err().to_string();
    assert!(told.contains("One: this is too much work"), "{told}");
}

#[test]
fn many_folders_share_one_limit() {
    let all = tempfile::tempdir().unwrap();
    for n in 0..3 {
        let inside = all.path().join(format!("{n}"));
        std::fs::create_dir(&inside).unwrap();
        let content = format!("<chummer>{}</chummer>", "<a/>".repeat(200_000));
        std::fs::write(inside.join("custom_gear.xml"), content).unwrap();
        assert_eq!(read(&inside).unwrap().problems, Vec::<String>::new());
    }
    let told = find(all.path()).unwrap_err().to_string();
    assert!(told.contains("one by one"), "{told}");

    let all = tempfile::tempdir().unwrap();
    for n in 0..101 {
        std::fs::create_dir(all.path().join(format!("{n}"))).unwrap();
        std::fs::write(all.path().join(format!("{n}/custom_gear.xml")), "<c/>").unwrap();
    }
    let told = find(all.path()).unwrap_err().to_string();
    assert!(told.contains("one by one"), "{told}");
}

#[tokio::test]
async fn long_names_of_groups_and_too_many_elements_are_refused() {
    let (_file, pool) = data().await;
    let tag = "g".repeat(10_000);
    let xml = format!("<chummer><{tag}><x><name>A</name></x></{tag}></chummer>");
    let json = format!("{{\"{tag}\": [{{\"name\": \"A\"}}]}}");
    let (_dir, folder) = folder("Long", &[("custom_gear.json", &json)]);
    let (changes, reports) = changes(&pool, Edition::SR5, &[folder]).await.unwrap();
    assert_eq!(changes.len(), 0);
    assert!(reports[0].problems[0].len() < 1_000);

    let many = format!("<chummer>{}</chummer>", "<a/>".repeat(600_000));
    let attributes: String = (0..2_000).map(|n| format!("a{n}='>' ")).collect();
    for content in [many, format!("<chummer><a {attributes}/></chummer>")] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("custom_gear.xml"), content).unwrap();
        let problems = read(dir.path()).unwrap().problems;
        assert!(problems[0].contains("too many"), "{problems:?}");
    }
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("custom_gear.xml"), &xml).unwrap();
    let problems = read(dir.path()).unwrap().problems;
    assert!(problems[0].contains("name of an element"), "{problems:?}");
}

#[tokio::test]
async fn files_replace_add_and_amend_in_this_order() {
    let (_file, pool) = data().await;
    let (_dir, folder) = folder(
        "Mine",
        &[
            (
                "amend_weapons.xml",
                "<chummer><weapons><weapon><name>Rubber Band</name><cost>3</cost></weapon>\
                 </weapons></chummer>",
            ),
            (
                "custom_weapons.xml",
                "<chummer><weapons><weapon><id>C3</id><name>Rubber Band</name><cost>1</cost></weapon>\
                 <weapon><id>a1</id><name>Copy</name></weapon></weapons>\
                 <categories><category>Toys</category><category>Home made</category></categories>\
                 </chummer>",
            ),
            (
                "override_weapons.xml",
                "<chummer><weapons><weapon><id>B2</id><name>Big Water Gun</name></weapon>\
                 <weapon><id>zz</id><name>None</name></weapon></weapons></chummer>",
            ),
        ],
    );
    let folders = [folder];
    let (weapons, reports) = with(&pool, Edition::SR5, &folders, "weapons/weapons")
        .await
        .unwrap();
    assert_eq!(
        named(&weapons),
        [
            ("a1", "Pea Shooter"),
            ("b2", "Big Water Gun"),
            ("c3", "Rubber Band")
        ]
    );
    assert_eq!(weapons[1].data.get("cost"), None);
    assert_eq!(weapons[2].data["cost"], "3");
    assert_eq!(reports[0].applied, 4);
    let told = [
        "override_weapons.xml: weapons: there is no None to replace",
        "custom_weapons.xml: weapons: Copy is there already",
        "custom_weapons.xml: categories: Toys is there already",
    ];
    assert_eq!(reports[0].idle, told);
    assert!(reports[0].problems.is_empty());
    let (kinds, _) = with(&pool, Edition::SR5, &folders, "weapons/categories")
        .await
        .unwrap();
    assert_eq!(kinds.len(), 2);
    // The original is as it was.
    let weapons = everything(&pool, Edition::SR5, "weapons/weapons")
        .await
        .unwrap();
    assert_eq!(
        named(&weapons),
        [("a1", "Pea Shooter"), ("b2", "Water Gun")]
    );
}

#[tokio::test]
async fn sr4_entries_are_found_by_name_and_keep_their_place() {
    let (_file, pool) = data().await;
    let (_dir, folder) = folder(
        "Four",
        &[
            (
                "override1_gear.xml",
                "<c><gears><gear><name>Rope</name><cost>5</cost></gear></gears></c>",
            ),
            (
                "custom_x_gear.xml",
                "<c><gears><gear><name>String</name></gear></gears></c>",
            ),
        ],
    );
    let (gear, reports) = with(&pool, Edition::SR4, &[folder], "gear/gears")
        .await
        .unwrap();
    assert_eq!(
        named(&gear),
        [("rope", "Rope"), ("rope~2", "Rope"), ("string", "String")]
    );
    assert_eq!(
        (&gear[0].data["cost"], &gear[1].data["cost"]),
        (&json!("5"), &json!("2"))
    );
    assert_eq!(
        reports[0],
        Report {
            applied: 2,
            ..Default::default()
        }
    );
}

#[tokio::test]
async fn json_works_in_every_edition() {
    let (_file, pool) = data().await;
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let (_dir, folder) = folder(
            "Json",
            &[
                (
                    "custom_weapons.json",
                    r#"{"weapons": [{"name": "Rubber Band", "cost": "1"}, {"cost": "2"}], "categories": "x"}"#,
                ),
                (
                    "override_weapons.json",
                    r#"{"weapons": [{"name": "Pea Shooter", "id": "A1"}]}"#,
                ),
                ("custom_gear.json", r#"{"gears": [{"name": "Tape"}, 5]}"#),
                ("custom_what.json", "{}"),
            ],
        );
        let (weapons, reports) = with(&pool, edition, &[folder], "weapons/weapons")
            .await
            .unwrap();
        assert_eq!(weapons[0].data.get("cost"), None);
        assert_eq!(reports[0].applied, 2, "{:?}", reports[0]);
        assert_eq!(
            reports[0].problems,
            [
                "custom_gear.json: gears: an entry has no name",
                "custom_weapons.json: categories has to be a list of entries",
                "custom_what.json: the game data has no file called what",
            ]
        );
    }
}

#[tokio::test]
async fn xml_is_refused_in_sr6() {
    let (_file, pool) = data().await;
    let (_dir, folder) = folder("Six", &[("custom_gear.xml", "<c/>")]);
    let (_, reports) = changes(&pool, Edition::SR6, &[folder]).await.unwrap();
    assert!(reports[0].problems[0].contains("SR6 only takes JSON"));
}

#[tokio::test]
async fn later_folders_build_on_earlier_ones() {
    let (_file, pool) = data().await;
    let add = "<c><weapons><weapon><name>Rubber Band</name></weapon></weapons></c>";
    let remove = "<c><weapons><weapon amendoperation='remove'><name>Pea Shooter</name></weapon>\
        <weapon><name>Rubber Band</name><cost>1</cost></weapon></weapons></c>";
    let (_a, one) = folder("One", &[("custom_weapons.xml", add)]);
    let (_b, two) = folder("Two", &[("amend_weapons.xml", remove)]);
    let folders = [one, two];
    let (weapons, reports) = with(&pool, Edition::SR5, &folders, "weapons/weapons")
        .await
        .unwrap();
    assert_eq!(
        named(&weapons),
        [("b2", "Water Gun"), ("rubber-band", "Rubber Band")]
    );
    assert_eq!(weapons[1].data["cost"], "1");
    assert_eq!((reports[0].applied, reports[1].applied), (1, 2));
    assert!(reports[1].idle.is_empty());
}

#[test]
fn folders_that_do_not_go_together() {
    let manifest = |id: &str, more: &str| format!("<manifest><guid>{id}</guid>{more}</manifest>");
    let needs =
        "<dependencies><dependency><name>Base</name><guid>b</guid></dependency></dependencies>";
    let not = "<incompatibilities><incompatibility><name>One</name><guid>A</guid>\
        </incompatibility></incompatibilities>";
    let (_one, a) = folder("One", &[("manifest.xml", &manifest("a", needs))]);
    let (_two, b) = folder("Two", &[("manifest.xml", &manifest("b", not))]);
    assert_eq!(clashes(std::slice::from_ref(&a)), ["One needs Base"]);
    assert_eq!(clashes(&[a, b.clone()]), ["Two can't be used with One"]);
    assert!(clashes(&[b]).is_empty());
}

#[test]
fn json_and_elements_are_the_same_data() {
    let xml = "<a x='1'>t<b/><b><c>2</c></b><d y='z'/></a>";
    let json = parse_xml(xml).unwrap().to_json();
    assert_eq!(Node::from_json(&json).to_json(), json);
}

async fn game_data() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

/// Entries are changed as elements and written back, which may not change the others.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_entry_survives_the_way_to_elements_and_back() {
    let pool = game_data().await;
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT name, data_json FROM catalog WHERE edition <> 'SR6'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(rows.len() > 10_000);
    for (name, json) in rows {
        let data: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(Node::from_json(&data).to_json(), data, "{name}");
    }
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn chummers_own_folders_work() {
    let pool = game_data().await;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/chummer5a/Chummer/customdata"
    );
    let folders = find(std::path::Path::new(path)).unwrap();
    let (mut applied, mut idle) = (0, 0);
    let (mut without_effect, mut with_problems, mut refused) = (vec![], vec![], vec![]);
    for folder in &folders {
        let report = check(&pool, Edition::SR5, folder).await.unwrap();
        println!(
            "{}: {} applied, {} idle, {:?}",
            folder.name,
            report.applied,
            report.idle.len(),
            report.problems
        );
        applied += report.applied;
        idle += report.idle.len();
        if report.applied == 0 {
            without_effect.push(&folder.name);
        }
        if !report.problems.is_empty() {
            with_problems.push(&folder.name);
        }
        if report.refused.is_some() {
            refused.push(&folder.name);
        }
    }
    println!(
        "{} folders, {applied} applied, {idle} found nothing",
        folders.len()
    );
    assert_eq!(folders.len(), 57);
    assert_eq!(refused, Vec::<&str>::new());
    // It looks for a weapon among the accessories.
    assert_eq!(without_effect, ["Fixed Nitama Sporter Stats"]);
    // A book it doesn't add, entries with their fields one element too deep, tables taken away.
    let known = [
        "Critter Prices",
        "German Data Changes",
        "Point Priority Chargen",
        "Shadowrun Missions Rules",
    ];
    assert_eq!(with_problems, known);
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn chummer4s_own_folders_work() {
    let pool = game_data().await;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/ChummerGenSR4/bin/data/custom content"
    );
    let folders = find(std::path::Path::new(path)).unwrap();
    assert_eq!(folders.len(), 6);
    for folder in &folders {
        let report = check(&pool, Edition::SR4, folder).await.unwrap();
        println!("{}: {report:#?}", folder.name);
        // Who has added the same book from its pages has everything in it already.
        let there = |p: &Said| p.to_string().ends_with("is there already");
        let known = report.problems.is_empty() && report.idle.iter().all(there);
        assert!((report.applied > 0 || known) && report.refused.is_none());
    }
}

/// Entries without what they should have, or with something else, don't spoil a list.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn poor_entries_do_no_harm_or_are_refused() {
    let pool = game_data().await;
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let kinds: Vec<(String,)> =
            sqlx::query_as("SELECT DISTINCT kind FROM catalog WHERE edition = ?")
                .bind(edition.to_string())
                .fetch_all(&pool)
                .await
                .unwrap();
        for (kind,) in kinds {
            let (file, container) = kind.split_once('/').unwrap();
            let entries = json!([
                {"name": "Bare"},
                {"name": "Odd", "cost": "x", "karma": "lots", "category": {"a": "b"}, "source": 5,
                 "bonus": "?", "required": ["x"], "rating": {}, "bp": null, "mods": "-"},
            ]);
            let text = json!({ container: entries }).to_string();
            let (_dir, folder) = folder("Poor", &[(&format!("custom_{file}.json"), &text)]);
            let report = check(&pool, edition, &folder).await.unwrap();
            if let Some(why) = report.refused {
                println!("{edition} {kind}: {why}");
            }
        }
    }
}

#[test]
fn reports_of_older_versions_can_still_be_read() {
    let old = r#"{"applied":3,"problems":["a.xml: odd"],"idle":["b.xml: idle"],"refused":"no"}"#;
    let old: Report = serde_json::from_str(old).unwrap();
    assert_eq!(old.applied, 3);
    assert_eq!(
        (&*old.problems[0], &*old.idle[0]),
        ("a.xml: odd", "b.xml: idle")
    );
    assert_eq!(old.refused.as_deref(), Some("no"));
    // What is written now comes back with its parts.
    let told = say!("{name} needs {other}", name = "Mine", other = "Yours");
    let new = Report {
        problems: vec![told],
        ..old
    };
    let text = serde_json::to_string(&new).unwrap();
    let again: Report = serde_json::from_str(&text).unwrap();
    assert_eq!(again.problems[0].template(), "{name} needs {other}");
    assert_eq!((again.refused, again.idle), (new.refused, new.idle));
}
