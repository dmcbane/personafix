//! Requests as the app makes them, without a network.

use axum::body::{Body, Bytes};
use axum::http::Request;
use http_body_util::BodyExt;
use http_body_util::channel::{Channel, Sender};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::*;
use crate::protocol::{Code, MOST_BODY, MOST_BYTES, Me};
use crate::token::{Token, random_id};

struct Test {
    folder: tempfile::TempDir,
    hub: Arc<Hub>,
    router: Router,
}

struct Player {
    key: String,
    me: Me,
}

impl Test {
    async fn new(behind_proxy: bool, limits: Limits) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let hub = Arc::new(Hub {
            store: Store::open(folder.path()).await.unwrap(),
            limits,
            large: Large::default(),
            address: "example.org:8645".to_string(),
            trust: Trust::Roots,
            behind_proxy,
        });
        Test {
            router: web::router(hub.clone()),
            hub,
            folder,
        }
    }

    async fn plain() -> Self {
        Test::new(false, generous()).await
    }

    async fn send(&self, request: Request<Body>) -> (u16, Value) {
        let answer = self.router.clone().oneshot(request).await.unwrap();
        let status = answer.status().as_u16();
        assert_eq!(answer.headers()["cache-control"], "no-store");
        let body = answer.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    /// `ask`: such as "GET /characters".
    async fn ask(&self, key: &str, ask: &str, body: Value) -> (u16, Value) {
        let (method, path) = ask.split_once(' ').unwrap();
        let request = Request::builder().method(method).uri(format!("/v1{path}"));
        let request = match key {
            "" => request,
            key => request.header("authorization", format!("Bearer {key}")),
        };
        let body = match body {
            Value::Null => Body::empty(),
            body => Body::from(body.to_string()),
        };
        self.send(request.body(body).unwrap()).await
    }

    async fn player(&self, name: &str, game_master: bool) -> Player {
        let (key, me) = self.hub.store.somebody(name, game_master).await;
        let (key, me) = (key.reveal(), me.me);
        Player { key, me }
    }

    async fn see(&self, player: &Player, id: &str) -> (u16, Value) {
        let ask = format!("GET /characters/{id}");
        self.ask(&player.key, &ask, Value::Null).await
    }

    async fn upload(&self, player: &Player) -> String {
        let id = random_id().unwrap();
        let put = format!("PUT /characters/{id}");
        let (status, made) = self.ask(&player.key, &put, changed("first")).await;
        assert_eq!((status, &made["id"]), (200, &json!(id)), "{made}");
        id
    }
}

fn generous() -> Limits {
    let hour = Duration::from_secs(3600);
    Limits {
        addresses: limits::Counter::new(100_000, hour),
        keys: limits::Counter::new(100_000, hour),
        wrong: limits::Counter::new(100_000, hour),
    }
}

fn changed(content: &str) -> Value {
    let upload = json!({"name": "Testa", "edition": "SR5", "format": 1, "content": content});
    json!({"revision": 5, "shared": false, "upload": upload})
}

fn sharing(shared: bool, revision: i64) -> Value {
    json!({"shared": shared, "revision": revision})
}

fn code(answer: &(u16, Value)) -> Code {
    serde_json::from_value(answer.1["code"].clone()).unwrap_or_else(|e| panic!("{e}: {answer:?}"))
}

