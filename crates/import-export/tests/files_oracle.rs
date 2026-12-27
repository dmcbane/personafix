//! Every character that comes with Chummer: imported, exported, and imported again. Compares the
//! two characters in full, and the two files field by field.

mod common;

use std::collections::BTreeMap;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    character::CharacterBase,
    details::{Details, Extras},
    edition::Edition,
    items::OwnedItem,
};
use personafix_data::catalog::xml_to_json;
use personafix_import_export::{
    condition, details,
    export::{kept::Exported, people::Career, sr4::export_sr4, sr5::export_played},
    people, sr4, sr5,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;

struct Read {
    base: CharacterBase,
    extras: Extras,
    career: Vec<LedgerEvent>,
}

async fn read(xml: &str, edition: Edition, pool: &SqlitePool) -> Read {
    if edition == Edition::SR4 {
        let root = xml_to_json(xml).unwrap();
        let base = sr4::import_sr4(&root, pool, "c", "id").await;
        return with_rest(base.unwrap(), &root);
    }
    let chum = sr5::parse_str(xml).unwrap();
    let base = sr5::map::import_sr5(&chum, pool, "c", "id").await;
    with_rest(base.unwrap(), &chum.raw)
}

fn with_rest(mut base: CharacterBase, root: &Value) -> Read {
    let extras = details::read(root, &mut base.notes);
    let career = people::career(root).unwrap();
    Read {
        base,
        extras,
        career,
    }
}

async fn write(read: &Read, root: &Value, pool: &SqlitePool) -> Exported {
    let condition = condition::read(root, &mut read.base.clone()).unwrap();
    let career = Career {
        events: &read.career,
        written: &[],
    };
    let (base, extras) = (&read.base, &read.extras);
    let made = match base.edition {
        Edition::SR4 => export_sr4(base, &condition, &career, extras, pool).await,
        _ => export_played(base, &condition, &career, extras, pool).await,
    };
    made.unwrap()
}

/// Text that says the same thing in more than one way.
fn plain(text: &str) -> String {
    match text.trim().parse::<f64>() {
        Ok(number) => number.to_string(),
        Err(_) => text.trim().replace("\r\n", "\n"),
    }
}

fn is_id(text: &str) -> bool {
    text.len() == 36 && text.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Each value of a tree by its path, with how often it is there. Leaves out what says nothing.
fn leaves(node: &Value, path: &str, known: &str, out: &mut BTreeMap<(String, String), i32>) {
    match node {
        Value::Object(fields) => {
            for (name, inside) in fields {
                leaves(inside, &format!("{path}/{name}"), known, out);
            }
        }
        Value::Array(all) => all.iter().for_each(|one| leaves(one, path, known, out)),
        Value::Null => {}
        other => {
            let text = match other {
                Value::String(text) => plain(text),
                other => plain(&other.to_string()),
            };
            // Things without an id in the file get a new one each time.
            if text.is_empty() || (is_id(&text) && !known.contains(&text)) {
                return;
            }
            *out.entry((path.to_string(), text)).or_default() += 1;
        }
    }
}

fn differences(before: &Value, after: &Value, known: &str) -> (Vec<String>, Vec<String>) {
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    leaves(before, "", known, &mut a);
    leaves(after, "", known, &mut b);
    let more = |a: &BTreeMap<_, i32>, b: &BTreeMap<_, i32>| {
        let more = a.iter().filter(|(k, n)| b.get(*k).unwrap_or(&0) < *n);
        let line = |((path, text), _): (&(String, String), &i32)| format!("{path} = {text:.60}");
        more.map(line).collect::<Vec<_>>()
    };
    (more(&a, &b), more(&b, &a))
}

/// Values that only say that there is nothing special.
fn says_nothing(value: &str) -> bool {
    matches!(value, "0" | "1" | "False" | "None" | "-1")
}

/// The state of a thing, which files from older versions leave out and the importer has worked out.
/// The rest of what it says is compared as part of the thing itself.
fn adds_nothing(line: &str) -> bool {
    let (path, value) = line.split_once(" = ").unwrap();
    let field = path.rsplit('/').next().unwrap();
    let state = [
        "equipped",
        "included",
        "includedinparent",
        "installed",
        "wirelesson",
        "extra",
        "counttowardslimit",
        "maxrating",
        "mentortype",
        "metagenic",
        "source",
        "page",
    ];
    says_nothing(value) || state.contains(&field) || path.contains("/data/choice1/")
}

async fn round_trip(edition: Edition, files: Vec<(String, Value, Read)>, least: usize) {
    let pool = common::pool().await;
    let show = std::env::var("SHOW_LOSSES").is_ok();
    let (mut wrong, mut lost) = (vec![], BTreeMap::<String, (usize, String)>::new());
    let (mut compared, mut again_wrong) = (0, vec![]);
    let count = files.len();
    for (name, root, first) in files {
        let known = root.to_string();
        let file = write(&first, &root, &pool).await;
        let second = read(&file.xml, edition, &pool).await;

        let (a, b) = (json!(first.base), json!(second.base));
        let mut leaf_count = BTreeMap::new();
        leaves(&a, "", &known, &mut leaf_count);
        compared += leaf_count.len();
        let (mut gone, new) = differences(&a, &b, &known);
        // Weapon mounts have their id in the game data by another name in newer files.
        let moved = |l: &String| l.starts_with("/items/children/children/data/id");
        gone.retain(|l| !(moved(l) && b.to_string().contains(l.rsplit(" = ").next().unwrap())));
        // Entries of the game data come back with fields the first file didn't bother to write.
        let new = new.into_iter().filter(|l| {
            let id = l.contains("/children/children/")
                && (l.contains("/catalog_id") || l.contains("/sourceid"));
            !(id || l.contains("/data/") && adds_nothing(l))
        });
        wrong.extend(gone.iter().map(|l| format!("{name}: lost {l}")));
        wrong.extend(new.map(|l| format!("{name}: new {l}")));
        if first.extras.details != second.extras.details {
            wrong.push(format!("{name}: details"));
        }
        let pictures = |r: &Read| -> Vec<(String, Vec<u8>)> {
            let all = r.extras.portraits.iter();
            all.map(|p| (p.contact_id.clone(), p.data.clone()))
                .collect()
        };
        if pictures(&first) != pictures(&second) {
            wrong.push(format!("{name}: pictures"));
        }
        let (gone, new) = differences(&json!(first.career), &json!(second.career), &known);
        wrong.extend(
            gone.into_iter()
                .chain(new)
                .map(|l| format!("{name}: career {l}")),
        );

        // A second trip must change nothing at all.
        let once_more = write(&second, &root, &pool).await;
        let trees = [&file, &once_more].map(|f| xml_to_json(&f.xml).unwrap());
        let (gone, new) = differences(&trees[0], &trees[1], &known);
        again_wrong.extend(gone.into_iter().chain(new).map(|l| format!("{name}: {l}")));

        let (gone, _) = differences(&root, &trees[0], &known);
        for line in gone
            .into_iter()
            .filter(|l| !says_nothing(l.split_once(" = ").unwrap().1))
        {
            let (path, value) = line.split_once(" = ").unwrap();
            let entry = lost.entry(path.to_string());
            let entry = entry.or_insert_with(|| (0, format!("{name}: {value}")));
            entry.0 += 1;
        }
    }
    println!("{count} characters, {compared} values");
    assert!(count >= least && compared > 1000 * least / 10);
    if show {
        for (path, (n, example)) in &lost {
            println!("{n:6} {path}  {example}");
        }
    }
    let mut kinds: BTreeMap<String, (usize, &str)> = BTreeMap::new();
    for line in &wrong {
        let kind = line
            .split(": ")
            .nth(1)
            .unwrap()
            .split(" = ")
            .next()
            .unwrap();
        kinds.entry(kind.to_string()).or_insert((0, line)).0 += 1;
    }
    assert!(wrong.is_empty(), "{} differences: {kinds:#?}", wrong.len());
    assert!(
        again_wrong.is_empty(),
        "{}",
        again_wrong[..20.min(again_wrong.len())].join("\n")
    );
    let known = known_losses(edition);
    let unknown: Vec<_> = lost
        .keys()
        .filter(|path| !known.contains(&path.as_str()))
        .collect();
    assert!(unknown.is_empty(), "the file no longer has {unknown:#?}");
}

/// What isn't in an exported file, by its path.
fn known_losses(edition: Edition) -> Vec<&'static str> {
    let both = [
        // The version of Chummer that wrote the file.
        "/appversion",
        // Worked out anew by Chummer, from what is there.
        "/attributes/attribute/totalvalue",
        "/attributes/attribute/metatypeaugmax",
        "/initiationgrades/initiationgrade/guid",
        // What undoing an expense would take back, and the id for that.
        "/expenses/expense/guid",
        "/expenses/expense/undo/karmatype",
        "/expenses/expense/undo/nuyentype",
        // Bonuses whose source is gone, and the loss of Essence, which Chummer works out.
        "/improvements/improvement/customid",
        "/improvements/improvement/enabled",
        "/improvements/improvement/improvedname",
        "/improvements/improvement/improvementsource",
        "/improvements/improvement/improvementttype",
        "/improvements/improvement/sourcename",
    ];
    let sr4 = [
        // The same bonuses.
        "/improvements/improvement/aug",
        "/improvements/improvement/customgroup",
        "/improvements/improvement/max",
        // Named after the thing again.
        "/foci/focus/guid",
        "/foci/focus/name",
        // The importer corrects it from the game data.
        "/powers/power/doublecost",
        // Old files have dates in the American form.
        "/expenses/expense/date",
        // Reference and totals; the rating is there.
        "/skills/skill/page",
        "/skills/skill/source",
        "/skills/skill/totalvalue",
        "/skills/skill/ratingmax",
        // Hundredths are all we keep.
        "/totaless",
    ];
    let sr5 = [
        // The same bonuses.
        "/improvements/improvement/condition",
        "/improvements/improvement/custom",
        "/improvements/improvement/customname",
        "/improvements/improvement/unique",
        "/improvements/improvement/val",
        "/expenses/expense/undo/objectid",
        "/expenses/expense/undo/qty",
        // Of Initiative, Essence and Depth, which are kept elsewhere, and of an old file that
        // splits a rating in another way.
        "/attributes/attribute/base",
        "/attributes/attribute/metatypecategory",
        "/attributes/attribute/metatypemax",
        "/attributes/attribute/metatypemin",
        "/attributes/attribute/name",
        "/attributes/attribute/value",
        "/contacts/contact/colour",
        // Older files have a contact's sex where newer ones have the gender.
        "/contacts/contact/sex",
        "/contacts/contact/groupenabled",
        // Points left during creation, which Chummer counts itself.
        "/karma",
        "/nuyen",
        // Older files keep grids apart; they are among the qualities of the lifestyle now.
        "/lifestyles/lifestyle/freegrids/lifestylequality/allowed",
        "/lifestyles/lifestyle/freegrids/lifestylequality/category",
        "/lifestyles/lifestyle/freegrids/lifestylequality/contributetolimit",
        "/lifestyles/lifestyle/freegrids/lifestylequality/cost",
        "/lifestyles/lifestyle/freegrids/lifestylequality/extra",
        "/lifestyles/lifestyle/freegrids/lifestylequality/guid",
        "/lifestyles/lifestyle/freegrids/lifestylequality/id",
        "/lifestyles/lifestyle/freegrids/lifestylequality/lifestylequalitysource",
        "/lifestyles/lifestyle/freegrids/lifestylequality/lifestylequalitytype",
        "/lifestyles/lifestyle/freegrids/lifestylequality/name",
        "/lifestyles/lifestyle/freegrids/lifestylequality/page",
        "/lifestyles/lifestyle/freegrids/lifestylequality/print",
        "/lifestyles/lifestyle/freegrids/lifestylequality/source",
        "/lifestyles/lifestyle/baselifestyle",
        // Ids of ratings, and skills or groups that weren't learned.
        "/newskills/groups/group/id",
        "/newskills/groups/group/name",
        "/newskills/knoskills/skill/guid",
        "/newskills/knoskills/skill/isknowledge",
        "/newskills/knoskills/skill/skillcategory",
        "/newskills/knoskills/skill/suid",
        "/newskills/knoskills/skill/specs/spec/guid",
        "/newskills/skills/skill/buywithkarma",
        "/newskills/skills/skill/guid",
        "/newskills/skills/skill/skillcategory",
        "/newskills/skills/skill/specs/spec/guid",
        "/newskills/skills/skill/suid",
        // Some have the code of the book there.
        "/martialarts/martialart/martialarttechniques/martialarttechnique/page",
        // The empty id.
        "/spirits/spirit/guid",
        // Older files have only the name.
        "/tradition",
        "/tradition/guid",
        "/vehicles/devicerating",
        "/vehicles/vehicle/weaponmounts/weaponmount/weaponmountoptions/weaponmountoption/id",
    ];
    let own: &[&str] = if edition == Edition::SR4 { &sr4 } else { &sr5 };
    both.iter().chain(own).copied().collect()
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn sr4_files_come_back_as_they_were() {
    let saves = common::sr4_saves("").await.into_iter();
    let files = saves.map(|(name, root, base)| {
        let read = with_rest(base, &root);
        (name, root, read)
    });
    round_trip(Edition::SR4, files.collect(), 398).await;
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn sr5_files_come_back_as_they_were() {
    let saves = common::sr5_saves().await.into_iter();
    let files = saves.map(|(name, root, base)| {
        let read = with_rest(base, &root);
        (name, root, read)
    });
    round_trip(Edition::SR5, files.collect(), 34).await;
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn everything_that_can_be_bought_goes_into_a_file() {
    let pool = common::pool().await;
    let (_, root, base) = common::sr4_saves("examples").await.remove(0);
    let mut read = with_rest(base, &root);
    let mut tried = 0;
    for (kind, inside) in [
        ("armor/armors", None),
        ("weapons/weapons", None),
        ("cyberware/cyberwares", None),
        ("bioware/biowares", None),
        ("gear/gears", None),
        ("vehicles/vehicles", None),
        ("lifestyles/lifestyles", None),
        ("martialarts/martialarts", None),
        ("martialarts/maneuvers", None),
        ("critterpowers/powers", None),
        ("metamagic/metamagics", None),
        ("armor/mods", Some("armor/armors")),
        ("weapons/mods", Some("weapons/weapons")),
        ("weapons/accessories", Some("weapons/weapons")),
        ("vehicles/mods", Some("vehicles/vehicles")),
    ] {
        let entries: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, data_json FROM catalog WHERE edition = 'SR4' AND kind = ?",
        )
        .bind(kind)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(!entries.is_empty(), "{kind}");
        tried += entries.len();
        let item = |(name, data): (String, String)| {
            let data: Value = serde_json::from_str(&data).unwrap();
            let rated = data["rating"]
                .as_str()
                .is_some_and(|r| r != "0" && !r.is_empty());
            OwnedItem {
                id: uuid::Uuid::new_v4().to_string(),
                kind: kind.to_string(),
                name,
                rating: rated.into(),
                quantity: 1.0,
                equipped: true,
                data,
                ..Default::default()
            }
        };
        let items: Vec<OwnedItem> = entries.into_iter().map(item).collect();
        read.base.items = match inside {
            None => items,
            Some(outer) => vec![OwnedItem {
                id: uuid::Uuid::new_v4().to_string(),
                kind: outer.to_string(),
                name: "Outer".to_string(),
                quantity: 1.0,
                children: items,
                ..Default::default()
            }],
        };
        let file = write(&read, &root, &pool).await;
        let back = self::read(&file.xml, Edition::SR4, &pool).await.base;
        let names = |base: &CharacterBase| -> Vec<(String, i32, bool)> {
            let list = match inside {
                None => &base.items,
                Some(_) => {
                    &base
                        .items
                        .iter()
                        .find(|i| i.name == "Outer")
                        .unwrap()
                        .children
                }
            };
            let mine = list.iter().filter(|i| i.kind == kind);
            let mut names: Vec<_> = mine.map(|i| (i.id.clone(), i.rating, i.equipped)).collect();
            names.sort();
            names
        };
        assert_eq!(names(&back), names(&read.base), "{kind}");
    }
    println!("{tried} entries");
}

#[test]
fn details_know_all_their_fields() {
    let mut fields = serde_json::to_value(Details::default()).unwrap();
    // These are written with the things they are about.
    assert!(
        fields
            .as_object_mut()
            .unwrap()
            .remove("thing_notes")
            .is_some()
    );
    assert_eq!(fields.as_object().unwrap().len(), 15);
}
