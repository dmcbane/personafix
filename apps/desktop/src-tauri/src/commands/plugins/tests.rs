use super::*;
use crate::commands::campaign::create_campaign_db;
use crate::commands::character::create_character_db;
use crate::commands::ledger::apply_event_db;
use crate::commands::test_support::{game_file, setup_test_db};
use crate::plugins::answer::question;
use crate::plugins::package::tests::folder;
use crate::plugins::run::tests::module;
use personafix_core::model::{attributes::Metatype, house_rules::CustomRef};
use serde_json::json;
use tempfile::TempDir;

#[path = "../../../tests/replies/mod.rs"]
mod replies;
use replies::replies;

struct Place {
    home: TempDir,
    pool: SqlitePool,
}

const WANTS: &str = r#"["read_character", "propose_changes", "keep_data"]"#;

fn manifest(id: &str, wants: &str) -> String {
    format!(r#"{{"interface": 1, "id": "{id}", "name": "The {id}", "wants": {wants}}}"#)
}

impl Place {
    async fn new() -> Place {
        let pool = setup_test_db().await;
        let made = create_campaign_db(&pool, "c1", "Campaign", "SR5").await;
        made.unwrap();
        let (sr5, human) = (Edition::SR5, Metatype::Human);
        let made = create_character_db(&pool, "a", "c1", &sr5, "Razor", &human, None).await;
        made.unwrap();
        Place {
            home: tempfile::tempdir().unwrap(),
            pool,
        }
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
            game: None,
            character: "a",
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
        let shown = Shown::new(&loaded.character, plain(&loaded.subject()));
        let data = json!("private");
        let asked = question(&manifest, &Event::Open, Edition::SR5, &shown, Some(&data));
        serde_json::from_slice(&asked.unwrap()).unwrap()
    };
    let bare = json!({
        "interface": 1, "event": {"kind": "open"}, "edition": "SR5",
        "character": null, "data": null,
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
