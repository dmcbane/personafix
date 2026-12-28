//! Every critter of the game data as a character.

use personafix_core::engine::{ai, critter, resonance};
use personafix_core::model::items::OwnedItem;
use personafix_core::model::qualities::Quality;
use personafix_core::model::said::Said;
use personafix_core::model::{edition::Edition, validation::ValidationSeverity};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use personafix_data::critters::{self, CritterOption, CritterOrder};
use personafix_data::{grants::settle, metatypes, shop};
use sqlx::SqlitePool;

/// What Chummer's data leaves open, or a program nothing applies yet.
const KNOWN: [&str; 2] = [
    // A weapon without damage.
    "Natural Weapon: damage 'Frog Tongue'",
    // Its player says which kind of magic it has.
    "Aspected Magician: unlockskills: nothing was chosen",
];

async fn game() -> SqlitePool {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../game_data.db");
    SqlitePool::connect(&format!("sqlite:{path}?mode=ro"))
        .await
        .unwrap()
}

fn rules(edition: Edition) -> &'static dyn CharacterRules {
    match edition {
        Edition::SR4 => &SR4Rules,
        _ => &SR5Rules,
    }
}

async fn find(pool: &SqlitePool, edition: Edition, name: &str) -> CritterOption {
    let all = critters::list(pool, edition).await.unwrap();
    all.into_iter().find(|c| c.name == name).unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn every_critter_can_be_made() {
    let pool = game().await;
    let mut wrong = vec![];
    let mut made = 0;
    for edition in [Edition::SR4, Edition::SR5] {
        for critter in critters::list(&pool, edition).await.unwrap() {
            let variants = critter.variants.iter().cloned().map(Some);
            for variant in [None].into_iter().chain(variants) {
                let forces: &[u8] = match critter.most {
                    0 => &[0],
                    _ => &[1, 5, 6],
                };
                for force in forces {
                    let order = CritterOrder {
                        id: critter.id.clone(),
                        variant: variant.clone(),
                        force: *force,
                        ..Default::default()
                    };
                    let label = format!("{edition} {} {variant:?} {force}", critter.name);
                    let (draft, notes) = match critters::build(&pool, edition, &order).await {
                        Ok(built) => built,
                        Err(e) => {
                            wrong.push(format!("{label}: {e}"));
                            continue;
                        }
                    };
                    made += 1;
                    wrong.extend(notes.iter().map(|n| format!("{label}: {n}")));
                    let errors = rules(edition).validate_creation(&draft);
                    let errors = errors.iter();
                    let errors = errors.filter(|e| e.severity == ValidationSeverity::Error);
                    wrong.extend(errors.map(|e| format!("{label}: {}", e.message)));
                    let now = rules(edition).apply_improvements(&draft.as_base(), &[]);
                    // The player says what a power is for, where the entry doesn't.
                    let open = |n: &&Said| {
                        !n.ends_with("selecttext: nothing was chosen")
                            && !n.ends_with("selectspell: nothing was chosen")
                            && !KNOWN.contains(&&***n)
                    };
                    let open = now.unapplied.iter().filter(open);
                    wrong.extend(open.map(|n| format!("{label}: {n}")));
                }
            }
        }
    }
    wrong.sort();
    let shown = wrong.iter().take(60).cloned().collect::<Vec<_>>();
    assert!(
        wrong.is_empty(),
        "{} of {made}:\n{}",
        wrong.len(),
        shown.join("\n")
    );
    assert!(made > 1200, "{made}");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn a_spirit_can_possess_and_be_in_a_thing() {
    let pool = game().await;
    let spirit = find(&pool, Edition::SR4, "Spirit of Fire").await;
    assert_eq!((spirit.ask.as_str(), spirit.spirit), ("Force", true));
    let order = CritterOrder {
        id: spirit.id,
        force: 5,
        possession: "Possession".to_string(),
        blood_spirit: true,
        vessel: "Wicker Man".to_string(),
        ..Default::default()
    };
    let (draft, notes) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
    assert_eq!(notes, Vec::<String>::new());
    let has = |name: &str| draft.items.iter().any(|i| i.name == name);
    assert!(has("Possession") && has("Energy Drain") && has("Allergy") && has("Immunity"));
    assert!(!has("Materialization"));
    // Magic 5, and 2 for the wicker.
    assert_eq!(
        (draft.attributes.body, draft.attributes.magic),
        (7, Some(5))
    );
    let now = SR4Rules.apply_improvements(&draft.as_base(), &[]);
    assert_eq!(critter::of(&now).points, Some((0.0, 1)));
    let offers = personafix_data::critter::offers(&pool, &draft)
        .await
        .unwrap();
    assert!(offers[0].optional && offers[0].points == Some(1.0));
    let bad = CritterOrder { force: 0, ..order };
    assert!(critters::build(&pool, Edition::SR4, &bad).await.is_err());
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_sr5_spirit_picks_a_power_for_every_three_points_of_magic() {
    let pool = game().await;
    let edition = Edition::SR5;
    let order = CritterOrder {
        id: find(&pool, edition, "Spirit of Fire").await.id,
        force: 6,
        ..Default::default()
    };
    let (mut draft, _) = critters::build(&pool, edition, &order).await.unwrap();
    for left in [2.0, 1.0] {
        assert_eq!(critter::points_left(&draft), Some(left));
        let offers = personafix_data::critter::offers(&pool, &draft)
            .await
            .unwrap();
        let pick = &offers[0];
        assert!(pick.optional && pick.karma == 0);
        let mut order = shop::Order::of(critter::POWER, &pick.name);
        order.id = pick.id.clone();
        let mut id = || format!("power{left}");
        let offer = shop::offer(&pool, &draft, &order, None, &mut id).await;
        draft.items.push(offer.unwrap().item);
    }
    // More have to be paid for.
    let offers = personafix_data::critter::offers(&pool, &draft)
        .await
        .unwrap();
    assert!(offers.iter().all(|o| !o.optional && o.points.is_none()));
    assert!(offers.iter().any(|o| o.karma > 0));
    assert_eq!(critter::creation_problems(&draft), Vec::<String>::new());
}

/// Bound spirits have a name only, and some leave out what they are.
#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn a_bound_spirit_gets_its_sheet_by_name() {
    let pool = game().await;
    let made = |name: &str| CritterOrder {
        name: name.to_string(),
        force: 4,
        ..Default::default()
    };
    for (name, metatype) in [
        ("Spirit of Fire", "Spirit of Fire"),
        ("Noxious", "Noxious Spirit"),
    ] {
        let (draft, _) = critters::build(&pool, Edition::SR5, &made(name))
            .await
            .unwrap();
        assert_eq!(draft.metatype.to_string(), metatype);
        assert_eq!(draft.attributes.magic, Some(4));
    }
    let missing = critters::build(&pool, Edition::SR5, &made("Nobody")).await;
    assert!(missing.unwrap_err().to_string().contains("'Nobody'"));
}

/// What the player picked stays, although all that come with something are given anew.
#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn the_player_picks_for_a_quality_that_came_with_an_ai() {
    let pool = game().await;
    let order = CritterOrder {
        id: find(&pool, Edition::SR5, "Yantra").await.id,
        force: 1,
        ..Default::default()
    };
    let (mut draft, _) = critters::build(&pool, Edition::SR5, &order).await.unwrap();
    assert_eq!(draft.attributes.depth, Some(5));
    assert_eq!(ai::known(&draft), ["Demolition"]);
    let asks = |q: &Quality| q.data.as_ref().is_some_and(|d| d["asks"] == true);
    assert!(!draft.qualities.iter().any(asks), "its entry says for what");

    let all = metatypes::list(&pool, Edition::SR5).await.unwrap();
    let mut all = all.into_iter().map(|o| o.limits);
    draft.racial_limits = all.find(|l| l.metavariant.as_deref() == Some("Protosapient"));
    settle(&pool, &mut draft, 6.0).await.unwrap();
    let inherent = |q: &&mut Quality| asks(q) && q.name == "Inherent Program";
    let mine = draft.qualities.iter_mut().find(inherent).unwrap();
    mine.choice = "Edit".to_string();
    settle(&pool, &mut draft, 6.0).await.unwrap();
    assert_eq!(ai::known(&draft), ["Edit"]);
}

#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn a_changed_mutant_loses_essence() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR4).await.unwrap();
    let mut seen = 0;
    for option in options.iter().filter(|o| o.category == "Mutant Critters") {
        let order = CritterOrder {
            id: option.id.clone(),
            ..Default::default()
        };
        let (mut draft, _) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
        let before = draft.essence().essence.0;
        assert_eq!(before, draft.attributes.essence, "{}", option.name);
        draft.attributes.strength += 3;
        let left = (before - 200).max(100);
        assert_eq!(draft.essence().essence.0, left, "{}", option.name);
        // In play it stays as it was when it was made.
        let base = draft.as_base();
        assert_eq!(base.as_draft().essence().essence.0, left);
        seen += 1;
    }
    assert_eq!(seen, 7);
}

