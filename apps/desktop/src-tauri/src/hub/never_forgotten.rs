//! Every character of a member that is on a server is written down in the member's app. Checked with
//! the real server and its own database, with failures and an end of the app at the worst moments.

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use personafix_core::model::attributes::Metatype;
use personafix_core::model::edition::Edition;
use personafix_core::sheets::shared::Share;
use personafix_hub::protocol::Invitation;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::commands::*;
use super::end_to_end::{NOTHING, Person, Running, invitation_for_game_master, invited, program};
use super::keep::{Copy, Keep, State, from};
use super::snapshot;
use crate::commands::campaign::create_campaign_db;
use crate::commands::character::create_character_db;
use crate::commands::sheets::Data;
use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// Nobody is there.
    Away,
    /// The server does what it is asked for, and the answer gets lost.
    Unheard,
    /// The same, but the app is still waiting for the answer.
    Held,
    /// The answer comes, and the app can't write it down.
    Unwritten,
    /// The app hears nothing, and the server gets the request a good while later.
    Late,
    /// The same, but the server gets it when the test says so, see [`Between::arrive`].
    Later,
    /// What the app says goes nowhere, and it waits.
    Stuck,
}

/// Stands between the app and the server.
struct Between {
    address: String,
    fault: Arc<Mutex<Fault>>,
    folder: Arc<Mutex<PathBuf>>,
    later: Arc<Mutex<Vec<Kept>>>,
}

/// A request that the server is still to get.
struct Kept {
    server: TcpStream,
    said: Vec<u8>,
}

impl Kept {
    /// Whether the server has answered. Ends when it has been quiet for so long.
    async fn arrive(mut self, quiet: Duration) -> bool {
        let mut some = vec![0; 1 << 16];
        let mut answered = false;
        if self.server.write_all(&self.said).await.is_ok() {
            while let Ok(Ok(1..)) = tokio::time::timeout(quiet, self.server.read(&mut some)).await {
                answered = true;
            }
        }
        answered
    }
}

fn allow_writing(folder: &Path, yes: bool) {
    let mode = if yes { 0o700 } else { 0o500 };
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
}

impl Between {
    async fn new() -> (Self, tokio::sync::oneshot::Sender<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let between = Between {
            address: listener.local_addr().unwrap().to_string(),
            fault: Arc::new(Mutex::new(Fault::None)),
            folder: Arc::default(),
            later: Arc::default(),
        };
        let (tell, told) = tokio::sync::oneshot::channel::<String>();
        let (fault, folder) = (between.fault.clone(), between.folder.clone());
        let later = between.later.clone();
        tokio::spawn(async move {
            let server = told.await.unwrap();
            loop {
                let (app, _) = listener.accept().await.unwrap();
                let (fault, folder) = (*fault.lock().unwrap(), folder.lock().unwrap().clone());
                let server = TcpStream::connect(&server).await.unwrap();
                match fault {
                    Fault::Late => drop(tokio::spawn(pass_on_late(app, server, None))),
                    Fault::Later => {
                        drop(tokio::spawn(pass_on_late(app, server, Some(later.clone()))));
                    }
                    _ => drop(tokio::spawn(pass_on(app, server, fault, folder))),
                }
            }
        });
        (between, tell)
    }

    fn set(&self, fault: Fault) {
        *self.fault.lock().unwrap() = fault;
    }

    /// The server gets what was kept with [`Fault::Later`].
    async fn arrive(&self) {
        let kept = std::mem::take(&mut *self.later.lock().unwrap());
        assert!(!kept.is_empty(), "nothing was kept");
        for one in kept {
            assert!(one.arrive(Duration::from_secs(1)).await, "no answer");
        }
    }
}