/// Who may do what: 200, or the code of the refusal, for each kind of person in this order.
#[tokio::test]
async fn everybody_may_do_what_the_table_says() {
    use Code::*;
    const DONE: Option<Code> = None;
    const NOT_THERE: Option<Code> = Some(NotThere);
    const NOT_YOURS: Option<Code> = Some(NotYours);
    const NO_KEY: Option<Code> = Some(NoKey);
    const REMOVED: Option<Code> = Some(NoMember);
    let people = [
        "owner",
        "GM",
        "member",
        "removed member",
        "revoked key",
        "no key",
    ];
    let asks = [
        ("GET", "", Value::Null),
        ("PUT", "", changed("second")),
        ("PUT", "/shared", sharing(true, 6)),
        ("PUT", "/shared", sharing(false, 7)),
        ("DELETE", "", Value::Null),
    ];
    let unshared = [
        [DONE, DONE, NOT_THERE, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_THERE, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_THERE, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_THERE, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_THERE, REMOVED, NO_KEY, NO_KEY],
    ];
    let shared = [
        [DONE, DONE, DONE, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_YOURS, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_YOURS, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_YOURS, REMOVED, NO_KEY, NO_KEY],
        [DONE, NOT_YOURS, NOT_YOURS, REMOVED, NO_KEY, NO_KEY],
    ];
    let listed = |shared: bool| [Some(true), Some(true), Some(shared), None, None, None];

    for (is_shared, table) in [(false, unshared), (true, shared)] {
        for (at, who) in people.iter().enumerate() {
            let t = Test::plain().await;
            let owner = t.player("Owner", false).await;
            let gm = t.player("GM", true).await;
            let member = t.player("Member", false).await;
            let removed = t.player("Removed", false).await;
            let (status, _) = t
                .ask(
                    &gm.key,
                    &format!("DELETE /members/{}", removed.me.id),
                    Value::Null,
                )
                .await;
            assert_eq!(status, 200);
            let revoked = t.player("Revoked", false).await;
            let key = Token::read(&revoked.key).unwrap().id();
            let (status, _) = t
                .ask(&gm.key, &format!("DELETE /keys/{key}"), Value::Null)
                .await;
            assert_eq!(status, 200);
            let keys = [
                &owner.key,
                &gm.key,
                &member.key,
                &removed.key,
                &revoked.key,
                "",
            ];
            let key = keys[at];

            for (ask, expected) in asks.iter().zip(&table) {
                // A new one each time, as some of this changes it.
                let id = t.upload(&owner).await;
                if is_shared {
                    let share = format!("PUT /characters/{id}/shared");
                    assert_eq!(t.ask(&owner.key, &share, sharing(true, 5)).await.0, 200);
                }
                let (method, path, body) = ask;
                let of = |id: &str| format!("{method} /characters/{id}{path}");
                let before = t.see(&owner, &id).await;
                let mut body = body.clone();
                if path.is_empty() && method == &"PUT" {
                    body["shared"] = is_shared.into();
                }
                let answer = t.ask(key, &of(&id), body.clone()).await;
                let what = format!("{who}: {method} {path}, shared: {is_shared}");
                match expected[at] {
                    None => assert_eq!(answer.0, 200, "{what}: {answer:?}"),
                    Some(expected) => {
                        assert_eq!(code(&answer), expected, "{what}");
                        let after = t.see(&owner, &id).await;
                        assert_eq!(after, before, "{what} did something");
                    }
                }
                if expected[at] == NOT_THERE {
                    // Exactly like one that its owner has deleted.
                    let gone = t.upload(&owner).await;
                    let delete = format!("DELETE /characters/{gone}");
                    assert_eq!(t.ask(&owner.key, &delete, Value::Null).await.0, 200);
                    let gone = t.ask(key, &of(&gone), body.clone()).await;
                    assert_eq!(gone, answer, "{what}");
                    if *method == "GET" || *path == "/shared" {
                        // And like one that was never there. The others can be done with a new id.
                        let never = t.ask(key, &of(&random_id().unwrap()), body.clone()).await;
                        assert_eq!(never, answer, "{what}");
                    }
                }
                if *method == "DELETE" && path.is_empty() && at == 0 {
                    assert_eq!(code(&t.see(&owner, &id).await), NotThere);
                }
                let delete = format!("DELETE /characters/{id}");
                t.ask(&owner.key, &delete, Value::Null).await;
            }

            let id = t.upload(&owner).await;
            let path = format!("/characters/{id}/shared");
            let set = sharing(is_shared, 6);
            t.ask(&owner.key, &format!("PUT {path}"), set).await;
            let list = t.ask(key, "GET /characters", Value::Null).await;
            match listed(is_shared)[at] {
                None if at == 3 => assert_eq!(code(&list), NoMember, "{who}"),
                None => assert_eq!(code(&list), NoKey, "{who}"),
                Some(sees) => {
                    let list = list.1.as_array().unwrap().clone();
                    assert_eq!(list.len(), usize::from(sees), "{who}, shared: {is_shared}");
                    for one in list {
                        assert_eq!(one["mine"], at == 0);
                        // Of no use to others.
                        assert_eq!(one["revision"].is_null(), at != 0);
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn only_the_game_master_looks_after_the_members() {
    let t = Test::plain().await;
    let (gm, player) = (t.player("GM", true).await, t.player("P", false).await);
    let key = Token::read(&player.key).unwrap().id();
    let all = [
        ("GET /members".to_string(), Value::Null),
        ("GET /invitations".to_string(), Value::Null),
        ("POST /invitations".to_string(), json!({"member": null})),
        ("DELETE /invitations/a".to_string(), Value::Null),
        (format!("DELETE /keys/{key}"), Value::Null),
        (format!("DELETE /members/{}", player.me.id), Value::Null),
    ];
    for (ask, body) in &all {
        let refused = t.ask(&player.key, ask, body.clone()).await;
        assert_eq!(code(&refused), Code::OnlyGameMaster, "{ask}");
        let refused = t.ask("", ask, body.clone()).await;
        assert_eq!(code(&refused), Code::NoKey, "{ask}");
    }
    t.upload(&player).await;
    let (_, members) = t.ask(&gm.key, "GET /members", Value::Null).await;
    let of = |m: &Value| (m["name"].clone(), m["characters"].clone());
    let mut counts: Vec<_> = members.as_array().unwrap().iter().map(of).collect();
    counts.sort_by_key(|c| c.0.to_string());
    assert_eq!(counts, [(json!("GM"), json!(0)), (json!("P"), json!(1))]);
    assert!(!members.to_string().contains(&player.key));

    // Somebody new, and the same member again on another computer.
    for (member, name) in [(None, "New"), (Some(&player.me.id), "P")] {
        let invite = json!({"member": member});
        let (status, invited) = t.ask(&gm.key, "POST /invitations", invite).await;
        assert_eq!(status, 200, "{invited}");
        let line = Invitation::read(invited["invitation"].as_str().unwrap()).unwrap();
        assert_eq!(line.address, "example.org:8645");
        let join = json!({"code": line.code.reveal(), "name": "New"});
        let (_, joined) = t.ask("", "POST /join", join.clone()).await;
        assert_eq!(joined["me"]["name"], name);
        assert_eq!(joined["me"]["game_master"], false);
        let again = t.ask("", "POST /join", join).await;
        assert_eq!(code(&again), Code::NoInvitation);
        let (_, mine) = t
            .ask(
                joined["key"].as_str().unwrap(),
                "GET /characters",
                Value::Null,
            )
            .await;
        assert_eq!(
            mine.as_array().unwrap().len(),
            usize::from(member.is_some())
        );
    }

    // Leaving takes the characters along.
    let (status, _) = t.ask(&player.key, "DELETE /me", Value::Null).await;
    assert_eq!(status, 200);
    // Whoever has the key is told so, also if the answer got lost the first time. Nobody else is.
    for ask in ["GET /me", "DELETE /me"] {
        let refused = t.ask(&player.key, ask, Value::Null).await;
        assert_eq!(code(&refused), Code::NoMember);
    }
    let mut wrong = player.key.clone();
    let other = if &wrong[20..21] == "A" { "B" } else { "A" };
    wrong.replace_range(20..21, other);
    let refused = t.ask(&wrong, "GET /me", Value::Null).await;
    assert_eq!(code(&refused), Code::NoKey);
    let (_, all) = t.ask(&gm.key, "GET /characters", Value::Null).await;
    assert!(all.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn an_upload_sent_twice_is_one_character_and_never_anothers() {
    let t = Test::plain().await;
    let (one, two) = (t.player("One", false).await, t.player("Two", false).await);
    let id = t.upload(&one).await;
    // What was shared stays so when it is brought up to date.
    let share = format!("PUT /characters/{id}/shared");
    t.ask(&one.key, &share, sharing(true, 5)).await;
    let put = format!("PUT /characters/{id}");
    let mut body = changed("second");
    body["shared"] = true.into();
    for _ in 0..2 {
        let (_, about) = t.ask(&one.key, &put, body.clone()).await;
        assert_eq!(about["shared"], true);
    }
    let (_, all) = t.ask(&one.key, "GET /characters", Value::Null).await;
    assert_eq!(all.as_array().unwrap().len(), 1);
    let (_, open) = t.see(&two, &id).await;
    assert_eq!(
        (&open["content"], &open["about"]["owner_name"]),
        (&json!("second"), &json!("One"))
    );
}

#[tokio::test]
async fn an_older_upload_changes_nothing() {
    let t = Test::plain().await;
    let owner = t.player("Owner", false).await;
    let id = t.upload(&owner).await;
    let put = format!("PUT /characters/{id}");
    for (revision, there) in [(7, "7"), (6, "7"), (5, "7"), (7, "7"), (8, "8")] {
        let mut body = changed(&revision.to_string());
        body["revision"] = revision.into();
        let answer = t.ask(&owner.key, &put, body).await;
        match revision.to_string() == there {
            true => assert_eq!(answer.0, 200),
            false => assert_eq!(code(&answer), Code::Older),
        }
        assert_eq!(t.see(&owner, &id).await.1["content"], there);
    }
}

/// The player has shared it from another computer, or stopped that, and doesn't know.
#[tokio::test]
async fn an_upload_is_only_for_those_that_the_player_knows_of() {
    let t = Test::plain().await;
    let (owner, other) = (t.player("O", false).await, t.player("P", false).await);
    let id = t.upload(&owner).await;
    let put = format!("PUT /characters/{id}");
    let share = format!("{put}/shared");
    let body = |content: &str, revision: i64, shared: bool| {
        let mut body = changed(content);
        body["revision"] = revision.into();
        body["shared"] = shared.into();
        body
    };
    let all = async || t.see(&owner, &id).await.1;
    for (shared, revision) in [(true, 10), (false, 20)] {
        t.ask(&owner.key, &share, sharing(shared, revision)).await;
        let before = all().await;
        let wrong = body("secret", revision + 1, !shared);
        let refused = t.ask(&owner.key, &put, wrong).await;
        assert_eq!(code(&refused), Code::SharedChanged);
        // Not even its revision counts.
        assert_eq!(all().await, before);
        assert_eq!(t.see(&other, &id).await.0 == 200, shared);
        // Too late is too late, whatever else is wrong.
        let late = t.ask(&owner.key, &put, body("x", 2, !shared)).await;
        assert_eq!(code(&late), Code::Older);
        let content = format!("known {shared}");
        let sent = t
            .ask(&owner.key, &put, body(&content, revision + 1, shared))
            .await;
        assert_eq!((sent.0, &sent.1["shared"]), (200, &json!(shared)));
        assert_eq!(all().await["content"], content);
    }
    // A new one is nobody else's.
    let new = format!("PUT /characters/{}", "f".repeat(64));
    let refused = t.ask(&owner.key, &new, body("x", 1, true)).await;
    assert_eq!(code(&refused), Code::SharedChanged);
    let listed = t.ask(&owner.key, "GET /characters", Value::Null).await;
    assert_eq!(listed.1.as_array().unwrap().len(), 1);
    let mut old = changed("x");
    old.as_object_mut().unwrap().remove("shared");
    assert_eq!(code(&t.ask(&owner.key, &put, old).await), Code::Odd);
}

/// Uploads and sharing count together: whatever was asked for last is how it stays.
#[tokio::test]
async fn sharing_that_comes_late_changes_nothing() {
    let t = Test::plain().await;
    let (owner, other) = (t.player("O", false).await, t.player("P", false).await);
    let gm = t.player("GM", true).await;
    let id = t.upload(&owner).await;
    let put = format!("PUT /characters/{id}");
    let share = format!("{put}/shared");
    for (shared, revision, done) in [
        (true, 7, true),
        (false, 9, true),
        (true, 8, false),
        (false, 9, true),
        (true, 10, true),
        (false, 9, false),
        (false, 11, true),
    ] {
        let before = t.see(&other, &id).await.0 == 200;
        let answer = t.ask(&owner.key, &share, sharing(shared, revision)).await;
        let after = match done {
            true => {
                let about = (&answer.1["shared"], &answer.1["revision"]);
                assert_eq!(about, (&json!(shared), &json!(revision)));
                shared
            }
            false => {
                assert_eq!(code(&answer), Code::Older);
                before
            }
        };
        assert_eq!(t.see(&other, &id).await.0 == 200, after, "{revision}");
    }
    // Shared, and then uploaded by an app that has heard nothing of that.
    let mut body = changed("newer");
    body["revision"] = 13.into();
    assert_eq!(t.ask(&owner.key, &put, body).await.0, 200);
    let late = t.ask(&owner.key, &share, sharing(true, 12)).await;
    assert_eq!(code(&late), Code::Older);
    assert_eq!(t.see(&other, &id).await.0, 404);
    // Others are told what they are always told, and not that they are late.
    let late = t.ask(&other.key, &share, sharing(true, 1)).await;
    assert_eq!(code(&late), Code::NotThere);
    let late = t.ask(&gm.key, &share, sharing(true, 1)).await;
    assert_eq!(code(&late), Code::NotYours);
    for odd in [
        Value::Null,
        json!({"shared": true}),
        json!({"revision": 20}),
    ] {
        assert_eq!(code(&t.ask(&owner.key, &share, odd).await), Code::Odd);
    }
}

/// Whatever is lost on the way and comes again or late.
#[tokio::test]
async fn what_is_deleted_never_comes_back() {
    let t = Test::plain().await;
    let (one, two) = (t.player("One", false).await, t.player("Two", false).await);
    let came = t.upload(&one).await;
    for id in [came, random_id().unwrap()] {
        let put = format!("PUT /characters/{id}");
        let delete = format!("DELETE /characters/{id}");
        for _ in 0..2 {
            assert_eq!(t.ask(&one.key, &delete, Value::Null).await.0, 200);
            let late = t.ask(&one.key, &put, changed("late")).await;
            assert_eq!(code(&late), Code::Deleted);
        }
        // Nor for somebody else, who doesn't learn why.
        for ask in [&put, &delete] {
            let refused = t.ask(&two.key, ask, changed("mine")).await;
            assert_eq!(code(&refused), Code::NotThere);
        }
    }
    let (_, all) = t.ask(&one.key, "GET /characters", Value::Null).await;
    assert_eq!(all, json!([]));
    // Another member can't make somebody's character impossible or delete it.
    let id = t.upload(&one).await;
    let delete = format!("DELETE /characters/{id}");
    let refused = t.ask(&two.key, &delete, Value::Null).await;
    assert_eq!(code(&refused), Code::NotThere);
    let put = format!("PUT /characters/{id}");
    assert_eq!(t.ask(&one.key, &put, changed("second")).await.0, 200);
}

#[tokio::test]
async fn odd_and_large_requests_are_refused() {
    let t = Test::plain().await;
    let player = t.player("P", false).await;
    let put = format!("PUT /characters/{}", random_id().unwrap());
    for id in ["a", &"A".repeat(64), &"g".repeat(64), &"0".repeat(65)] {
        for method in ["PUT", "DELETE"] {
            let ask = format!("{method} /characters/{id}");
            let refused = t.ask(&player.key, &ask, changed("first")).await;
            assert_eq!(code(&refused), Code::Odd, "{ask}");
        }
    }
    for (field, value) in [
        ("name", json!("a\nb")),
        ("name", json!("")),
        ("name", json!(7)),
        ("edition", json!("<b>")),
        ("format", json!(-1)),
    ] {
        let mut body = changed("first");
        body["upload"][field] = value;
        let refused = t.ask(&player.key, &put, body).await;
        assert_eq!(code(&refused), Code::Odd, "{field}");
    }
    for ask in ["GET /nowhere", "PATCH /me", "POST /characters", &put] {
        assert_eq!(code(&t.ask(&player.key, ask, Value::Null).await), Code::Odd);
    }
    let mut large = changed("");
    large["upload"]["content"] = "a".repeat(MOST_BYTES).into();
    assert_eq!(t.ask(&player.key, &put, large.clone()).await.0, 200);
    large["upload"]["content"] = "a".repeat(MOST_BYTES + 1).into();
    let refused = t.ask(&player.key, &put, large).await;
    assert_eq!(code(&refused), Code::TooLarge);

    let huge = || Body::from(vec![b' '; MOST_BODY + 1]);
    let request = |key: &str| {
        let request = Request::put(format!("/v1{}", &put[4..]));
        let request = request.header("authorization", format!("Bearer {key}"));
        request.body(huge()).unwrap()
    };
    assert_eq!(code(&t.send(request(&player.key)).await), Code::TooLarge);
    // Nothing is read from strangers.
    assert_eq!(code(&t.send(request("x")).await), Code::NoKey);
    let join = Request::post("/v1/join").body(Body::from(vec![b' '; 5000]));
    assert_eq!(code(&t.send(join.unwrap()).await), Code::TooLarge);
}

#[tokio::test]
async fn too_many_requests_and_guesses_are_refused() {
    let minute = Duration::from_secs(60);
    let few = |addresses, keys, wrong| Limits {
        addresses: limits::Counter::new(addresses, minute),
        keys: limits::Counter::new(keys, minute),
        wrong: limits::Counter::new(wrong, minute),
    };
    let from = |t: &Test, address: &str, key: &str, forwarded: &str| {
        let mut request = Request::get("/v1/me")
            .header("authorization", format!("Bearer {key}"))
            .header("x-forwarded-for", forwarded)
            .body(Body::empty())
            .unwrap();
        request
            .extensions_mut()
            .insert(Origin(address.parse().unwrap()));
        let answer = t.router.clone().oneshot(request);
        async { answer.await.unwrap().status().as_u16() }
    };

    let t = Test::new(false, few(3, 100, 100)).await;
    for i in 0..5 {
        // What the one who asks says about the address doesn't count.
        let status = from(&t, "10.0.0.1", "", &format!("10.9.9.{i}")).await;
        assert_eq!(status, if i < 3 { 401 } else { 429 });
    }
    assert_eq!(from(&t, "10.0.0.2", "", "").await, 401);
    // Those with a key aren't kept out by strangers in the same house.
    let key = t.player("P", false).await.key;
    assert_eq!(from(&t, "10.0.0.1", &key, "").await, 200);

    let t = Test::new(false, few(100, 2, 100)).await;
    let key = t.player("P", false).await.key;
    for (address, status) in [("10.0.0.1", 200), ("10.0.0.2", 200), ("10.0.0.3", 429)] {
        assert_eq!(from(&t, address, &key, "").await, status);
    }

    // Wrong keys and wrong codes count together, and then the right code doesn't work either.
    let t = Test::new(false, few(100, 100, 2)).await;
    let key = t.player("P", false).await.key;
    let wrong = Token::new().unwrap().reveal();
    let join = json!({"code": wrong, "name": "X"});
    assert_eq!(t.ask("", "POST /join", join).await.0, 403);
    assert_eq!(from(&t, "0.0.0.0", &wrong, "").await, 401);
    assert_eq!(from(&t, "0.0.0.0", &wrong, "").await, 429);
    let right = t.hub.store.invite_game_master(false).await.unwrap();
    let join = json!({"code": right.reveal(), "name": "X"});
    assert_eq!(t.ask("", "POST /join", join).await.0, 429);
    assert_eq!(from(&t, "0.0.0.0", &key, "").await, 200);

    // Behind a proxy the last address is the one that the proxy saw.
    let t = Test::new(true, few(1, 100, 100)).await;
    for (forwarded, status) in [
        ("10.0.0.1", 401),
        ("10.7.7.7, 10.0.0.1", 429),
        ("10.0.0.1, 10.0.0.2", 401),
    ] {
        assert_eq!(from(&t, "127.0.0.1", "", forwarded).await, status);
    }
    // A proxy that says nothing would make everybody the same one.
    let key = t.player("P", false).await.key;
    for forwarded in ["", "unknown"] {
        assert_eq!(from(&t, "127.0.0.1", &key, forwarded).await, 500);
    }
    assert_eq!(from(&t, "127.0.0.1", &key, "10.0.0.1").await, 200);
}

fn options(folder: &Path) -> Options {
    Options {
        folder: folder.join("data"),
        listen: "127.0.0.1:0".parse().unwrap(),
        public: Some("127.0.0.1".to_string()),
        certificate: Certificate::Own,
    }
}

#[tokio::test]
async fn the_address_is_remembered_and_a_proxy_needs_this_computer() {
    let folder = tempfile::tempdir().unwrap();
    assert!(invite_game_master(folder.path(), false).await.is_err());
    let nameless = Options {
        public: None,
        ..options(folder.path())
    };
    let refused = Server::start(nameless.clone()).await.err().unwrap();
    assert!(refused.contains("--public"));
    let first = Server::start(options(folder.path())).await.unwrap();
    let port = first.local().unwrap().port();
    assert_eq!(first.address(), format!("127.0.0.1:{port}"));
    drop(first);
    let again = Server::start(nameless).await.unwrap();
    assert!(again.address().starts_with("127.0.0.1:"));
    // While the server runs.
    let line = invite_game_master(&folder.path().join("data"), false)
        .await
        .unwrap();
    let invitation = Invitation::read(&line).unwrap();
    assert_eq!(invitation.address, again.address());
    assert!(matches!(invitation.trust, Trust::Certificate(_)));
    drop(again);

    let proxy = |listen: &str| Options {
        listen: listen.parse().unwrap(),
        certificate: Certificate::Proxy,
        public: Some("hub.example.org".to_string()),
        ..options(folder.path())
    };
    assert!(Server::start(proxy("0.0.0.0:0")).await.is_err());
    let server = Server::start(proxy("127.0.0.1:0")).await.unwrap();
    assert_eq!(server.address(), "hub.example.org:443");
    assert_eq!(server.hub.trust, Trust::Roots);
}

#[cfg(unix)]
#[tokio::test]
async fn nobody_else_on_the_computer_can_read_the_files() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let set = |path: &Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    drop(Server::start(options(folder.path())).await.unwrap());
    assert_eq!(mode(&data), 0o700);
    let files = || std::fs::read_dir(&data).unwrap().map(|f| f.unwrap().path());
    assert!(files().count() >= 3);
    let right = |file: &Path| if file.is_dir() { 0o700 } else { 0o600 };
    for file in files() {
        assert_eq!(mode(&file), right(&file), "{}", file.display());
        // As an older version or a copy from a backup may have left it.
        set(&file, right(&file) | 0o044);
    }
    drop(Server::start(options(folder.path())).await.unwrap());
    for file in files() {
        assert_eq!(mode(&file), right(&file), "{}", file.display());
    }

    // The folder can be one that has other uses, so that is for its owner to change.
    for open in [0o755, 0o750, 0o701] {
        set(&data, open);
        let refused = Server::start(options(folder.path())).await.err().unwrap();
        assert!(refused.contains("chmod 700"), "{refused}");
        assert!(
            invite_game_master(&data, false)
                .await
                .unwrap_err()
                .contains("chmod 700")
        );
        assert_eq!(mode(&data), open);
    }
}

/// A body whose end comes later.
async fn slow(start: &str) -> (Sender<Bytes>, Body) {
    let (mut rest, body) = Channel::new(4);
    rest.send_data(start.to_string().into()).await.unwrap();
    (rest, Body::new(body))
}

fn with_key(method: &str, path: &str, key: &str, body: Body) -> Request<Body> {
    let request = Request::builder().method(method).uri(format!("/v1{path}"));
    let request = request.header("authorization", format!("Bearer {key}"));
    request.body(body).unwrap()
}

/// Lets `work` go on as far as it can.
async fn begun<T>(work: &mut (impl Future<Output = T> + Unpin)) {
    let soon = tokio::time::timeout(Duration::from_millis(200), work).await;
    assert!(soon.is_err());
}

#[tokio::test]
async fn a_key_revoked_while_the_body_comes_changes_nothing() {
    let t = Test::plain().await;
    let (gm, thief) = (t.player("GM", true).await, t.player("X", true).await);
    let id = t.upload(&thief).await;
    let path = format!("/characters/{id}");
    let asks = [
        ("PUT", path.clone(), changed("late")),
        ("PUT", format!("{path}/shared"), sharing(true, 9)),
        ("POST", "/invitations".to_string(), json!({"member": null})),
    ];
    let mut held = vec![];
    for (method, path, body) in asks {
        let body = body.to_string();
        let (start, end) = body.split_at(body.len() / 2);
        let (rest, body) = slow(start).await;
        let mut asked = Box::pin(t.send(with_key(method, &path, &thief.key, body)));
        begun(&mut asked).await;
        held.push((asked, rest, end.to_string()));
    }
    let key = Token::read(&thief.key).unwrap().id();
    let revoke = format!("DELETE /keys/{key}");
    assert_eq!(t.ask(&gm.key, &revoke, Value::Null).await.0, 200);
    for (asked, mut rest, end) in held {
        rest.send_data(end.into()).await.unwrap();
        drop(rest);
        assert_eq!(code(&asked.await), Code::NoKey);
    }
    let (_, there) = t.see(&gm, &id).await;
    assert_eq!(
        (&there["content"], &there["about"]["shared"]),
        (&json!("first"), &json!(false))
    );
    let (_, open) = t.ask(&gm.key, "GET /invitations", Value::Null).await;
    assert_eq!(open, json!([]));
}

#[tokio::test]
async fn unknown_fields_are_refused_at_once() {
    let t = Test::plain().await;
    let player = t.player("P", false).await;
    let path = format!("/characters/{}", random_id().unwrap());
    for at in ["", "upload"] {
        let mut body = changed("a");
        match at {
            "" => body["x"] = json!([0, 0]),
            at => body[at]["x"] = json!([0, 0]),
        }
        let refused = t.ask(&player.key, &format!("PUT {path}"), body).await;
        assert_eq!(code(&refused), Code::Odd);
    }
}

#[tokio::test]
async fn a_change_is_finished_when_the_one_who_asked_breaks_off() {
    let t = Test::plain().await;
    let player = t.player("P", false).await;
    for wait in 0..20 {
        let id = t.upload(&player).await;
        let path = format!("/characters/{id}");
        let asked = t.send(with_key("DELETE", &path, &player.key, Body::empty()));
        let _ = tokio::time::timeout(Duration::from_micros(wait * 100), asked).await;
        tokio::time::sleep(Duration::from_millis(150)).await;
        let there = t.see(&player, &id).await.0 == 200;
        let files = std::fs::read_dir(t.folder.path().join(store::CONTENTS)).unwrap();
        assert_eq!(files.count(), usize::from(there), "{wait}");
        t.ask(&player.key, &format!("DELETE {path}"), Value::Null)
            .await;
    }
}

#[tokio::test]
async fn a_key_has_one_large_answer_at_a_time() {
    let t = Test::plain().await;
    let player = t.player("P", false).await;
    let path = format!("/characters/{}", random_id().unwrap());
    let large = changed(&"a".repeat(1 << 20));
    let put = format!("PUT {path}");
    assert_eq!(t.ask(&player.key, &put, large).await.0, 200);
    let get = || with_key("GET", &path, &player.key, Body::empty());
    let first = t.router.clone().oneshot(get()).await.unwrap();
    let mut second = t.router.clone().oneshot(get());
    begun(&mut second).await;
    // Small things go on.
    assert_eq!(
        t.ask(&player.key, "GET /characters", Value::Null).await.0,
        200
    );
    // Only when the last byte is on its way.
    let sent = first.into_body().collect().await.unwrap().to_bytes();
    begun(&mut second).await;
    drop(sent);
    let second = second.await.unwrap();
    assert_eq!(second.status(), 200);
    assert_eq!(second.headers()["content-type"], "application/json");
}

/// The same over a real line, where an answer that nobody reads waits in the server.
#[tokio::test]
async fn answers_that_nobody_reads_do_not_pile_up() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let folder = tempfile::tempdir().unwrap();
    let proxy = Options {
        certificate: Certificate::Proxy,
        ..options(folder.path())
    };
    let server = Server::start(proxy).await.unwrap();
    let to = server.local().unwrap();
    let (key, caller) = server.hub.store.somebody("P", false).await;
    let id = random_id().unwrap();
    let put: crate::protocol::Put =
        serde_json::from_value(changed(&"a".repeat(MOST_BYTES))).unwrap();
    server.hub.store.put(&caller, &id, put).await.unwrap();
    let running = tokio::spawn(server.run(std::future::pending()));
    let head = format!(
        "GET /v1/characters/{id} HTTP/1.1\r\nhost: x\r\nx-forwarded-for: 10.1.0.1\r\n\
         authorization: Bearer {}\r\n\r\n",
        key.reveal()
    );
    let mut both = vec![];
    for _ in 0..2 {
        let mut one = tokio::net::TcpStream::connect(to).await.unwrap();
        one.write_all(head.as_bytes()).await.unwrap();
        // The first has begun.
        tokio::time::sleep(Duration::from_millis(300)).await;
        both.push(one);
    }
    let (mut first, mut second) = (both.remove(0), both.remove(0));
    let mut start = [0; 12];
    first.read_exact(&mut start).await.unwrap();
    begun(&mut Box::pin(second.read_exact(&mut start))).await;
    drop(first);
    second.read_exact(&mut start).await.unwrap();
    assert_eq!(&start, b"HTTP/1.1 200");
    running.abort();
}

/// Without a key a whole body has little time, however steadily it comes.
#[tokio::test]
async fn strangers_cannot_stay() {
    let t = Test::plain().await;
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let (mut rest, body) = slow(" ").await;
    let steady = tokio::spawn(async move {
        while rest.send_data(" ".into()).await.is_ok() {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let join = Request::post("/v1/join").body(body).unwrap();
    assert_eq!(code(&t.send(join).await), Code::Odd);
    assert!(started.elapsed() < Duration::from_secs(12));
    steady.await.unwrap();
}

/// Connections that do nothing, from many addresses, or through a proxy.
#[tokio::test]
async fn a_full_house_has_room_for_those_with_a_key() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let folder = tempfile::tempdir().unwrap();
    let proxy = Options {
        certificate: Certificate::Proxy,
        ..options(folder.path())
    };
    let server = Server::start(proxy).await.unwrap();
    let to = server.local().unwrap();
    let (key, _) = server.hub.store.somebody("GM", true).await;
    let running = tokio::spawn(server.run(std::future::pending()));
    let mut idle = vec![];
    let join = async |from: &str| {
        let mut one = tokio::net::TcpStream::connect(to).await.unwrap();
        let head = format!(
            "POST /v1/join HTTP/1.1\r\nhost: x\r\nx-forwarded-for: {from}\r\n\
             content-length: 100\r\n\r\n"
        );
        one.write_all(head.as_bytes()).await.unwrap();
        one
    };
    let ask = async |from: &str| {
        let mut one = tokio::net::TcpStream::connect(to).await.unwrap();
        let head = format!(
            "GET /v1/me HTTP/1.1\r\nhost: x\r\nx-forwarded-for: {from}\r\n\
             authorization: Bearer {}\r\n\r\n",
            key.reveal()
        );
        one.write_all(head.as_bytes()).await.unwrap();
        let mut answer = String::new();
        let read = one.read_to_string(&mut answer);
        let read = tokio::time::timeout(Duration::from_secs(3), read).await;
        read.unwrap().unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{from}: {answer}");
    };
    for i in 0..places::STRANGERS + places::KNOWN + 50 {
        idle.push(join(&format!("10.0.{i}.1")).await);
    }
    ask("10.1.0.1").await;
    // All of them from the same house as the one with the key.
    for _ in 0..places::FROM_ONE {
        idle.push(join("10.2.0.1").await);
    }
    ask("10.2.0.1").await;
    running.abort();
}

#[tokio::test]
async fn a_folder_has_one_server_and_nothing_half_done() {
    let folder = tempfile::tempdir().unwrap();
    let first = Server::start(options(folder.path())).await.unwrap();
    let refused = Server::start(options(folder.path())).await.err().unwrap();
    assert!(refused.contains("Another server"), "{refused}");
    drop(first);
    let half = folder
        .path()
        .join("data")
        .join(format!("{}abc", private::HALF));
    std::fs::write(&half, "-----BEGIN PRIVATE KEY-----").unwrap();
    Server::start(options(folder.path())).await.unwrap();
    assert!(!half.exists());
}

#[test]
fn a_folder_outside_the_users_own_is_noticed() {
    let home = tempfile::tempdir().unwrap();
    let inside = home.path().join("a");
    std::fs::create_dir(&inside).unwrap();
    assert!(!is_outside(&inside, home.path()));
    assert!(is_outside(&inside.join(".."), &inside));
}
