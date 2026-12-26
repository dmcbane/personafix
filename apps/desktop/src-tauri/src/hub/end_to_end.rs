//! A group with the real server program: a game master, the owner of a character and another
//! player, each with an own app folder.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use personafix_core::model::attributes::Metatype;
use personafix_core::model::edition::Edition;
use personafix_core::sheets::shared::Share;
use personafix_hub::protocol::Invitation;
use serde_json::json;
use sqlx::SqlitePool;

use super::commands::*;
use super::keep::{Keep, from};
use crate::commands::campaign::create_campaign_db;
use crate::commands::character::create_character_db;
use crate::commands::sheets::Data;
use crate::commands::test_support::setup_test_db;
use crate::error::AppError;
use crate::pages::Paper;

pub(super) const NOTHING: Share = Share {
    notes: false,
    description: false,
    portrait: false,
};

/// Where Cargo puts the program, after it is built.
pub(super) fn program() -> PathBuf {
    let built = Command::new(env!("CARGO"))
        .args(["build", "-p", "personafix-hub", "--message-format=json"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    assert!(built.status.success());
    let lines = String::from_utf8(built.stdout).unwrap();
    let mut messages = lines
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok());
    let found = messages.find_map(|m| Some(m["executable"].as_str()?.to_string()));
    found.unwrap().into()
}

pub(super) struct Running {
    child: Child,
    pub listen: String,
}

impl Running {
    pub fn start(program: &Path, data: &Path, listen: &str) -> Self {
        let mut child = Command::new(program)
            .arg("--data")
            .arg(data)
            .args(["serve", "--public", "127.0.0.1", "--listen", listen])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let first = lines.next().unwrap().unwrap();
        let listen = first.strip_prefix("Listening on ").unwrap().to_string();
        // It would stop at the first line that nobody reads.
        std::thread::spawn(move || lines.for_each(drop));
        Running { child, listen }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

pub(super) fn invitation_for_game_master(program: &Path, data: &Path) -> String {
    let made = Command::new(program)
        .arg("--data")
        .arg(data)
        .arg("invite-gm")
        .output()
        .unwrap();
    assert!(made.status.success());
    String::from_utf8(made.stdout).unwrap()
}

pub(super) struct Person {
    _folder: tempfile::TempDir,
    pub keep: Keep,
    pub hub: String,
}

impl Person {
    pub async fn joining(invitation: &str, name: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().join("hub"));
        let hub = joined(&keep, invitation, name).await;
        Person {
            _folder: folder,
            keep,
            hub,
        }
    }

    async fn seen(&self) -> Vec<ListedCharacter> {
        characters(&self.keep, &self.hub).await.unwrap()
    }

    async fn reads(&self, id: &str) -> Result<Opened, AppError> {
        open(&self.keep, None, &self.hub, id, "de", Paper::A4).await
    }
}

async fn joined(keep: &Keep, invitation: &str, name: &str) -> String {
    join(keep, invitation, name, "Friday").await.unwrap().id
}

pub(super) async fn invited(game_master: &Person, member: Option<String>) -> String {
    let made = invite(&game_master.keep, &game_master.hub, member).await;
    made.unwrap().invitation
}

/// On a thread like those of the app.
async fn send(owner: &Person, pool: &SqlitePool, share: Share) -> Result<(), AppError> {
    let (keep, hub, pool) = (owner.keep.clone(), owner.hub.clone(), pool.clone());
    let app = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let done = app.spawn(async move {
        let game = Data::Same(None);
        let seen = look(&pool, game, None, "a", share, "de", Paper::A4).await?;
        let to = target(&keep, &hub, &from("a"));
        upload(&keep, &pool, game, &to, &from("a"), share, &seen.print).await
    });
    let done = done.await.unwrap();
    app.shutdown_background();
    done
}

async fn state(owner: &Person, pool: &SqlitePool) -> CopyState {
    let all = copies(&owner.keep, pool, Data::Same(None), &from("a")).await;
    all.unwrap().copies.pop().unwrap()
}

async fn describe(pool: &SqlitePool, text: &str) {
    sqlx::query("INSERT OR REPLACE INTO character_details VALUES ('a', ?, NULL)")
        .bind(json!({ "background": text }).to_string())
        .execute(pool)
        .await
        .unwrap();
}

struct Group {
    gm: Person,
    owner: Person,
    other: Person,
    pool: SqlitePool,
}

impl Group {
    async fn uploads_and_shares(&self) {
        let Group {
            gm,
            owner,
            other,
            pool,
        } = self;
        // Uploaded, but not shared: for the owner and the game master only.
        send(owner, pool, NOTHING).await.unwrap();
        let id = state(owner, pool).await.id;
        assert_eq!(owner.seen().await[0].character.as_deref(), Some("a"));
        assert_eq!(gm.seen().await[0].about.owner_name, "Otto");
        assert!(other.seen().await.is_empty());
        let hidden = other.reads(&id).await.unwrap_err();
        let missing = other
            .reads(&"0123456789abcdef".repeat(4))
            .await
            .unwrap_err();
        assert_eq!(
            (&hidden.kind, &hidden.message),
            (&missing.kind, &missing.message)
        );
        let page = gm.reads(&id).await.unwrap();
        assert_eq!(json!(page.preview)["count"], 1);
        // The game master reads, but can't delete.
        let left = delete(&gm.keep, &gm.hub, &id, "Testa").await.unwrap();
        assert!(left.len() == 1 && left[0].why.is_some());
        give_up(&gm.keep, &left[0].hub, &left[0].id).unwrap();
        assert_eq!(gm.seen().await.len(), 1);

        // Shared, and hidden again.
        share(&owner.keep, &owner.hub, &id, true).await.unwrap();
        assert_eq!(other.seen().await[0].about.name, "Testa");
        other.reads(&id).await.unwrap();
        share(&owner.keep, &owner.hub, &id, false).await.unwrap();
        assert!(other.reads(&id).await.is_err());
        share(&owner.keep, &owner.hub, &id, true).await.unwrap();
    }

    async fn changes_a_character(&self) {
        let Group {
            owner, other, pool, ..
        } = self;
        let id = state(owner, pool).await.id;
        // A change makes the copy old only if others would see it.
        assert!(!state(owner, pool).await.out_of_date);
        describe(pool, "SECRET past of another kind").await;
        assert!(!state(owner, pool).await.out_of_date);
        let old = look(pool, Data::Same(None), None, "a", NOTHING, "en", Paper::A4).await;
        let old = old.unwrap();
        assert!(!old.content.contains("SECRET"));
        sqlx::query("UPDATE characters SET name = 'Testb' WHERE id = 'a'")
            .execute(pool)
            .await
            .unwrap();
        assert!(state(owner, pool).await.out_of_date);
        // What was looked at isn't what would be sent now.
        let (keep, hub) = (&owner.keep, &owner.hub);
        let refused = upload(
            keep,
            pool,
            Data::Same(None),
            &target(keep, hub, &from("a")),
            &from("a"),
            NOTHING,
            &old.print,
        )
        .await;
        assert!(refused.unwrap_err().message.contains("changed"));
        assert_eq!(other.seen().await[0].about.name, "Testa");
        send(owner, pool, NOTHING).await.unwrap();
        let now = state(owner, pool).await;
        // The same copy, still shared.
        assert!(now.shared && !now.out_of_date && now.id == id);
        assert_eq!(other.seen().await[0].about.name, "Testb");
        let told = Share {
            description: true,
            ..NOTHING
        };
        send(owner, pool, told).await.unwrap();
        assert_eq!(
            copies(keep, pool, Data::Same(None), &from("a"))
                .await
                .unwrap()
                .share,
            told
        );
    }

    async fn loses_a_key(&mut self) {
        let Group { gm, owner, .. } = self;
        // The owner loses the key. A new invitation brings back the same member with the same copies,
        // and the old key can be revoked.
        let member = members(&gm.keep, &gm.hub).await.unwrap();
        let member = member.into_iter().find(|m| m.name == "Otto").unwrap();
        owner.keep.set_key(&owner.hub, None).unwrap();
        let lost = characters(&owner.keep, &owner.hub).await.unwrap_err();
        assert_eq!(lost.kind, "hub_no_key");
        let line = invited(gm, Some(member.id.clone())).await;
        owner.hub = joined(&owner.keep, &line, "Otto").await;
        revoke_key(&gm.keep, &gm.hub, &member.keys[0].id)
            .await
            .unwrap();
        assert_eq!(list(&owner.keep).unwrap().len(), 1);
        assert_eq!(owner.seen().await[0].character.as_deref(), Some("a"));
    }

    async fn deletes_while_the_server_is_away(&self) {
        let Group { owner, other, .. } = self;
        let left = delete_everywhere(&owner.keep, &from("a")).await.unwrap();
        assert!(left[0].why.is_some() && left[0].name == "Testb");
        let gone = characters(&other.keep, &other.hub).await.unwrap_err();
        assert_eq!(gone.kind, "hub_away");
        assert_eq!(pending(&owner.keep).unwrap().len(), 1);
        assert_eq!(retry(&owner.keep, None).await.unwrap().len(), 1);
    }

    async fn tries_again(&self) {
        let Group {
            gm, owner, other, ..
        } = self;
        // It is still there, and is deleted when the player tries again.
        assert_eq!(other.seen().await.len(), 1);
        assert!(retry(&owner.keep, None).await.unwrap().is_empty());
        assert!(pending(&owner.keep).unwrap().is_empty());
        assert!(other.seen().await.is_empty() && gm.seen().await.is_empty());
    }

    async fn leaves(&self) {
        let Group {
            gm,
            owner,
            other,
            pool,
        } = self;
        // The owner deletes one, and it is gone for everybody.
        send(owner, pool, NOTHING).await.unwrap();
        let id = state(owner, pool).await.id;
        share(&owner.keep, &owner.hub, &id, true).await.unwrap();
        assert!(other.seen().await.len() == 1 && gm.seen().await.len() == 1);
        let left = delete(&owner.keep, &owner.hub, &id, "Testb").await;
        assert!(left.unwrap().is_empty() && pending(&owner.keep).unwrap().is_empty());
        assert!(other.seen().await.is_empty() && gm.seen().await.is_empty());
        assert_eq!(gm.reads(&id).await.unwrap_err().kind, "hub_not_there");
        assert!(owner.seen().await.is_empty());

        // Deleted from another computer: the player is told so, and the next one is a new copy.
        send(owner, pool, NOTHING).await.unwrap();
        let id = state(owner, pool).await.id;
        let member = list(&owner.keep).unwrap()[0].me.id.clone();
        let elsewhere = Person::joining(&invited(gm, Some(member)).await, "Otto").await;
        let left = delete(&elsewhere.keep, &elsewhere.hub, &id, "Testb").await;
        assert!(left.unwrap().is_empty());
        let told = send(owner, pool, NOTHING).await.unwrap_err();
        assert_eq!(told.kind, "hub_deleted");
        assert!(owner.seen().await.is_empty());

        // Leaving takes one's characters along, and so does being removed.
        send(owner, pool, NOTHING).await.unwrap();
        assert_eq!(gm.seen().await.len(), 1);
        leave(&owner.keep, &owner.hub).await.unwrap();
        assert!(gm.seen().await.is_empty() && list(&owner.keep).unwrap().is_empty());
        let all = members(&gm.keep, &gm.hub).await.unwrap();
        let gina = all.iter().find(|m| m.name == "Gina").unwrap();
        let own = revoke_key(&gm.keep, &gm.hub, &gina.keys[0].id).await;
        assert!(own.unwrap_err().message.contains("you are using"));
        let paula = all.iter().find(|m| m.name == "Paula").unwrap();
        remove_member(&gm.keep, &gm.hub, &paula.id).await.unwrap();
        let out = characters(&other.keep, &other.hub).await.unwrap_err();
        assert_eq!(out.kind, "hub_no_member");
    }
}

#[test]
fn a_group_shares_a_character() {
    // All of it in one is more than the usual stack holds without optimizing.
    let thread = std::thread::Builder::new().stack_size(16 << 20);
    let test = || {
        let runtime = tokio::runtime::Builder::new_current_thread();
        let runtime = { runtime }.enable_all().build().unwrap();
        runtime.block_on(all_of_it())
    };
    thread.spawn(test).unwrap().join().unwrap();
}

async fn all_of_it() {
    let program = program();
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("server");
    let server = Running::start(&program, &data, "127.0.0.1:0");
    let listen = server.listen.clone();

    let first = invitation_for_game_master(&program, &data);
    let gm = Person::joining(&first, "Gina").await;
    let line = invited(&gm, None).await;
    let owner = Person::joining(&line, "Otto").await;
    let other = Person::joining(&invited(&gm, None).await, "Paula").await;
    // An invitation works once.
    let late = join(&other.keep, &line, "Eve", "").await.unwrap_err();
    assert_eq!(late.kind, "hub_refused");
    // Players can't invite.
    let refused = invite(&owner.keep, &owner.hub, None).await.err().unwrap();
    assert_eq!(refused.kind, "hub_refused");

    let pool = setup_test_db().await;
    create_campaign_db(&pool, "c1", "Campaign", "SR5")
        .await
        .unwrap();
    let (edition, metatype) = (Edition::SR5, Metatype::Elf);
    create_character_db(&pool, "a", "c1", &edition, "Testa", &metatype, None)
        .await
        .unwrap();
    describe(&pool, "SECRET past").await;

    let mut group = Group {
        gm,
        owner,
        other,
        pool,
    };
    group.uploads_and_shares().await;
    group.changes_a_character().await;
    group.loses_a_key().await;

    drop(server);
    group.deletes_while_the_server_is_away().await;
    let server = Running::start(&program, &data, &listen);
    group.tries_again().await;
    group.leaves().await;
    let gm = &group.gm;

    // The game master loses the key, too.
    let line = invitation_for_game_master(&program, &data);
    let again = Person::joining(&line, "Gina").await;
    assert_eq!(members(&again.keep, &again.hub).await.unwrap().len(), 1);

    // Another server at the same address: nobody tells it anything.
    drop(server);
    let _stranger = Running::start(&program, &folder.path().join("other"), &listen);
    let stranger = characters(&gm.keep, &gm.hub).await.unwrap_err();
    assert_eq!(stranger.kind, "hub_stranger");
    let line = invitation_for_game_master(&program, &folder.path().join("other"));
    assert!(Invitation::read(&line).is_ok());
    // With an invitation it is another hub, beside the one before.
    let anew = join(&gm.keep, &line, "Gina", "").await.unwrap();
    assert!(anew.may_replace.is_empty() && list(&gm.keep).unwrap().len() == 2);
}
