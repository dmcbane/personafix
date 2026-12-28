//! Makes every animal and spirit of the user's own books and compares it with what is printed.
//! That is in the ignored `vendor/sr6-book/expected/`: nothing from the book is here.

use std::collections::BTreeMap;

use personafix_core::{
    engine::{
        expr, sr6,
        sr6_magic::tradition::SPIRIT,
        sr6_matrix::{self, emerged},
    },
    model::{character::ComputedCharacter, edition::Edition},
    rules::{sr6::SR6Rules, traits::CharacterRules},
};
use personafix_data::{
    critters::{self, CritterOption, CritterOrder},
    skills,
};
use serde_json::Value;
use sqlx::SqlitePool;

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .expect("run make migrate")
}

async fn made(pool: &SqlitePool, option: &CritterOption, force: u8) -> ComputedCharacter {
    let mut order = CritterOrder {
        id: option.id.clone(),
        force,
        powers: option.optional.clone(),
        ..Default::default()
    };
    if let Some(most) = force.checked_div(option.force_for_power) {
        order.powers.truncate(most.into());
    }
    let (draft, notes) = critters::build(pool, Edition::SR6, &order).await.unwrap();
    assert!(notes.is_empty(), "{}: {notes:?}", option.name);
    assert!(SR6Rules.validate_creation(&draft).is_empty());
    let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
    c.pools = sr6::pools(&c, &skills::facts(pool, Edition::SR6).await.unwrap());
    sr6::arm(&mut c);
    assert!(c.unapplied.is_empty(), "{}: {:?}", option.name, c.unapplied);
    c
}

/// What the book prints beside the attributes.
fn numbers(c: &ComputedCharacter) -> BTreeMap<&'static str, i64> {
    let sheet = c.sr6.as_ref().unwrap();
    BTreeMap::from([
        ("initiative", c.initiative.into()),
        ("initiativeDice", c.initiative_dice.into()),
        ("minorActions", sheet.minor_actions.into()),
        ("physical", c.physical_condition_monitor.into()),
        ("stun", c.stun_condition_monitor.into()),
        ("defenseRating", sheet.defense_rating.into()),
    ])
}

#[tokio::test]
#[ignore = "needs game_data.db from the user's own books"]
async fn animals_are_as_printed() {
    let pool = game().await;
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vendor/sr6-book/expected/critters.json"
    );
    let text = std::fs::read_to_string(path).unwrap();
    // "known" has what is printed otherwise than its own attributes give, by critter and number.
    let expected: BTreeMap<String, BTreeMap<String, Value>> = serde_json::from_str(&text).unwrap();
    let options = critters::list(&pool, Edition::SR6).await.unwrap();
    let mut wrong = vec![];
    let (mut same, mut seen) = (0, 0);
    let mut ways = std::collections::BTreeSet::new();
    for option in options
        .iter()
        .filter(|o| o.force_for_power == 0 && !o.sprite)
    {
        let c = made(&pool, option, if option.ask.is_empty() { 0 } else { 7 }).await;
        let printed = &expected[&option.name];
        seen += 1;
        for (field, now) in numbers(&c) {
            match printed[field].as_i64() {
                Some(p) if p != now => {
                    wrong.push((option.name.clone(), field.to_string(), p, now));
                }
                Some(_) => same += 1,
                None => {}
            }
        }
        let weapons = &c.sr6.as_ref().unwrap().weapons;
        assert!(!weapons.is_empty(), "{}", option.name);
        // How far it gets is printed for each, and isn't what everyone else has.
        let paces = &c.sr6.as_ref().unwrap().play.paces;
        assert!(!paces.is_empty(), "{}", option.name);
        let unread = c.unapplied.iter().map(|n| n.to_string());
        let unread: Vec<String> = unread.filter(|n| n.contains("how far it gets")).collect();
        assert!(unread.is_empty(), "{unread:?}");
        ways.extend(paces.iter().map(|p| p.way.clone()));
    }
    assert_eq!(seen, expected.len() - 1);
    assert_eq!(
        ways.into_iter().collect::<Vec<_>>(),
        ["", "Flying", "Swimming"]
    );
    let known = expected["known"].iter();
    let known: Vec<(String, String)> = known
        .flat_map(|(name, all)| {
            let all = all.as_array().into_iter().flatten();
            all.map(|f| (name.clone(), f.as_str().unwrap().to_string()))
        })
        .collect();
    let mut found: Vec<_> = wrong.iter().map(|w| (w.0.clone(), w.1.clone())).collect();
    found.sort();
    println!(
        "{same} numbers are as printed, {} aren't: {wrong:?}",
        wrong.len()
    );
    assert_eq!(found, known, "{wrong:?}");
}

