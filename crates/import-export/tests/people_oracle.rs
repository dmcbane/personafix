//! Contacts, reputation and accounts of Chummer's characters, against what their files say.

mod common;

use personafix_core::ledger::{accounts, events::LedgerEvent, projection::project};
use personafix_core::model::{
    character::CharacterBase,
    edition::Edition,
    items::OwnedItem,
    people::{Standing, Week},
    qualities::Quality,
};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use personafix_data::homes;
use personafix_import_export::{
    export::{people::Career, sr5::export_played},
    people, sr5,
};
use serde_json::Value;

fn each<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match &root[list][item] {
        Value::Null => vec![],
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    }
}

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node[field].as_str().unwrap_or_default()
}

async fn all() -> Vec<common::Save> {
    let mut saves = common::sr4_saves("").await;
    saves.extend(common::sr5_saves().await);
    saves
}

/// Fields of a contact in the files that only say how it is shown.
const LOOKS: [&str; 7] = [
    "colour",
    "notesColor",
    "guid",
    "mainmugshotindex",
    "groupenabled",
    "readonly",
    "mugshots",
];

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn every_field_of_every_contact_comes_through() {
    let (mut contacts, mut fields) = (0, 0);
    for (name, raw, base) in all().await {
        let saved = each(&raw, "contacts", "contact");
        assert_eq!(saved.len(), base.contacts.len(), "{name}");
        for (saved, ours) in saved.into_iter().zip(&base.contacts) {
            let brought = |q: &Quality| q.id == ours.brought_by;
            assert!(ours.brought_by.is_empty() || base.qualities.iter().any(brought));
            contacts += 1;
            for (field, value) in saved.as_object().unwrap() {
                let value = value.as_str().unwrap_or_default();
                if value.is_empty() || LOOKS.contains(&field.as_str()) {
                    continue;
                }
                fields += 1;
                let flag = |on: bool| if on { "True" } else { "False" }.to_string();
                let mine = match field.as_str() {
                    "name" => ours.name.clone(),
                    "role" => ours.archetype.clone(),
                    "connection" => ours.connection.to_string(),
                    // A quality set it since, which the file has as an improvement.
                    "loyalty" if ours.fixed_loyalty > 0 => {
                        assert_eq!(ours.loyalty, ours.fixed_loyalty, "{name}");
                        continue;
                    }
                    "loyalty" => ours.loyalty.to_string(),
                    "membership" => ours.reach.members.to_string(),
                    "areaofinfluence" => ours.reach.area.to_string(),
                    "magicalresources" => ours.reach.magic.to_string(),
                    "matrixresources" => ours.reach.matrix.to_string(),
                    "type" if ours.enemy => "Enemy".to_string(),
                    "type" if ours.pet => "Pet".to_string(),
                    "type" => "Contact".to_string(),
                    "location" => ours.location.clone(),
                    "metatype" => ours.metatype.clone(),
                    "gender" | "sex" => ours.gender.clone(),
                    "age" => ours.age.clone(),
                    "contacttype" => ours.relation.clone(),
                    "preferredpayment" => ours.payment.clone(),
                    "hobbiesvice" => ours.hobby.clone(),
                    "personallife" => ours.personal_life.clone(),
                    "groupname" => ours.group_name.clone(),
                    "file" | "relative" => ours.file.clone(),
                    "notes" => ours.notes.clone(),
                    "free" if value == "False" && !ours.brought_by.is_empty() => continue,
                    "group" if value == "False" && !ours.brought_by.is_empty() => continue,
                    "free" => flag(ours.free),
                    "family" => flag(ours.family),
                    "blackmail" => flag(ours.blackmail),
                    "group" | "mademan" => flag(ours.group),
                    other => panic!("{name}: {other} isn't read"),
                };
                assert_eq!(mine, value, "{name}: {field}");
            }
        }
    }
    println!("{contacts} contacts, {fields} fields");
    assert!(contacts == 150 && fields > 900);
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn contacts_and_careers_survive_an_export() {
    let pool = common::pool().await;
    for (name, raw, base) in common::sr5_saves().await {
        let mut events = people::career(&raw).unwrap();
        events.push(LedgerEvent::WeekSaved {
            week: Week {
                year: 2079,
                week: 12,
                notes: "Met <Mr. Johnson> & co".to_string(),
            },
        });
        events.push(LedgerEvent::StreetCredBurned { points: 2 });
        let career = Career {
            events: &events,
            written: &[],
        };
        let xml = export_played(
            &base,
            &Default::default(),
            &career,
            &Default::default(),
            &pool,
        )
        .await;
        let chum = sr5::parse_str(&xml.unwrap().xml).unwrap();
        let back = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
        assert_eq!(back.contacts, base.contacts, "{name}");
        let again = people::career(&chum.raw).unwrap();
        let sheet = |base: &CharacterBase, events: &[LedgerEvent]| {
            let c = project(base, events, &SR5Rules);
            let left = c.total_karma_earned - c.total_karma_spent;
            (left, c.nuyen, c.people)
        };
        assert_eq!(sheet(&base, &events), sheet(&back, &again), "{name}");
        // Those without an entry have no day, and come first.
        let lines = |events| {
            let all = accounts::of(events, &[]).lines.into_iter();
            let all = all.map(|l| (l.date, l.reason, l.karma, l.nuyen, l.refund));
            let mut all: Vec<_> = all.collect();
            all.sort();
            all
        };
        assert_eq!(lines(&events), lines(&again), "{name}");
    }
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn entries_come_to_the_karma_and_nuyen_of_the_file() {
    let (mut files, mut entries, mut undivided) = (0, 0, vec![]);
    for (name, raw, base) in all().await {
        let rules: &dyn CharacterRules = match base.edition {
            Edition::SR4 => &SR4Rules,
            _ => &SR5Rules,
        };
        let events = people::career(&raw).unwrap();
        let c = project(&base, &events, rules);
        let accounts = accounts::of(&events, &[]);
        let saved = each(&raw, "expenses", "expense");
        let number = |node: &Value, field: &str| text(node, field).parse::<f64>().unwrap_or(0.0);
        if text(&raw, "created") == "True" {
            let left = c.total_karma_earned - c.total_karma_spent;
            assert_eq!(f64::from(left), number(&raw, "karma"), "{name}");
            assert_eq!(c.nuyen as f64, number(&raw, "nuyen").floor(), "{name}");
            files += 1;
            // Every entry is there with its day, and what they come to is what was saved.
            for e in &saved {
                let line = accounts.lines.iter().find(|l| {
                    let amount = l.karma as f64 + l.nuyen as f64;
                    l.date == people::iso(text(e, "date"))
                        && l.reason == text(e, "reason")
                        && amount == number(e, "amount")
                });
                assert!(line.is_some() || number(e, "amount") == 0.0, "{name}: {e}");
                entries += 1;
            }
            if !saved.is_empty() && accounts.lines.iter().any(|l| l.date.is_empty()) {
                undivided.push(name.clone());
            }
            let earned = saved.iter().filter(|e| {
                text(e, "type") == "Karma"
                    && text(e, "refund") != "True"
                    && number(e, "amount") > 0.0
            });
            let earned: f64 = earned.map(|e| number(e, "amount")).sum();
            assert_eq!(f64::from(c.people.career_karma), earned, "{name}");
        } else {
            assert!(saved.is_empty(), "{name}");
        }
        for (what, field) in [
            (Standing::StreetCred, "streetcred"),
            (Standing::PublicAwareness, "publicawareness"),
            (Standing::Notoriety, "notoriety"),
        ] {
            let set: i32 = events
                .iter()
                .map(|e| match e {
                    LedgerEvent::ReputationChanged { what: of, by, .. } if *of == what => *by,
                    _ => 0,
                })
                .sum();
            assert_eq!(f64::from(set), number(&raw, field), "{name}: {field}");
        }
    }
    println!("{files} files, {entries} entries; not in balance: {undivided:?}");
    assert!(files > 100 && entries > 200);
}

/// Lifestyles whose price in the file isn't what the data asks for today.
const OTHER_PRICES: [(&str, &str); 5] = [
    ("Gentle Earthquake", "50 for a level, which only Street has"),
    ("Mittens Chargen", "gremlins gave back 1,600, now 600"),
    ("Ocelot2.0", "50 for a level, which only Street has"),
    ("Popstar", "50 for a level, which only Street has"),
    ("Skink", "50 for a level, which only Street has"),
];

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn lifestyles_come_through_and_can_be_planned_again() {
    let pool = common::pool().await;
    let (mut homes, mut qualities, mut other) = (0, 0, vec![]);
    for (name, raw, base) in all().await {
        let saved = each(&raw, "lifestyles", "lifestyle");
        let draft = common::as_draft(&base);
        let mine: Vec<_> = draft
            .items
            .iter()
            .filter(|i| i.file() == "lifestyles")
            .collect();
        assert_eq!(saved.len(), mine.len(), "{name}");
        for (was, home) in saved.into_iter().zip(mine) {
            homes += 1;
            let mut listed = each(was, "lifestylequalities", "lifestylequality");
            listed.extend(each(was, "freegrids", "lifestylequality"));
            let names: Vec<_> = listed.iter().map(|q| text(q, "name")).collect();
            let got: Vec<_> = home.children.iter().map(|q| q.name.as_str()).collect();
            assert_eq!(names, got, "{name}");
            assert_eq!(text(was, "notes"), home.field("notes"), "{name}");
            qualities += names.len();

            // SR4's are all of the plain kind, which isn't made of parts.
            if draft.edition == Edition::SR4 {
                assert!(matches!(text(was, "type"), "" | "Standard"), "{name}");
                continue;
            }
            let plan = homes::plan_of(&pool, draft.edition, home).await.unwrap();
            let again = homes::plan(&pool, &draft, plan).await.unwrap();
            for field in [
                "area",
                "comforts",
                "security",
                "roommates",
                "months",
                "cost",
            ] {
                assert_eq!(text(was, field), again.item.field(field), "{name}: {field}");
            }
            assert_eq!(again.problems, Vec::<String>::new(), "{name}");
            assert!(again.points <= again.most.unwrap(), "{name}");
            let price = draft.item_costs()[&home.id];
            if (price - again.cost).abs() > 0.01 {
                other.push(name.clone());
            }
        }
    }
    println!("{homes} lifestyles with {qualities} qualities");
    assert_eq!(other, OTHER_PRICES.map(|(name, _)| name));
    assert!(homes == 193 && qualities == 92);
}

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn lifestyles_survive_an_export() {
    type Said = (String, String, bool, String);
    let said = |home: &OwnedItem| {
        let fields = [
            "baselifestyle",
            "type",
            "cost",
            "months",
            "roommates",
            "percentage",
            "area",
            "comforts",
            "security",
            "bonuslp",
            "notes",
            "city",
            "district",
            "borough",
            "trustfund",
        ];
        let fields = fields.map(|f| home.field(f).to_string());
        let quality = |q: &OwnedItem| -> Said {
            let lp = q.field("lp").to_string();
            (q.name.clone(), q.choice.clone(), q.included, lp)
        };
        let qualities: Vec<Said> = home.children.iter().map(quality).collect();
        (home.id.clone(), home.name.clone(), fields, qualities)
    };
    let pool = common::pool().await;
    let mut checked = 0;
    for (name, _, mut base) in common::sr5_saves().await {
        // One built here, with a level raised and the first few qualities of every sort.
        let draft = common::as_draft(&base);
        let mut wanted = homes::Plan {
            name: "Loft <2> & co".to_string(),
            base: "Medium".to_string(),
            levels: [("Comforts".to_string(), 1)].into(),
            roommates: 2,
            split: true,
            months: 3,
            notes: "Third floor".to_string(),
            city: "Boston & Sprawl".to_string(),
            district: "North".to_string(),
            borough: "Docks".to_string(),
            ..Default::default()
        };
        let empty = homes::plan(&pool, &draft, wanted.clone()).await.unwrap();
        for sort in [
            "Positive",
            "Negative",
            "Contracts",
            "Entertainment - Asset",
            "Entertainment - Outing",
        ] {
            let fits = empty.extras.iter().filter(|e| e.category == sort);
            wanted.qualities.extend(fits.take(3).map(|e| homes::Chosen {
                id: e.id.clone(),
                choice: if e.open { "Mine" } else { "" }.to_string(),
                nuyen: e.either,
                ..Default::default()
            }));
        }
        let mut built = homes::plan(&pool, &draft, wanted).await.unwrap();
        built.item.id = uuid::Uuid::new_v4().to_string();
        base.items.push(built.item.clone());

        let career = Career {
            events: &[],
            written: &[],
        };
        let xml = export_played(
            &base,
            &Default::default(),
            &career,
            &Default::default(),
            &pool,
        )
        .await;
        let chum = sr5::parse_str(&xml.unwrap().xml).unwrap();
        let back = sr5::map::import_sr5(&chum, &pool, "c", "id").await.unwrap();
        let homes_of = |base: &CharacterBase| -> Vec<OwnedItem> {
            let all = base.items.iter().filter(|i| i.file() == "lifestyles");
            all.cloned().collect()
        };
        let (ours, theirs) = (homes_of(&base), homes_of(&back));
        let all = |homes: &[OwnedItem]| homes.iter().map(said).collect::<Vec<_>>();
        assert_eq!(all(&ours), all(&theirs), "{name}");
        let costs = |base: &CharacterBase| {
            let costs = common::as_draft(base).item_costs();
            homes_of(base)
                .iter()
                .map(|h| costs[&h.id].round())
                .collect::<Vec<_>>()
        };
        assert_eq!(costs(&base), costs(&back), "{name}");
        for (a, b) in ours.iter().zip(&theirs) {
            let a = homes::plan_of(&pool, Edition::SR5, a).await.unwrap();
            assert_eq!(
                a,
                homes::plan_of(&pool, Edition::SR5, b).await.unwrap(),
                "{name}"
            );
            checked += 1;
        }
    }
    assert!(checked > 60);
}