/// What a cyberzombie and a possessed body get is in the game data.
#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn what_comes_with_a_change_is_there() {
    let pool = game().await;
    let order = CritterOrder {
        id: find(&pool, Edition::SR4, "Spirit of Fire").await.id,
        force: 4,
        ..Default::default()
    };
    let (mut draft, _) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
    let names = |all: &[OwnedItem]| all.iter().map(|i| i.name.clone()).collect::<Vec<_>>();
    let items = critters::zombie_items(&pool, &draft).await.unwrap();
    assert_eq!(
        names(&items),
        ["Dual Natured", "Cyberzombie Lifestyle Addition", "Immunity"]
    );
    draft.items.extend(items);
    assert!(
        critters::zombie_items(&pool, &draft)
            .await
            .unwrap()
            .is_empty()
    );
    draft.edition = Edition::SR5;
    let immunity = critters::immunity(&pool, &draft).await.unwrap();
    assert_eq!(immunity.label(), "Immunity (Normal Weapons)");
}

#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn an_ordinary_animal_can_be_a_mutant() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR4).await.unwrap();
    let animal = options.iter().find(|o| o.category == "Mundane Critters");
    let order = CritterOrder {
        id: animal.unwrap().id.clone(),
        mutant: true,
        ..Default::default()
    };
    let (mut draft, _) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
    let before = draft.essence().essence.0;
    draft.attributes.strength += 1;
    assert_eq!(draft.essence().essence.0, before - 100);
}