#[tokio::test]
#[ignore = "needs game_data.db from the user's own books"]
async fn spirits_are_as_their_formulas_say() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR6).await.unwrap();
    let mut seen = 0;
    for option in options.iter().filter(|o| o.force_for_power > 0) {
        let (json,): (String,) = sqlx::query_as(
            "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = ? AND id = ?",
        )
        .bind(SPIRIT)
        .bind(&option.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let entry: Value = serde_json::from_str(&json).unwrap();
        // Below that some attributes would be less than 1.
        for force in 4..=12 {
            let c = made(&pool, option, force).await;
            let now = numbers(&c);
            let printed = |field: &str| {
                let formula = entry[field].as_str().unwrap().replace('x', "*");
                let score = match field {
                    "initiative" => formula.rsplit_once('+').unwrap().0.trim(),
                    _ => formula.as_str(),
                };
                let value = expr::evaluate(score, &[("F", f64::from(force))]);
                value.unwrap().ceil() as i64
            };
            let name = &option.name;
            assert_eq!(now["initiative"], printed("initiative"), "{name} {force}");
            assert_eq!(
                now["physical"],
                printed("conditionMonitor"),
                "{name} {force}"
            );
            assert_eq!(
                now["defenseRating"],
                printed("defenseRating"),
                "{name} {force}"
            );
            assert_eq!((now["stun"], now["minorActions"]), (0, 3), "{name} {force}");
            seen += 1;
        }
    }
    assert!(seen > 0);
}

/// A sprite's sheet has the numbers that its technomancer sees (p. 191-194).
#[tokio::test]
#[ignore = "needs game_data.db from the user's own books"]
async fn sprites_are_as_their_technomancer_sees_them() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR6).await.unwrap();
    let options: Vec<_> = options.iter().filter(|o| o.sprite).collect();
    assert_eq!(options.len(), 5);
    let facts = skills::facts(&pool, Edition::SR6).await.unwrap();
    let matrix_facts = personafix_data::sr6_matrix::facts(&pool).await.unwrap();
    for option in options {
        let (json,): (String,) = sqlx::query_as(
            "SELECT data_json FROM catalog WHERE edition = 'SR6' AND kind = 'streams/spirits' AND id = ?",
        )
        .bind(&option.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        let entry: Value = serde_json::from_str(&json).unwrap();
        for level in 1..=8 {
            let mut c = made(&pool, option, level).await;
            sr6_matrix::connect(&mut c, &facts, &matrix_facts);
            let name = &option.name;
            assert_eq!(c.unapplied, Vec::<String>::new(), "{name}");
            let printed = |field: &str| {
                let formula = entry[field].as_str().unwrap();
                emerged::formula(formula, level.into()).unwrap()
            };
            let now = (c.initiative, i32::from(c.initiative_dice));
            assert_eq!(now, printed("initiative"), "{name} {level}");
            let boxes = 8 + (i32::from(level) + 1) / 2;
            assert_eq!(i32::from(c.physical_condition_monitor), boxes);
            let matrix = &c.sr6.as_ref().unwrap().matrix;
            let persona = matrix.persona.as_ref().unwrap();
            let fields = ["attack", "sleaze", "dataProcessing", "firewall"];
            for (attribute, field) in persona.attributes.iter().zip(fields) {
                assert_eq!(attribute.value, printed(field).0.max(0), "{name} {field}");
            }
            // Level for the skill and level for the attribute, unless the lower of Attack and
            // Sleaze takes dice.
            let known = matrix.actions.iter().filter(|a| {
                let mut skills = entry["skillList"].as_array().unwrap().iter();
                skills.any(|s| a.test.starts_with(s.as_str().unwrap()))
            });
            assert!(known.clone().count() > 5);
            for action in known {
                let left = (2 * i32::from(level) - action.less).max(0);
                assert_eq!(action.pool, Some(left), "{name} {}", action.name);
            }
        }
    }
}

/// Two racial traits have no description in the books.
#[tokio::test]
#[ignore = "needs game_data.db from the user's own books"]
async fn what_comes_with_a_metatype_is_applied() {
    let pool = game().await;
    let options = personafix_data::sr6::metatypes(&pool).await.unwrap();
    assert!(!options.is_empty());
    let mut draft = {
        let one = critters::list(&pool, Edition::SR6).await.unwrap().remove(0);
        let order = CritterOrder {
            id: one.id,
            force: 1,
            ..Default::default()
        };
        critters::build(&pool, Edition::SR6, &order)
            .await
            .unwrap()
            .0
    };
    let mut open = vec![];
    for option in options {
        draft.metatype = option.limits.metatype.clone();
        draft.racial_limits = Some(option.limits);
        personafix_data::sr6::settle(&pool, &mut draft)
            .await
            .unwrap();
        let mut c = SR6Rules.apply_improvements(&draft.as_base(), &[]);
        c.pools = sr6::pools(&c, &skills::facts(&pool, Edition::SR6).await.unwrap());
        sr6::arm(&mut c);
        open.extend(c.unapplied);
    }
    open.sort();
    open.dedup();
    assert_eq!(open.len(), 2, "{open:?}");
}