/// Ends when one of the two does.
async fn pass_on(mut app: TcpStream, mut server: TcpStream, fault: Fault, folder: PathBuf) {
    if fault == Fault::Away {
        return;
    }
    let (mut from_app, mut from_server) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    if fault == Fault::Stuck {
        while matches!(app.read(&mut from_app).await, Ok(1..)) {}
        return;
    }
    // The first thing that the app says is its hello, and then comes the request.
    let mut said = 0;
    let mut unheard = false;
    let quiet = Duration::from_millis(if fault == Fault::Held { 20_000 } else { 150 });
    loop {
        tokio::select! {
            n = app.read(&mut from_app) => {
                let Ok(n @ 1..) = n else { return };
                said += 1;
                if said == 2 && fault == Fault::Unwritten {
                    allow_writing(&folder, false);
                }
                unheard = said > 1 && matches!(fault, Fault::Unheard | Fault::Held);
                if server.write_all(&from_app[..n]).await.is_err() {
                    return;
                }
            }
            n = server.read(&mut from_server) => {
                let Ok(n @ 1..) = n else {
                    if fault == Fault::Held {
                        tokio::time::sleep(quiet).await;
                    }
                    return;
                };
                if !unheard && app.write_all(&from_server[..n]).await.is_err() {
                    return;
                }
            }
            // By now the server is done.
            () = tokio::time::sleep(quiet), if unheard => return,
        }
    }
}

/// `later`: where it is kept until the test wants it to arrive.
async fn pass_on_late(
    mut app: TcpStream,
    mut server: TcpStream,
    later: Option<Arc<Mutex<Vec<Kept>>>>,
) {
    let mut some = vec![0; 1 << 16];
    let mut said = vec![];
    let quiet = Duration::from_millis(100);
    // The two greet each other, and all after that is kept.
    let Ok(n @ 1..) = app.read(&mut some).await else {
        return;
    };
    if server.write_all(&some[..n]).await.is_err() {
        return;
    }
    while let Ok(Ok(n @ 1..)) = tokio::time::timeout(quiet, server.read(&mut some)).await {
        if app.write_all(&some[..n]).await.is_err() {
            return;
        }
    }
    while let Ok(Ok(n @ 1..)) = tokio::time::timeout(quiet, app.read(&mut some)).await {
        said.extend(&some[..n]);
    }
    let kept = Kept { server, said };
    match later {
        // Before the app hears that nobody is there any more.
        Some(later) => later.lock().unwrap().push(kept),
        None => {
            drop(app);
            tokio::time::sleep(3 * quiet).await;
            kept.arrive(3 * quiet).await;
        }
    }
}

/// The app ends when the work has gone on so many times: between any two things that it does.
struct Killed<F> {
    work: Pin<Box<F>>,
    left: u64,
}

impl<F: Future> Future for Killed<F> {
    /// None: it didn't get to its end.
    type Output = Option<F::Output>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        if self.left == 0 {
            return Poll::Ready(None);
        }
        self.left -= 1;
        let done = self.work.as_mut().poll(context).map(Some);
        if done.is_pending() && self.left == 0 {
            return Poll::Ready(None);
        }
        done
    }
}

fn killed<F: Future>(work: F, left: u64) -> Killed<F> {
    let work = Box::pin(work);
    Killed { work, left }
}

const SEEDS: u64 = 8;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }
}

async fn send(keep: &Keep, pool: &SqlitePool, hub: &str, character: &str) -> Result<(), AppError> {
    send_with(keep, pool, hub, character, NOTHING).await
}

async fn send_with(
    keep: &Keep,
    pool: &SqlitePool,
    hub: &str,
    character: &str,
    share: Share,
) -> Result<(), AppError> {
    let game = Data::Same(None);
    let made = snapshot::make(pool, game, character, share).await?;
    let (source, to) = (from(character), target(keep, hub, &from(character)));
    upload(keep, pool, game, &to, &source, share, &made.print).await
}

/// A server with somebody who has two characters, and a computer elsewhere.
struct World {
    data: PathBuf,
    between: Between,
    gm: Person,
    owner: Person,
    /// The same player at another computer.
    elsewhere: Person,
    /// The same server under two addresses.
    hubs: Vec<String>,
    /// Copies that the player has given up.
    given_up: BTreeSet<String>,
    pool: SqlitePool,
    _server: Running,
    _folder: tempfile::TempDir,
}

fn at(between: &Between, line: &str, host: &str) -> String {
    let port = between.address.rsplit_once(':').unwrap().1;
    let mut invitation = Invitation::read(line).unwrap();
    invitation.address = format!("{host}:{port}");
    invitation.reveal()
}