#[tokio::test]
#[ignore = "needs game_data.db: run make migrate"]
async fn a_sprite_has_its_own_matrix_initiative() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR4).await.unwrap();
    let mut seen = 0;
    for option in options.into_iter().filter(|o| o.sprite) {
        let order = CritterOrder {
            id: option.id,
            force: 5,
            ..Default::default()
        };
        let (draft, _) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
        let base = draft.as_base();
        let limits = base.racial_limits.as_ref().unwrap();
        let own = limits.critter.as_ref().unwrap().initiative.unwrap();
        let sheet = SR4Rules.apply_improvements(&base, &[]);
        let persona = resonance::of(&sheet).persona.unwrap();
        assert_eq!(
            persona.initiatives[0].score,
            i32::from(own),
            "{}",
            option.name
        );
        seen += 1;
    }
    assert!(seen > 0);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn powers_of_spirits_are_listed_for_allies() {
    let pool = game().await;
    for edition in [Edition::SR4, Edition::SR5] {
        let of = async |names: &[&str]| {
            let names: Vec<_> = names.iter().map(|n| n.to_string()).collect();
            let found = personafix_data::critter::spirit_powers(&pool, edition, &names).await;
            found.unwrap()
        };
        let air = of(&["Spirit of Air"]).await;
        // Its own, and one it could have.
        for power in ["Engulf", "Fear"] {
            assert!(air.iter().any(|p| p == power), "{edition} {power}");
        }
        assert!(of(&["Spirit of Air", "Spirit of Man"]).await.len() > air.len());
        assert!(of(&[]).await.is_empty());
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn no_sr4_critter_is_faster_than_its_entry_says() {
    let pool = game().await;
    let options = critters::list(&pool, Edition::SR4).await.unwrap();
    let (mut seen, mut held_back) = (0, 0);
    for option in options.into_iter().filter(|o| !o.sprite) {
        let force = option.most.min(6);
        let order = CritterOrder {
            id: option.id,
            force,
            ..Default::default()
        };
        let (draft, _) = critters::build(&pool, Edition::SR4, &order).await.unwrap();
        let mut base = draft.as_base();
        let limits = base.racial_limits.as_ref().unwrap();
        let Some(most) = limits.most_initiative else {
            continue;
        };
        base.qualities.push(Quality {
            data: Some(serde_json::json!({"bonus": {"initiative": "50"}})),
            ..Default::default()
        });
        let fast = SR4Rules.apply_improvements(&base, &[]).initiative;
        assert!(fast >= i32::from(most), "{}: {fast} of {most}", option.name);
        held_back += i32::from(fast == i32::from(most));
        seen += 1;
    }
    assert!(seen > 300 && held_back > 300, "{seen} {held_back}");
}
