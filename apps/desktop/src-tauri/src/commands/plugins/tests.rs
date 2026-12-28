use super::*;
use crate::commands::campaign::create_campaign_db;
use crate::commands::character::create_character_db;
use crate::commands::character::save_character_base_db;
use crate::commands::ledger::apply_event_db;
use crate::commands::test_support::{game_file, setup_test_db};
use crate::plugins::answer::question;
use crate::plugins::package::tests::folder;
use crate::plugins::run::tests::module;
use personafix_core::model::{
    attributes::{Metatype, RacialLimits},
    house_rules::CustomRef,
    magic::MagicTradition,
};
use personafix_data::{catalog, metatypes, propose};
use serde_json::json;
use tempfile::TempDir;

#[path = "../../../tests/replies/mod.rs"]
mod replies;
use replies::replies;

struct Place {
    home: TempDir,
    pool: SqlitePool,
    game: Option<SqlitePool>,
}

const WANTS: &str = r#"["read_character", "propose_changes", "keep_data"]"#;

fn manifest(id: &str, wants: &str) -> String {
    format!(r#"{{"interface": 1, "id": "{id}", "name": "The {id}", "wants": {wants}}}"#)
}

impl Place {
    async fn new() -> Place {
        Place::of(Edition::SR5, None).await
    }

    async fn of(edition: Edition, limits: Option<RacialLimits>) -> Place {
        let pool = setup_test_db().await;
        let made = create_campaign_db(&pool, "c1", "Campaign", &edition.to_string()).await;
        made.unwrap();
        let human = Metatype::Human;
        let made =
            create_character_db(&pool, "a", "c1", &edition, "Razor", &human, limits.as_ref()).await;
        made.unwrap();
        Place {
            home: tempfile::tempdir().unwrap(),
            pool,
            game: None,
        }
    }

    /// With the game data, for a magician with some money.
    async fn with_game(edition: Edition) -> Place {
        let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../game_data.db");
        let game = format!("sqlite:{game}?mode=ro");
        let game = SqlitePool::connect(&game).await.unwrap();
        let limits = metatypes::list(&game, edition).await.unwrap().into_iter();
        let mut limits = limits.map(|m| m.limits);
        let limits = limits.find(|l| l.metatype == Metatype::Human && l.metavariant.is_none());
        let mut place = Place::of(edition, limits).await;
        place.game = Some(game);
        let mut base = get_character_base_db(&place.pool, "a").await.unwrap();
        base.magic_tradition = Some(MagicTradition::Magician);
        base.attributes.magic = Some(4);
        save_character_base_db(&place.pool, &base).await.unwrap();
        let earned = LedgerEvent::KarmaReceived {
            amount: 100,
            reason: String::new(),
            run_id: None,
        };
        let paid = LedgerEvent::NuyenReceived {
            amount: 1000,
            reason: String::new(),
            run_id: None,
        };
        for event in [earned, paid] {
            apply_event_db(&place.pool, "a", &event).await.unwrap();
        }
        place
    }

    fn plugins(&self) -> Plugins {
        Plugins::at(self.home.path().to_path_buf())
    }

    fn list(&self) -> PathBuf {
        self.home.path().join("list.json")
    }

    /// Installs a plugin and switches it on.
    async fn add(&self, id: &str, wants: &str, module: &[u8]) {
        let manifest = manifest(id, wants);
        let files = [
            ("plugin.json", manifest.as_bytes()),
            ("module.wasm", module),
        ];
        let folder = folder(&files);
        let plugins = self.plugins();
        let print = look(&plugins, folder.path()).unwrap().print;
        let done = install(&plugins, &self.list(), folder.path(), &print, None).await;
        assert_eq!(done.unwrap(), Vec::<String>::new());
        let package = plugins.get(id).unwrap();
        plugins.switch_on("c1", &package, None).unwrap();
    }

    async fn show(&self) -> Vec<Panel> {
        self.table(&self.plugins()).show().await.unwrap()
    }

    async fn press(&self, id: &str) -> (Panel, Option<Waiting>) {
        let plugins = self.plugins();
        let table = self.table(&plugins);
        let pressed = table.press(id, "go".into(), BTreeMap::new());
        pressed.await.unwrap()
    }

    fn table<'a>(&'a self, plugins: &'a Plugins) -> Table<'a> {
        Table {
            plugins,
            pool: &self.pool,
            game: self.game.as_ref(),
            who: Who::Saved("a"),
            limits: Limits {
                steps: 20_000_000,
                ..Default::default()
            },
        }
    }

    async fn events(&self) -> usize {
        get_ledger_db(&self.pool, "a").await.unwrap().len()
    }
}

fn changes(all: Value) -> Vec<u8> {
    replies("{}", &json!({"changes": all}).to_string())
}

#[tokio::test]
async fn a_plugin_is_looked_at_installed_and_removed() {
    let place = Place::new().await;
    let plugins = place.plugins();
    let source = folder(&[("plugin.json", manifest("abc", "[]").as_bytes())]);
    let seen = look(&plugins, source.path()).unwrap();
    assert!(!seen.has_module && seen.replaces.is_none() && plugins.ids().unwrap().is_empty());
    // Changed after the player looked at it.
    std::fs::write(source.path().join("README.md"), "new").unwrap();
    let done = install(&plugins, &place.list(), source.path(), &seen.print, None).await;
    assert!(done.unwrap_err().message.contains("has changed"));
    let seen = look(&plugins, source.path()).unwrap();
    let done = install(&plugins, &place.list(), source.path(), &seen.print, None).await;
    done.unwrap();
    let there = look(&plugins, source.path()).unwrap();
    assert_eq!(there.replaces.as_deref(), Some("The abc "));
    let all = installed(&plugins, "c1").unwrap();
    assert_eq!((all.len(), &all[0].state), (1, &Switched::Off));
    // One that somebody broke can still be taken away.
    std::fs::write(plugins.folder("abc").unwrap().join("plugin.json"), "{").unwrap();
    assert!(installed(&plugins, "c1").unwrap()[0].broken.is_some());
    remove(&plugins, &place.list(), "abc").await.unwrap();
    assert!(installed(&plugins, "c1").unwrap().is_empty());
}

#[tokio::test]
async fn custom_data_and_sheets_are_offered_where_the_others_are() {
    let place = Place::new().await;
    let (plugins, list) = (place.plugins(), place.list());
    let game = game_file(place.home.path()).await;
    let gear: &[u8] = b"<c><gears><gear><name>Rope</name></gear></gears></c>";
    let manifest = manifest("abc", "[]");
    let source = folder(&[
        ("plugin.json", manifest.as_bytes()),
        ("custom_data/SR5/Mine/custom_gear.xml", gear),
        ("custom_data/SR5/Theirs/custom_gear.xml", gear),
        ("sheets/a.sheet", b"name: Quick\n\n{name}\n"),
    ]);
    let own = folder(&[("Mine/custom_gear.xml", gear)]);
    let own = own.path().join("Mine").canonicalize().unwrap();
    custom_data::add(&list, &game, Edition::SR5, &own)
        .await
        .unwrap();

    let seen = look(&plugins, source.path()).unwrap();
    assert_eq!((seen.custom_data, seen.sheets), (vec![Edition::SR5], 1));
    // Twice, as the second time takes the place of the first.
    for _ in 0..2 {
        let done = install(&plugins, &list, source.path(), &seen.print, Some(&game)).await;
        let notes = done.unwrap();
        assert!(
            notes.len() == 1 && notes[0].contains("\"Mine\""),
            "{notes:?}"
        );
        let all: Vec<CustomData> = read_list(&list).unwrap();
        let ids: Vec<&str> = all.iter().map(|c| c.data.id.as_str()).collect();
        assert_eq!((ids, &all[0].path), (vec!["mine", "theirs"], &own));
    }
    // A way of making a character that only names the folder finds the plugin's.
    let wanted = [CustomRef {
        name: "Theirs".to_string(),
        ..Default::default()
    }];
    let found = custom_data::found(&list, Edition::SR5, &wanted).unwrap();
    assert_eq!(found[0].id, "theirs");
    let chosen = custom_data::chosen(&list, Edition::SR5, &found).unwrap();
    assert_eq!((chosen.usable.len(), chosen.notes.len()), (1, 0));
    assert!(plugin_sheets(&plugins, "c1").unwrap().is_empty());
    let package = plugins.get("abc").unwrap();
    plugins.switch_on("c1", &package, None).unwrap();
    let sheets = json!(plugin_sheets(&plugins, "c1").unwrap());
    assert_eq!(sheets[0]["name"], "The abc: Quick");
    // It has nothing to run.
    assert!(place.show().await.is_empty());

    remove(&plugins, &list, "abc").await.unwrap();
    let all: Vec<CustomData> = read_list(&list).unwrap();
    assert_eq!(all.len(), 1);
    let chosen = custom_data::chosen(&list, Edition::SR5, &found).unwrap();
    assert!(chosen.usable.is_empty());
    assert!(chosen.notes[0].contains("isn't on this computer"));
}

#[tokio::test]
async fn panels_are_shown_where_a_plugin_is_on() {
    let place = Place::new().await;
    let open = json!({"panel": [{"kind": "text", "text": "Hi"}], "problems": ["Odd"]});
    let open = open.to_string();
    place.add("abc", "[]", &replies(&open, "{}")).await;
    let shown = place.show().await;
    assert_eq!((shown.len(), shown[0].panel.len()), (1, 1));
    assert_eq!(shown[0].problems, ["Odd"]);
    // The same files anew are the same plugin; others have to be switched on again.
    place.plugins().switch_off("c1", "abc").unwrap();
    assert!(place.show().await.is_empty());
    let plugins = place.plugins();
    let table = place.table(&plugins);
    let pressed = table.press("abc", "go".into(), BTreeMap::new());
    assert!(
        pressed
            .await
            .unwrap_err()
            .message
            .contains("isn't switched on")
    );
}

#[tokio::test]
async fn a_module_only_sees_what_it_asked_for() {
    let place = Place::new().await;
    let loaded = place.table(&place.plugins()).load().await.unwrap();
    let asked = |wants: &str| -> Value {
        let manifest = Manifest::read(manifest("abc", wants).as_bytes()).unwrap();
        let shown = loaded.shown();
        let data = json!("private");
        let asked = question(&manifest, &Event::Open, Edition::SR5, &shown, Some(&data));
        serde_json::from_slice(&asked.unwrap()).unwrap()
    };
    let bare = json!({
        "interface": 1, "event": {"kind": "open"}, "edition": "SR5",
        "creation": false, "character": null, "data": null,
    });
    assert_eq!(asked("[]"), bare);
    assert_eq!(asked(r#"["keep_data"]"#)["data"], "private");
    let seen = &asked(r#"["read_character"]"#);
    assert!(seen["data"].is_null());
    let seen = &seen["character"];
    assert_eq!(
        (&seen["name"], &seen["karma"]),
        (&json!("Razor"), &json!(0))
    );
    assert_eq!(seen["parts"]["attributes"]["numbers"]["body"], "1");
    let body = &seen["raises"][0];
    assert_eq!(
        (&body["name"], &body["karma"]),
        (&json!("body"), &json!(10))
    );
}

#[tokio::test]
async fn what_fails_is_switched_off_and_the_others_go_on() {
    let place = Place::new().await;
    let forever = module("1", "i32.const 0", "(loop (br 0)) unreachable", "");
    let deep = "[".repeat(10_000);
    let html = r#"{"panel": [{"kind": "html", "text": "<script>"}]}"#;
    let early = r#"{"changes": [{"kind": "karma", "amount": 5, "reason": "x"}]}"#;
    let other = format!(r#"{{"{}": 1}}"#, "\u{202E}x".repeat(2000));
    for (id, module, why) in [
        ("a-loop", forever, "takes too long"),
        ("b-text", replies("no json", ""), "can't be read"),
        ("c-deep", replies(&deep, ""), "can't be read"),
        ("d-html", replies(html, ""), "unknown variant"),
        ("e-early", replies(early, ""), "without a click"),
        ("f-other", replies(&other, ""), "unknown field"),
        ("z-fine", replies("{}", "{}"), ""),
    ] {
        place.add(id, WANTS, &module).await;
        let shown = place.show().await;
        let this = shown.iter().find(|p| p.id == id).unwrap();
        match (&this.stopped, why) {
            (None, "") => {}
            (Some(stopped), why) => {
                assert!(stopped.contains(why), "{id}: {stopped}");
                assert!(stopped.chars().count() <= 300);
            }
            (None, _) => panic!("{id} wasn't stopped"),
        }
    }
    // They stay off, and the last one runs.
    let shown = place.show().await;
    let off = shown.iter().filter(|p| p.stopped.is_some()).count();
    assert_eq!((shown.len(), off), (7, 6));
    assert_eq!(place.events().await, 0);
}

#[tokio::test]
async fn changes_wait_for_the_player() {
    let place = Place::new().await;
    let all = json!({
        "changes": [
            {"kind": "karma", "amount": 60, "reason": "Paid"},
            {"kind": "nuyen", "amount": 500, "reason": "Paid"},
            {"kind": "raise", "what": "attribute", "name": "body"},
            {"kind": "raise", "what": "attribute", "name": "body"},
            {"kind": "nuyen", "amount": -200, "reason": "Rent"},
            {"kind": "run", "name": "The job", "date": "2080-01-01"},
            {"kind": "week", "year": 2080, "week": 1, "notes": "Quiet"},
        ],
        "data": {"runs": 1},
    });
    place
        .add("abc", WANTS, &replies("{}", &all.to_string()))
        .await;
    let (panel, waiting) = place.press("abc").await;
    let proposed = panel.proposal.unwrap();
    assert_eq!(proposed.changes[0].what, "+60 karma");
    assert_eq!(proposed.changes[0].quote, "Paid");
    assert_eq!(proposed.changes[2].what, "body from 1 to 2, for 10 karma");
    assert_eq!(proposed.changes[3].what, "body from 2 to 3, for 15 karma");
    assert_eq!((proposed.karma, proposed.nuyen), ([0, 35], [0, 300]));
    // Nothing has happened yet, not even to its own data.
    assert_eq!(place.events().await, 0);
    assert!(
        plugin_data::load_db(&place.pool, "a")
            .await
            .unwrap()
            .is_empty()
    );

    let store = tokio::sync::Mutex::new(waiting.clone());
    let take = |token: String| {
        let (store, pool) = (&store, &place.pool);
        async move { take(store, pool, &None, &token).await }
    };
    assert!(take("other".to_string()).await.is_err());
    // It can't be guessed at: that one is gone now.
    assert!(take(proposed.token.clone()).await.is_err());
    *store.lock().await = waiting.clone();
    let taken = take(proposed.token.clone()).await.unwrap();
    assert_eq!(taken.events.len(), 7);
    super::super::ledger::check_events_db(&place.pool, None, "a", &taken.events)
        .await
        .unwrap();
    assert!(take(proposed.token.clone()).await.is_err());

    // Something else happened to the character in between.
    *store.lock().await = waiting.clone();
    apply_event_db(&place.pool, "a", &taken.events[0])
        .await
        .unwrap();
    let error = take(proposed.token.clone()).await.unwrap_err();
    assert!(error.message.contains("before something else changed"));
    // In another file.
    *store.lock().await = waiting;
    let elsewhere = Some(PathBuf::from("other.srx"));
    let other = super::take(&store, &place.pool, &elsewhere, &proposed.token).await;
    assert!(other.is_err());
}

#[tokio::test]
async fn changes_that_are_not_allowed_come_to_nothing() {
    let place = Place::new().await;
    let earned = LedgerEvent::KarmaReceived {
        amount: 12,
        reason: String::new(),
        run_id: None,
    };
    apply_event_db(&place.pool, "a", &earned).await.unwrap();
    let karma = |amount: i64| json!([{"kind": "karma", "amount": amount, "reason": "x"}]);
    let nuyen = |amount: i64| json!([{"kind": "nuyen", "amount": amount, "reason": "x"}]);
    let raise = json!({"kind": "raise", "what": "attribute", "name": "body"});
    let paid = json!({"kind": "karma", "amount": -10, "reason": "body 1 → 2"});
    let week = json!([{"kind": "week", "year": 2080, "week": 60, "notes": ""}]);
    let none = json!([{"kind": "raise", "what": "skill", "name": "Flying"}]);
    let blank = json!([{"kind": "run", "name": " "}]);
    let turned = json!([{"kind": "run", "name": "a\u{202E}b"}]);
    for (all, why) in [
        (karma(1001), "at most"),
        (karma(0), "no karma"),
        (karma(-13), "12 is left"),
        (nuyen(10_000_001), "at most"),
        (nuyen(i64::MIN), "at most"),
        (nuyen(-1), "0 is left"),
        (json!([raise, raise]), "2 is left"),
        // The history takes this for a second note of the raise.
        (
            json!([{"kind": "karma", "amount": 20, "reason": "y"}, raise, paid]),
            "doesn't add up",
        ),
        (week, "no such week"),
        (none, "doesn't have"),
        (blank, "short reason or name"),
        (turned, "short reason or name"),
    ] {
        place.add("abc", WANTS, &changes(all.clone())).await;
        let (panel, waiting) = place.press("abc").await;
        let message = panel
            .message
            .unwrap_or_else(|| panic!("{all}: {:?}", panel.stopped));
        assert!(message.contains(why), "{all}: {message}");
        assert!(waiting.is_none() && panel.proposal.is_none() && panel.stopped.is_none());
    }
    // Other events aren't among the kinds, and one that asks for them is broken.
    let rules = json!([{"kind": "house_rules_changed", "house": {}}]);
    let many = json!(vec![
        json!({"kind": "karma", "amount": 1, "reason": "x"});
        21
    ]);
    for (all, why) in [
        (karma(1 << 40), "can't be read"),
        (rules, "unknown variant"),
        (many, "20"),
    ] {
        place.add("abc", WANTS, &changes(all)).await;
        let (panel, waiting) = place.press("abc").await;
        assert!(panel.stopped.unwrap().contains(why) && waiting.is_none());
    }
    place
        .add("abc", r#"["keep_data"]"#, &changes(karma(1)))
        .await;
    let (panel, _) = place.press("abc").await;
    assert!(panel.stopped.unwrap().contains("hasn't asked"));
    assert_eq!(place.events().await, 1);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn things_of_the_game_data_can_be_proposed() {
    let place = Place::with_game(Edition::SR5).await;
    let all = json!([
        {"kind": "buy", "what": "weapons/weapons", "name": "Colt America L36"},
        {"kind": "buy", "what": "gear/gears", "name": "Medkit", "rating": 2},
        {"kind": "quality", "name": "Ex-Con"},
        {"kind": "quality", "name": "Toughness"},
        {"kind": "spell", "name": "Stunbolt"},
        {"kind": "learn", "what": "skill", "name": "Pistols"},
        {"kind": "learn", "what": "knowledge", "name": "Bars", "subject": "Interest"},
        {"kind": "damage", "physical": 2, "stun": 1},
    ]);
    place.add("abc", WANTS, &changes(all)).await;
    let (panel, waiting) = place.press("abc").await;
    let proposed = panel
        .proposal
        .unwrap_or_else(|| panic!("{:?}", panel.message));
    let told: Vec<String> = proposed
        .changes
        .iter()
        .map(|t| t.what.to_string())
        .collect();
    assert_eq!(
        told,
        [
            "Buy 1 × Colt America L36, for 320 nuyen",
            "Buy 1 × Medkit, for 500 nuyen",
            "Quality: Ex-Con, for 0 karma",
            "SINner (Criminal)",
            "Quality: Toughness, for 18 karma",
            "Learn Stunbolt, for 5 karma",
            "Learn Pistols, for 2 karma",
            "Learn Bars, for 1 karma",
            "Damage: +2 physical, +1 stun",
        ]
    );
    assert_eq!((proposed.karma, proposed.nuyen), ([100, 74], [1000, 180]));
    // What comes with it is written down when the rest is.
    let events = waiting.unwrap().events;
    assert_eq!(events.len(), 8);
    let game = place.game.as_ref().unwrap();
    super::super::ledger::apply_with_grants(&place.pool, game, "a", &events)
        .await
        .unwrap();
    let now = get_character_db(&place.pool, "a").await.unwrap();
    assert_eq!((now.base.qualities.len(), now.base.items.len()), (3, 2));
    assert_eq!((now.condition.physical, now.condition.stun), (2, 1));
}

/// Whatever a plugin names, it is told why not or the rules take it.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn all_kinds_of_things_can_be_proposed_in_all_editions() {
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let place = Place::with_game(edition).await;
        let game = place.game.as_ref().unwrap();
        let plugins = place.plugins();
        let table = place.table(&plugins);
        let mut kinds: Vec<(&str, &str)> = propose::GOODS.iter().map(|k| (*k, "buy")).collect();
        kinds.extend([
            ("qualities/qualities", "quality"),
            ("spells/spells", "spell"),
        ]);
        let mut had: Vec<&str> = vec![];
        for (kind, how) in kinds {
            let all = catalog::everything(game, edition, kind).await.unwrap();
            let step = all.len() / 12 + 1;
            for entry in all.iter().step_by(step) {
                let mut change = json!({"kind": how, "name": entry.name});
                if how == "buy" {
                    change["what"] = json!(kind);
                }
                let change: Change = serde_json::from_value(change).unwrap();
                match table.propose("a", &[change]).await.unwrap() {
                    Ok((proposed, events, _)) => {
                        assert!(!proposed.changes.is_empty() && !events.is_empty());
                        assert!(proposed.nuyen[1] >= 0 && proposed.karma[1] >= 0);
                        had.push(kind);
                    }
                    Err(why) => assert!(!why.is_empty(), "{edition} {kind} {}", entry.name),
                }
            }
        }
        for kind in ["gear/gears", "qualities/qualities", "spells/spells"] {
            assert!(had.contains(&kind), "{edition}: no {kind}");
        }
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn the_app_decides_what_can_be_had() {
    let place = Place::with_game(Edition::SR5).await;
    let buy = |what: &str, name: &str| json!({"kind": "buy", "what": what, "name": name});
    let with = |mut one: Value, field: &str, value: Value| {
        one[field] = value;
        one
    };
    let pistol = || buy("weapons/weapons", "Colt America L36");
    let quality = |name: &str| json!({"kind": "quality", "name": name});
    let damage = |physical: i32| json!({"kind": "damage", "physical": physical});
    for (all, why) in [
        (buy("weapons/weapons", "Bow of Nobody"), "Bow of Nobody"),
        (buy("armor/mods", "Fire Resistance"), "can't be proposed"),
        (with(pistol(), "quantity", json!(4)), "one at a time"),
        (
            with(buy("gear/gears", "Medkit"), "quantity", json!(1000)),
            "1000 is left",
        ),
        (
            with(buy("gear/gears", "Medkit"), "rating", json!(60)),
            "can't have rating 60",
        ),
        (
            with(
                buy("cyberware/cyberwares", "Datajack"),
                "grade",
                json!("Golden"),
            ),
            "can't be of the grade",
        ),
        (with(pistol(), "quantity", json!(0)), "1 to 1000"),
        (with(pistol(), "choice", json!("Red")), "nothing to choose"),
        (quality("Aptitude"), "needs a choice"),
        (quality("Technomancer"), "can't be taken"),
        (with(quality("Toughness"), "level", json!(3)), "no level 3"),
        (json!({"kind": "spell", "name": "Nothing"}), "Nothing"),
        (
            json!({"kind": "learn", "what": "skill", "name": "Flying"}),
            "can't be learned",
        ),
        (
            json!({"kind": "learn", "what": "skill", "name": "Exotic Melee Weapon"}),
            "what it is for",
        ),
        (damage(-1), "0 boxes"),
        (damage(99), "no room"),
        (damage(0), "no damage"),
    ] {
        place.add("abc", WANTS, &changes(json!([all]))).await;
        let (panel, waiting) = place.press("abc").await;
        let message = panel
            .message
            .unwrap_or_else(|| panic!("{all}: {:?} {:?}", panel.stopped, panel.proposal));
        assert!(message.contains(why), "{all}: {message}");
        assert!(waiting.is_none() && panel.stopped.is_none());
    }
    let poor = json!([{"kind": "karma", "amount": -90, "reason": "x"}, quality("Toughness")]);
    place.add("abc", WANTS, &changes(poor)).await;
    let message = place.press("abc").await.0.message.unwrap();
    assert!(message.contains("10 is left"), "{message}");
    // Nothing about a thing itself is taken from a plugin.
    for field in ["cost", "price", "data", "bonus"] {
        let all = json!([with(pistol(), field, json!(1))]);
        place.add("abc", WANTS, &changes(all)).await;
        let (panel, _) = place.press("abc").await;
        assert!(panel.stopped.unwrap().contains("unknown field"));
    }
}

#[tokio::test]
async fn a_plugin_keeps_its_own_data_after_a_click() {
    let place = Place::new().await;
    let keep = |data: Value| replies("{}", &json!({"data": data}).to_string());
    place.add("abc", WANTS, &keep(json!({"n": 1}))).await;
    place.show().await;
    assert!(
        plugin_data::load_db(&place.pool, "a")
            .await
            .unwrap()
            .is_empty()
    );
    let (panel, waiting) = place.press("abc").await;
    assert!(panel.message.is_none() && waiting.is_none());
    let kept = plugin_data::load_db(&place.pool, "a").await.unwrap();
    assert_eq!(
        (kept[0].name.as_str(), &kept[0].data),
        ("The abc", &json!({"n": 1}))
    );
    // Too much is refused, and what was there stays, also when the plugin is gone.
    place
        .add("abc", WANTS, &keep(json!("x".repeat(66_000))))
        .await;
    let (panel, _) = place.press("abc").await;
    assert!(panel.message.unwrap().contains("larger than 64 KB"));
    let mut deep = json!(1);
    for _ in 0..21 {
        deep = json!([deep]);
    }
    place.add("abc", WANTS, &keep(deep)).await;
    let (panel, _) = place.press("abc").await;
    assert!(panel.message.unwrap().contains("inside each other"));
    remove(&place.plugins(), &place.list(), "abc")
        .await
        .unwrap();
    assert_eq!(plugin_data::load_db(&place.pool, "a").await.unwrap(), kept);
}

#[tokio::test]
async fn what_others_have_kept_is_no_trouble() {
    let place = Place::new().await;
    let press = json!({"data": {"n": 1}, "changes": [
        {"kind": "karma", "amount": 1, "reason": "x"}]});
    place
        .add("abc", WANTS, &replies("{}", &press.to_string()))
        .await;
    // As in a campaign that somebody made by hand.
    let add = |id: String, data: &'static str| {
        let row = "INSERT INTO plugin_data VALUES ('a', ?, 'Other', ?)";
        sqlx::query(row).bind(id).bind(data).execute(&place.pool)
    };
    add("other".to_string(), "{").await.unwrap();
    assert_eq!(place.show().await[0].message, None);
    assert!(place.press("abc").await.0.proposal.is_some());
    for i in 1..50 {
        add(format!("other-{i}"), "1").await.unwrap();
    }
    // Told before anything is proposed.
    let (panel, waiting) = place.press("abc").await;
    assert!(panel.message.unwrap().contains("50 other plugins") && waiting.is_none());
    plugin_data::delete_db(&place.pool, "a", "other")
        .await
        .unwrap();
    assert!(place.press("abc").await.0.proposal.is_some());
    // Its own, broken.
    add("abc".to_string(), "{").await.unwrap();
    let shown = place.show().await;
    assert!(shown[0].message.as_ref().unwrap().contains("can't be read"));
}

#[tokio::test]
async fn a_plugin_is_installed_without_custom_data_that_is_broken() {
    let place = Place::new().await;
    let (plugins, list) = (place.plugins(), place.list());
    let game = game_file(place.home.path()).await;
    let manifest = manifest("abc", "[]");
    let source = folder(&[
        ("plugin.json", manifest.as_bytes()),
        ("custom_data/SR5/Bad/manifest.xml", b"<manifest><guid>"),
        ("custom_data/SR5/Bad/custom_gear.xml", b"<chummer><gears>"),
    ]);
    let print = look(&plugins, source.path()).unwrap().print;
    let notes = install(&plugins, &list, source.path(), &print, Some(&game)).await;
    let listed: Vec<CustomData> = read_list(&list).unwrap();
    let told = !notes.unwrap().is_empty()
        || listed
            .iter()
            .any(|c| !c.report.problems.is_empty() || c.report.refused.is_some());
    assert!(told && plugins.get("abc").is_ok());
}

fn sample(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins")
        .join(name)
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn the_sample_without_code_works() {
    let place = Place::new().await;
    let game = sheets::tests::game().await;
    let (plugins, path) = (place.plugins(), sample("homemade"));
    let seen = look(&plugins, &path).unwrap();
    assert_eq!(seen.notes, Vec::<String>::new());
    let done = install(&plugins, &place.list(), &path, &seen.print, Some(&game)).await;
    assert_eq!(done.unwrap(), Vec::<String>::new());
    let all: Vec<CustomData> = read_list(&place.list()).unwrap();
    assert_eq!(all.len(), 2);
    for one in all {
        assert_eq!(
            (one.report.applied, &one.report.refused),
            (3, &None),
            "{:?}",
            one
        );
        assert!(one.report.problems.is_empty(), "{:?}", one.report.problems);
    }
}

/// The logic of the sample with code, as it is. That it works as a module is tested by
/// `make test-plugins`, which needs Rust's target for WebAssembly.
#[path = "../../../../../../plugins/session-log/src/log.rs"]
mod session_log;

/// What the sample answers is something the app can use.
#[tokio::test]
async fn the_sample_with_code_works() {
    let manifest = std::fs::read(sample("session-log").join("plugin.json")).unwrap();
    let manifest = Manifest::read(&manifest).unwrap();
    let wants = json!(manifest.wants).to_string();
    let question = json!({"event": {"kind": "press", "button": "add",
        "fields": {"name": "Milk run", "karma": "4", "nuyen": "900"}}});
    let pressed = session_log::answer(&question);
    let open = json!({"event": {"kind": "open"}, "data": pressed["data"]});
    let open = session_log::answer(&open).to_string();
    let place = Place::new().await;
    place
        .add("abc", &wants, &replies(&open, &pressed.to_string()))
        .await;
    assert_eq!(place.show().await[0].stopped, None);
    let proposed = place.press("abc").await.0.proposal.unwrap();
    assert_eq!((proposed.karma, proposed.nuyen), ([0, 4], [0, 900]));
}

#[cfg(feature = "built-plugins")]
#[tokio::test]
async fn the_built_sample_runs() {
    let place = Place::new().await;
    let (plugins, path) = (place.plugins(), sample("session-log"));
    let print = look(&plugins, &path).unwrap().print;
    let done = install(&plugins, &place.list(), &path, &print, None).await;
    done.unwrap();
    let package = plugins.get("session-log").unwrap();
    plugins.switch_on("c1", &package, None).unwrap();
    let shown = place.show().await;
    assert_eq!((&shown[0].stopped, &shown[0].message), (&None, &None));
    assert!(shown[0].panel.len() > 5);
    let table = place.table(&plugins);
    let fields = [("name", "Milk run"), ("karma", "4")];
    let fields = fields
        .map(|(id, text)| (id.to_string(), text.to_string()))
        .into();
    let (panel, waiting) = table
        .press("session-log", "add".into(), fields)
        .await
        .unwrap();
    assert_eq!(panel.proposal.unwrap().karma, [0, 4]);
    assert_eq!(
        waiting.unwrap().data.unwrap().data["runs"][0]["name"],
        "Milk run"
    );
}

/// Someone of the metatype whose making has just begun.
async fn draft(place: &Place) -> CharacterDraft {
    let base = get_character_base_db(&place.pool, "a").await.unwrap();
    let priorities = json!({
        "metatype": "D", "attributes": "B", "magic_or_resonance": "A", "skills": "E",
        "resources": "C",
    });
    let build = match (&place.game, base.edition) {
        (Some(game), Edition::SR6) => {
            let mut all = personafix_data::sr6::presets(game).await.unwrap();
            Some(all.remove(0).settings)
        }
        _ => None,
    };
    CharacterDraft {
        build,
        priority_selection: serde_json::from_value(priorities).unwrap(),
        ..base.as_draft()
    }
}

const MAKING: &str = r#"["read_character", "propose_changes", "during_creation"]"#;

impl Place {
    async fn press_draft(&self, draft: &CharacterDraft, all: Value) -> Panel {
        self.add("abc", MAKING, &changes(all)).await;
        let plugins = self.plugins();
        let table = Table {
            who: Who::Draft(draft),
            ..self.table(&plugins)
        };
        let (panel, waiting) = table
            .press("abc", "go".into(), BTreeMap::new())
            .await
            .unwrap();
        assert!(
            waiting.is_none() && panel.stopped.is_none(),
            "{:?}",
            panel.stopped
        );
        panel
    }
}

#[tokio::test]
async fn only_plugins_that_want_to_run_while_a_character_is_made() {
    let place = Place::new().await;
    let open = json!({"panel": [{"kind": "text", "text": "Hi"}]}).to_string();
    place.add("abc", WANTS, &replies(&open, "{}")).await;
    let draft = draft(&place).await;
    let plugins = place.plugins();
    let table = Table {
        who: Who::Draft(&draft),
        ..place.table(&plugins)
    };
    assert!(table.show().await.unwrap().is_empty());
    let pressed = table.press("abc", "go".into(), BTreeMap::new()).await;
    assert!(
        pressed
            .unwrap_err()
            .message
            .contains("while a character is made")
    );
    let data = json!({"data": {"runs": 1}}).to_string();
    place
        .add(
            "def",
            r#"["keep_data", "during_creation"]"#,
            &replies(&open, &data),
        )
        .await;
    let shown = table.show().await.unwrap();
    assert_eq!((shown.len(), shown[0].id.as_str()), (1, "def"));
    // Nothing can be kept yet, and the player is told.
    let (panel, _) = table
        .press("def", "go".into(), BTreeMap::new())
        .await
        .unwrap();
    assert!(panel.message.unwrap().contains("has been saved"));

    let known = table.load().await.unwrap();
    let manifest = Manifest::read(manifest("abc", MAKING).as_bytes()).unwrap();
    let asked = question(&manifest, &Event::Open, Edition::SR5, &known.shown(), None).unwrap();
    let asked: Value = serde_json::from_slice(&asked).unwrap();
    assert_eq!(asked["creation"], true);
    let seen = &asked["character"];
    assert!(seen["karma"].is_null() && seen["nuyen"].is_null());
    assert!(!seen["budget"].as_array().unwrap().is_empty());
    assert_eq!(seen["parts"]["attributes"]["numbers"]["body"], "1");
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn drafts_get_things_of_the_game_data() {
    for (edition, item, quality, spell) in [
        (Edition::SR4, "Flashlight", "Ambidextrous", "Stunbolt"),
        (Edition::SR5, "Flashlight", "Ambidextrous", "Stunbolt"),
        (Edition::SR6, "Flashlight", "Ambidextrous", "Stunbolt"),
    ] {
        let place = Place::with_game(edition).await;
        let draft = draft(&place).await;
        let all = json!([
            {"kind": "buy", "what": "gear/gears", "name": item, "quantity": 2},
            {"kind": "quality", "name": quality},
            {"kind": "spell", "name": spell},
        ]);
        let panel = place.press_draft(&draft, all).await;
        assert!(panel.message.is_none(), "{edition}: {:?}", panel.message);
        let proposed = panel.proposal.unwrap();
        assert!(proposed.changes.len() >= 3);
        let new = proposed.draft.unwrap();
        assert!(!new.budget.is_empty(), "{edition}");
        assert_eq!(new.draft.items.last().unwrap().quantity, 2.0);
        assert!(new.draft.qualities.iter().any(|q| q.name == quality));
        assert!(new.draft.spells.iter().any(|s| s.name == spell));
        assert_eq!(new.draft.attributes.body, draft.attributes.body);
        // It is only proposed, and the character in the campaign is another.
        assert!(draft.spells.is_empty());
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn drafts_have_the_rules_of_creation() {
    let place = Place::with_game(Edition::SR5).await;
    let draft = draft(&place).await;
    let (rare,): (String,) = sqlx::query_as(
        "SELECT name FROM catalog WHERE edition = 'SR5' AND kind = 'weapons/weapons'
           AND json_extract(data_json, '$.avail') = '20F'
           AND CAST(json_extract(data_json, '$.cost') AS INTEGER) > 1000
           AND json_extract(data_json, '$.required') IS NULL
           AND json_extract(data_json, '$.hide') IS NULL
         ORDER BY name LIMIT 1",
    )
    .fetch_one(place.game.as_ref().unwrap())
    .await
    .unwrap();
    let weapon = json!([{"kind": "buy", "what": "weapons/weapons", "name": rare}]);
    // In play it only costs too much.
    place.add("abc", WANTS, &changes(weapon.clone())).await;
    let message = place.press("abc").await.0.message.unwrap();
    assert!(message.contains("1000 is left"), "{message}");
    let panel = place.press_draft(&draft, weapon).await;
    let wrong = match panel.proposal {
        Some(p) => p
            .draft
            .unwrap()
            .problems
            .iter()
            .map(|p| p.to_string())
            .collect(),
        None => panel.message.unwrap().to_string(),
    };
    assert!(wrong.to_lowercase().contains("availab"), "{wrong:?}");

    for (all, why) in [
        (
            json!([{"kind": "karma", "amount": 5, "reason": "x"}]),
            "is made",
        ),
        (json!([{"kind": "damage", "stun": 1}]), "is made"),
        (
            json!([{"kind": "raise", "what": "attribute", "name": "body"}]),
            "is made",
        ),
        (json!([{"kind": "spell", "name": "Nonsense"}]), "Nonsense"),
        (json!([{"kind": "quality", "name": "Magician"}]), "Magician"),
    ] {
        let panel = place.press_draft(&draft, all.clone()).await;
        assert!(panel.proposal.is_none(), "{all}");
        let message = panel.message.unwrap();
        assert!(message.contains(why), "{all}: {message}");
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn what_comes_along_in_a_draft_is_shown() {
    let place = Place::with_game(Edition::SR5).await;
    let mut draft = draft(&place).await;
    let (name, brings) = bringing(place.game.as_ref().unwrap()).await;
    let all = json!([{"kind": "quality", "name": name}]);
    let panel = place.press_draft(&draft, all).await;
    let proposed = panel
        .proposal
        .unwrap_or_else(|| panic!("{name}: {:?}", panel.message));
    let told: Vec<String> = proposed
        .changes
        .iter()
        .map(|c| c.what.to_string())
        .collect();
    let expected = format!("{brings} comes with it");
    assert!(told.contains(&expected), "{name}: {told:?}");
    let new = proposed.draft.unwrap().draft;
    assert!(new.qualities.iter().any(|q| q.name == brings && q.free));
    // What was there already isn't told again.
    draft = *new;
    let more = json!([{"kind": "buy", "what": "gear/gears", "name": "Flashlight"}]);
    let panel = place.press_draft(&draft, more).await;
    assert_eq!(panel.proposal.unwrap().changes.len(), 1);
}

/// A quality for anyone that brings exactly one other, and which.
async fn bringing(game: &SqlitePool) -> (String, String) {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, json_extract(data_json, '$.bonus.addqualities.addquality') FROM catalog
         WHERE edition = 'SR5' AND kind = 'qualities/qualities'
           AND json_type(data_json, '$.bonus.addqualities.addquality') = 'text'
           AND json_extract(data_json, '$.required') IS NULL
           AND json_extract(data_json, '$.careeronly') IS NULL
           AND json_extract(data_json, '$.hide') IS NULL
         ORDER BY name",
    )
    .fetch_all(game)
    .await
    .unwrap();
    rows.into_iter()
        .next()
        .expect("a quality that brings another")
}