impl World {
    async fn new(program: &Path) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("server");
        let (between, tell) = Between::new().await;
        let server = Running::start(program, &data, "127.0.0.1:0");
        tell.send(server.listen.clone()).unwrap();
        let line = invitation_for_game_master(program, &data);
        // Straight to the server, as nothing goes wrong there.
        let gm = Person::joining(&line, "Gina").await;
        let (owner, elsewhere) = Self::member(&gm, &between).await;
        // In memory it would be gone with the first connection that ends early.
        let campaign = SqliteConnectOptions::new()
            .filename(folder.path().join("campaign.srx"))
            .create_if_missing(true);
        let pool = SqlitePool::connect_with(campaign).await.unwrap();
        personafix_data::MIGRATOR.run(&pool).await.unwrap();
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        for id in ["a", "b"] {
            create_character_db(&pool, id, "c1", &Edition::SR5, id, &Metatype::Elf, None)
                .await
                .unwrap();
        }
        World {
            data,
            hubs: vec![owner.hub.clone()],
            between,
            gm,
            owner,
            elsewhere,
            given_up: BTreeSet::new(),
            pool,
            _server: server,
            _folder: folder,
        }
    }

    async fn member(gm: &Person, between: &Between) -> (Person, Person) {
        let line = invited(gm, None).await;
        let owner = Person::joining(&at(between, &line, "127.0.0.1"), "Otto").await;
        let line = invited(gm, Some(me(&owner.keep))).await;
        let elsewhere = Person::joining(&line, "Otto").await;
        *between.folder.lock().unwrap() = owner.keep.folder().to_path_buf();
        (owner, elsewhere)
    }

    /// The ids on the server, in its own database.
    async fn there(&self) -> BTreeSet<String> {
        let url = format!("sqlite:{}?mode=ro", self.data.join("hub.db").display());
        let pool = SqlitePool::connect(&url).await.unwrap();
        let all: Vec<String> = sqlx::query_scalar("SELECT id FROM characters")
            .fetch_all(&pool)
            .await
            .unwrap();
        pool.close().await;
        all.into_iter().collect()
    }

    /// Returns how many are on the server.
    async fn check(&self, what: &dyn std::fmt::Debug) -> usize {
        let there = self.there().await;
        let known = self.owner.keep.known().unwrap();
        for copy in &known.copies {
            assert!(known.hub(&copy.hub).is_ok(), "{copy:?} {what:#?}");
        }
        let mut written: BTreeSet<_> = known.copies.into_iter().map(|c| c.id).collect();
        written.extend(self.given_up.iter().cloned());
        assert!(there.is_subset(&written), "{there:?} {written:?} {what:#?}");
        there.len()
    }

    async fn is_member(&self) -> bool {
        let all = members(&self.gm.keep, &self.gm.hub).await.unwrap();
        let me = &self.elsewhere_me();
        all.iter().any(|m| m.id == *me)
    }

    fn elsewhere_me(&self) -> String {
        me(&self.elsewhere.keep)
    }

    /// Somebody who has left, or has forgotten the hub, comes again.
    async fn comes_again(&mut self) {
        let keep = &self.owner.keep;
        if !self.is_member().await {
            // Whatever got lost, leaving again puts it right.
            for hub in list(keep).unwrap() {
                leave(keep, &hub.id).await.unwrap();
            }
            let known = keep.known().unwrap();
            assert!(known.hubs.is_empty() && known.copies.is_empty());
            assert!(self.there().await.is_empty());
            (self.owner, self.elsewhere) = Self::member(&self.gm, &self.between).await;
            self.given_up.clear();
        } else if list(keep).unwrap().is_empty() {
            self.hubs.clear();
            self.joins_at("127.0.0.1").await;
        }
        self.hubs = list(&self.owner.keep)
            .unwrap()
            .into_iter()
            .map(|h| h.id)
            .collect();
    }

    async fn joins_at(&self, host: &str) {
        let line = invited(&self.gm, Some(self.elsewhere_me())).await;
        let line = at(&self.between, &line, host);
        join(&self.owner.keep, &line, "Otto", "").await.unwrap();
    }

    async fn deletes_elsewhere(&self) {
        let Person { keep, hub, .. } = &self.elsewhere;
        for one in characters(keep, hub).await.unwrap() {
            let left = delete(keep, hub, &one.about.id, "").await;
            assert!(left.unwrap().is_empty());
        }
    }
}

fn me(keep: &Keep) -> String {
    list(keep).unwrap()[0].me.id.clone()
}

async fn many_steps(program: &Path, seed: u64) {
    let mut world = World::new(program).await;
    let mut dice = Dice(seed);
    let (mut done, mut full) = (vec![], 0);
    for step in 0..60 {
        world.comes_again().await;
        if step % 15 == 7 {
            let host = ["127.0.0.1", "localhost"][step / 15 % 2];
            world.joins_at(host).await;
            world.comes_again().await;
        }
        let fault = [
            Fault::None,
            Fault::None,
            Fault::Away,
            Fault::Unheard,
            Fault::Unwritten,
            Fault::Late,
        ][dice.roll(6) as usize];
        let hub = &world.hubs[dice.roll(world.hubs.len() as u64) as usize];
        let character = ["a", "b"][dice.roll(2) as usize];
        // Some end early.
        let left = [3 + dice.roll(40), u64::MAX, u64::MAX][dice.roll(3) as usize];
        let action = dice.roll(20);
        done.push(format!("{action} {fault:?} {character} {hub:.4} {left}"));
        // What fails has to be told, but that isn't looked at here.
        let (keep, pool) = (&world.owner.keep, &world.pool);
        let before = keep.known().unwrap();
        let ids = |known: &super::keep::Known, hub: Option<&str>| {
            let copies = known.copies.iter();
            let copies = copies.filter(|c| hub.is_none_or(|h| c.hub == h));
            copies.map(|c| c.id.clone()).collect::<BTreeSet<_>>()
        };
        // Another window or another running app.
        let other = &Keep::at(keep.folder().to_path_buf());
        world.between.set(fault);
        match action {
            0..=3 => drop(killed(send(keep, pool, hub, character), left).await),
            4 => drop(killed(delete_everywhere(keep, &from(character)), left).await),
            5 => {
                if let Some(c) = before.copies.first() {
                    drop(killed(delete(keep, &c.hub, &c.id, "Name"), left).await);
                }
            }
            6 => drop(killed(retry(keep, None), left).await),
            7 => {
                let source = from(character);
                let all = async {
                    tokio::join!(
                        send(keep, pool, hub, character),
                        send(other, pool, hub, character),
                        delete_everywhere(other, &source),
                        retry(keep, None),
                    )
                };
                drop(killed(all, left).await)
            }
            8 => {
                let all = async {
                    tokio::join!(
                        send(keep, pool, hub, "a"),
                        leave(other, hub),
                        send(other, pool, hub, "b"),
                    )
                };
                drop(killed(all, left).await)
            }
            9 => drop(killed(leave(keep, hub), left).await),
            10 => {
                // The player says that it may stay there, also what is just being sent.
                let all =
                    async { tokio::join!(send(other, pool, hub, character), forget(keep, hub)) };
                let all = killed(all, u64::MAX).await.unwrap();
                if all.1.is_err() {
                    world.between.set(Fault::None);
                    allow_writing(keep.folder(), true);
                    forget(keep, hub).await.unwrap();
                }
                // What is late has to be there by now.
                tokio::time::sleep(Duration::from_secs(1)).await;
                // Given up are those that are nowhere else, also under the other name.
                let left = ids(&keep.known().unwrap(), None);
                let there = world.there().await;
                let mut gone = ids(&before, Some(hub));
                gone.extend(there);
                world.given_up.extend(gone.difference(&left).cloned());
            }
            11 | 12 if world.hubs.len() == 2 => {
                let new = world.hubs.iter().find(|h| *h != hub).unwrap();
                let all = async {
                    tokio::join!(send(other, pool, hub, character), replace(keep, hub, new))
                };
                drop(killed(all, left).await)
            }
            13 => world.deletes_elsewhere().await,
            _ => drop(killed(send(keep, pool, hub, character), left).await),
        }
        if fault == Fault::Unwritten {
            // What was broken off may only now get to that.
            tokio::time::sleep(Duration::from_millis(200)).await;
            allow_writing(world.owner.keep.folder(), true);
        }
        world.between.set(Fault::None);
        if matches!(action, 8 | 9) {
            // Otherwise the player is thrown out while coming again.
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        // There is no way back from a deletion.
        let known = world.owner.keep.known().unwrap();
        for was in before.copies.iter().filter(|c| c.is_deleting()) {
            let mut now = known.copies.iter().filter(|c| c.id == was.id);
            assert!(now.all(|c| c.is_deleting()), "{done:#?}");
        }
        full += usize::from(world.check(&(seed, &done)).await > 0);
    }
    assert!(full > 15, "seed {seed}: {full}");

    // And all of it can be deleted in the end.
    tokio::time::sleep(Duration::from_secs(1)).await;
    world.comes_again().await;
    let keep = &world.owner.keep;
    for character in ["a", "b"] {
        let left = delete_everywhere(keep, &from(character)).await.unwrap();
        assert!(left.is_empty(), "seed {seed}: {left:?} {done:#?}");
    }
    assert!(retry(keep, None).await.unwrap().is_empty());
    assert!(keep.known().unwrap().copies.is_empty());
    let left = world.there().await;
    assert!(left.is_subset(&world.given_up), "seed {seed}: {done:#?}");
}

/// Each action again and again, ending one moment later each time.
async fn every_moment(program: &Path) {
    let mut world = World::new(program).await;
    for action in ["send", "delete", "leave", "retry"] {
        for moment in 1.. {
            world.comes_again().await;
            let World { owner, pool, .. } = &world;
            let (keep, hub) = (&owner.keep, &owner.hub);
            if action != "send" {
                send(keep, pool, hub, "a").await.unwrap();
            }
            let whole = match action {
                "send" => killed(send(keep, pool, hub, "a"), moment).await.is_some(),
                "delete" => killed(delete_everywhere(keep, &from("a")), moment)
                    .await
                    .is_some(),
                "leave" => killed(leave(keep, hub), moment).await.is_some(),
                _ => {
                    keep.change(|k| k.copies[0].state = State::Deleting)
                        .unwrap();
                    killed(retry(keep, None), moment).await.is_some()
                }
            };
            world.check(&(action, moment)).await;
            // The server may still be at it.
            tokio::time::sleep(Duration::from_millis(100)).await;
            world.check(&(action, moment)).await;
            if whole {
                break;
            }
            if action == "send" {
                assert!(
                    delete_everywhere(&world.owner.keep, &from("a"))
                        .await
                        .unwrap()
                        .is_empty()
                );
                tokio::time::sleep(Duration::from_millis(100)).await;
                assert!(world.there().await.is_empty(), "{moment}");
            }
        }
    }

    // The app has written it down, and ends before the server gets it.
    let World { owner, pool, .. } = &world;
    let keep = &owner.keep;
    delete_everywhere(keep, &from("a")).await.unwrap();
    world.between.set(Fault::Stuck);
    tokio::select! {
        done = send(keep, pool, &owner.hub, "a") => panic!("{done:?}"),
        () = async {
            while keep.known().unwrap().copies.is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        } => {}
    }
    world.between.set(Fault::None);
    assert_eq!(world.check(&"only written").await, 0);
    assert!(world.there().await.is_empty());
    assert_eq!(keep.known().unwrap().copies[0].uploaded, None);

    // The server has it, and the app ends before it hears that.
    delete_everywhere(keep, &from("a")).await.unwrap();
    world.between.set(Fault::Held);
    tokio::select! {
        done = send(keep, pool, &owner.hub, "a") => panic!("{done:?}"),
        () = async {
            while world.there().await.is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        } => {}
    }
    world.between.set(Fault::None);
    assert_eq!(world.check(&"held").await, 1);
    assert_eq!(keep.known().unwrap().copies[0].uploaded, None);
    assert!(
        delete_everywhere(keep, &from("a"))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(world.there().await.is_empty());
}

/// The answer to an upload is lost, the player deletes the character, and only then does the server
/// get the upload.
async fn a_late_upload(program: &Path) {
    let world = World::new(program).await;
    let Person { keep, hub, .. } = &world.owner;
    for character in ["a", "b"] {
        world.between.set(Fault::Later);
        let lost = send(keep, &world.pool, hub, character).await.unwrap_err();
        assert_eq!(lost.kind, "hub_away");
        world.between.set(Fault::None);
        if character == "a" {
            assert!(
                delete_everywhere(keep, &from("a"))
                    .await
                    .unwrap()
                    .is_empty()
            );
        }
        world.between.arrive().await;
        let came = usize::from(character == "b");
        assert_eq!(world.check(&character).await, came);
        assert_eq!(world.there().await.len(), came);
    }
}

/// An upload with the background is lost, the player sends the character without it, and only then
/// does the server get the first one.
async fn a_late_upload_after_a_newer_one(program: &Path) {
    let world = World::new(program).await;
    let (Person { keep, hub, .. }, pool) = (&world.owner, &world.pool);
    sqlx::query("INSERT INTO character_details VALUES ('a', ?, NULL)")
        .bind(r#"{"background": "TOLDMARK"}"#)
        .execute(pool)
        .await
        .unwrap();
    let told = Share {
        description: true,
        ..NOTHING
    };
    let has_it = async || {
        let files = std::fs::read_dir(world.data.join("characters")).unwrap();
        let mut all = files.map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap());
        all.any(|text| text.contains("TOLDMARK"))
    };
    // For the first upload and for a later one.
    for _ in 0..2 {
        world.between.set(Fault::Later);
        let lost = send_with(keep, pool, hub, "a", told).await.unwrap_err();
        assert_eq!(lost.kind, "hub_away");
        world.between.set(Fault::None);
        send(keep, pool, hub, "a").await.unwrap();
        assert!(!has_it().await);
        world.between.arrive().await;
        assert_eq!(world.check(&"late").await, 1);
        assert!(!has_it().await, "the old one is back");
        // It would be there otherwise.
        send_with(keep, pool, hub, "a", told).await.unwrap();
        assert!(has_it().await);
    }
}

/// The player shares the character, hears nothing, and says no. Only then does the server get the
/// first request.
async fn late_sharing_after_a_no(program: &Path) {
    let world = World::new(program).await;
    let (Person { keep, hub, .. }, pool) = (&world.owner, &world.pool);
    let other = Person::joining(&invited(&world.gm, None).await, "Paula").await;
    let seen = async || {
        !characters(&other.keep, &other.hub)
            .await
            .unwrap()
            .is_empty()
    };
    send(keep, pool, hub, "a").await.unwrap();
    let copy = || keep.known().unwrap().copies[0].clone();
    let id = copy().id;
    for then in ["no", "upload", "upload that it overtakes"] {
        world.between.set(Fault::Later);
        let lost = share(keep, hub, &id, true).await.unwrap_err();
        assert_eq!(lost.kind, "hub_away");
        assert!(copy().shared, "the group may see it");
        world.between.set(Fault::None);
        match then {
            "no" => share(keep, hub, &id, false).await.unwrap(),
            _ => {
                // The app thought that the group may see it, and says that it doesn't.
                let refused = send(keep, pool, hub, "a").await.unwrap_err();
                assert_eq!(refused.kind, "hub_shared_changed");
                assert!(refused.message.contains("can't read"), "{refused:?}");
                if then != "upload" {
                    // Nothing newer has been done there, so it counts, and the player is told.
                    world.between.arrive().await;
                    let refused = send(keep, pool, hub, "a").await.unwrap_err();
                    assert!(refused.message.contains("your group can read this copy"));
                    assert!(copy().shared && seen().await);
                    share(keep, hub, &id, false).await.unwrap();
                    assert!(!copy().shared && !seen().await);
                    continue;
                }
                send(keep, pool, hub, "a").await.unwrap();
            }
        }
        assert!(!copy().shared && !seen().await);
        world.between.arrive().await;
        assert!(!seen().await, "{then}: it is shared after all");
    }

    // Two computers of the player, one with a clock that is an hour ahead. The last click counts.
    let there = &world.elsewhere;
    for _ in 0..2 {
        keep.change(|k| k.copies[0].revision += 3_600_000).unwrap();
        share(keep, hub, &id, true).await.unwrap();
        assert!(seen().await);
        share(&there.keep, &there.hub, &id, false).await.unwrap();
        assert!(!seen().await);
        keep.change(|k| k.copies[0].revision = 0).unwrap();
        let refused = send(keep, pool, hub, "a").await.unwrap_err();
        assert_eq!(refused.kind, "hub_shared_changed");
        assert!(refused.message.contains("can't read"), "{refused:?}");
        send(keep, pool, hub, "a").await.unwrap();
        share(keep, hub, &id, true).await.unwrap();
        assert!(seen().await);
    }

    // Shared elsewhere: notes for the game master alone don't go to all.
    share(keep, hub, &id, false).await.unwrap();
    keep.change(|k| k.copies[0].revision = 0).unwrap();
    share(&there.keep, &there.hub, &id, true).await.unwrap();
    let before = characters(&there.keep, &there.hub).await.unwrap();
    let refused = send(keep, pool, hub, "a").await.unwrap_err();
    assert!(refused.message.contains("your group can read this copy"));
    let after = characters(&there.keep, &there.hub).await.unwrap();
    assert_eq!(after[0].about, before[0].about);
    assert!(copy().shared);
    send(keep, pool, hub, "a").await.unwrap();
    assert!(seen().await);

    // The list of the hub also says it, but not if it is older than what was clicked here.
    share(&there.keep, &there.hub, &id, false).await.unwrap();
    keep.change(|k| k.copies[0].revision += 3_600_000).unwrap();
    characters(keep, hub).await.unwrap();
    assert!(copy().shared);
    keep.change(|k| k.copies[0].revision = 0).unwrap();
    characters(keep, hub).await.unwrap();
    assert!(!copy().shared);
}

fn run(work: impl AsyncFnOnce()) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(work());
}

/// It takes more of the stack without optimizing.
fn thread() -> std::thread::Builder {
    std::thread::Builder::new().stack_size(16 << 20)
}

#[test]
fn a_copy_that_may_be_on_a_server_is_never_forgotten() {
    let program = &program();
    std::thread::scope(|s| {
        for seed in 1..=SEEDS {
            let test = move || run(async || many_steps(program, seed).await);
            thread().spawn_scoped(s, test).unwrap();
        }
    });
}

#[test]
fn the_app_can_end_at_every_moment() {
    let program = program();
    let test = move || {
        run(async || {
            every_moment(&program).await;
        })
    };
    thread().spawn(test).unwrap().join().unwrap();
}

#[test]
fn what_comes_late_changes_nothing() {
    let program = program();
    let test = move || {
        run(async || {
            a_late_upload(&program).await;
            a_late_upload_after_a_newer_one(&program).await;
            late_sharing_after_a_no(&program).await;
        })
    };
    thread().spawn(test).unwrap().join().unwrap();
}

/// Only somebody who changes the file can do this.
#[tokio::test]
async fn an_odd_entry_does_not_stop_the_others() {
    let folder = tempfile::tempdir().unwrap();
    let keep = Keep::at(folder.path().to_path_buf());
    let copy = |hub: &str, id: &str| Copy {
        hub: hub.to_string(),
        id: id.to_string(),
        source: Some(from("a")),
        name: "Testa".to_string(),
        state: State::Deleting,
        revision: 0,
        print: None,
        uploaded: None,
        shared: false,
    };
    let id = "0".repeat(64);
    let copies = [copy("../x", &id), copy("gone", "odd"), copy("gone", &id)];
    keep.change(|k| k.copies.extend(copies)).unwrap();
    assert_eq!(pending(&keep).unwrap().len(), 3);
    for left in [
        retry(&keep, None).await.unwrap(),
        delete_everywhere(&keep, &from("a")).await.unwrap(),
    ] {
        assert!(left.len() == 3 && left.iter().all(|l| l.why.is_some()));
    }
    for one in pending(&keep).unwrap() {
        give_up(&keep, &one.hub, &one.id).unwrap();
    }
    assert!(pending(&keep).unwrap().is_empty());
}
