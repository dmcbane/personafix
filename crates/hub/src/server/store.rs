//! What the server keeps: one SQLite file, and a file for the content of each character.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{FromRow, Row, Sqlite, SqlitePool, Transaction};

use super::private;
use crate::protocol::{
    Character, Code, Key, Listed, Me, Member, OpenInvitation, Put, Sharing, Upload,
};
use crate::token::{Token, random_id};

pub const FILE: &str = "hub.db";
/// The folder with the contents, in files with random names.
pub const CONTENTS: &str = "characters";
pub const DAYS: i64 = 7;
const HOUR: i64 = 60 * 60;

const MOST_MEMBERS: i64 = 50;
const MOST_OPEN: i64 = 50;
pub const MOST_CHARACTERS: i64 = 50;
/// Of all characters of a member together.
const MOST_OF_MEMBER: i64 = 100 << 20;
/// Deleted ids of a member. Nobody gets there by playing.
const MOST_GRAVES: i64 = 2_000;

/// Why something wasn't done.
#[derive(Debug)]
pub enum Refused {
    /// For the one who asked.
    Code(Code),
    /// For the one who runs the server.
    Broken(String),
}

impl From<Code> for Refused {
    fn from(code: Code) -> Self {
        Refused::Code(code)
    }
}

impl From<sqlx::Error> for Refused {
    fn from(e: sqlx::Error) -> Self {
        Refused::Broken(e.to_string())
    }
}

impl From<std::io::Error> for Refused {
    fn from(e: std::io::Error) -> Self {
        Refused::Broken(e.to_string())
    }
}

impl From<getrandom::Error> for Refused {
    fn from(e: getrandom::Error) -> Self {
        Refused::Broken(e.to_string())
    }
}

pub type Done<T> = Result<T, Refused>;

pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |s| s.as_secs() as i64)
}

/// Somebody with a key.
#[derive(Debug, Clone)]
pub struct Caller {
    pub me: Me,
    pub key: String,
}

/// What an id is to the one who asks.
#[derive(Debug, PartialEq)]
enum Place {
    Mine,
    /// It was, and is deleted.
    Grave,
    /// Never heard of.
    Free,
}

pub struct Store {
    pool: SqlitePool,
    contents: PathBuf,
}

const LISTED: &str = "SELECT c.id, c.owner, m.name AS owner_name, c.name, c.edition, \
     c.format, c.shared, c.created, c.updated, c.revision, c.bytes \
     FROM characters c JOIN members m ON m.id = c.owner";

fn listed(row: &sqlx::sqlite::SqliteRow, caller: &Me) -> Result<Listed, sqlx::Error> {
    let owner: String = row.try_get("owner")?;
    let mine = owner == caller.id;
    let revision: i64 = row.try_get("revision")?;
    Ok(Listed {
        id: row.try_get("id")?,
        mine,
        revision: mine.then_some(revision),
        owner,
        owner_name: row.try_get("owner_name")?,
        name: row.try_get("name")?,
        edition: row.try_get("edition")?,
        format: row.try_get("format")?,
        shared: row.try_get("shared")?,
        created: row.try_get("created")?,
        updated: row.try_get("updated")?,
        bytes: row.try_get("bytes")?,
    })
}

impl Store {
    /// Nothing that is deleted stays in a file: there is no log beside the database, whose free places
    /// are overwritten, and what SQLite writes elsewhere for a moment stays in memory.
    pub async fn open(folder: &Path) -> Result<Self, String> {
        let path = folder.join(FILE);
        // SQLite gives its journal the rights of this file.
        private::make(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let contents = folder.join(CONTENTS);
        private::own_folder(&contents).map_err(|e| format!("{}: {e}", contents.display()))?;
        let options = SqliteConnectOptions::new()
            .filename(path)
            .journal_mode(SqliteJournalMode::Delete)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(10))
            .pragma("secure_delete", "ON")
            .pragma("temp_store", "MEMORY");
        let pool = SqlitePoolOptions::new().max_connections(1);
        let pool = pool.connect_with(options).await;
        let pool = pool.map_err(|e| format!("{FILE} can't be opened: {e}"))?;
        let made = sqlx::migrate!("./migrations").run(&pool).await;
        made.map_err(|e| format!("{FILE} can't be used: {e}"))?;
        Ok(Store { pool, contents })
    }

    /// Takes away contents that no character has any more, and all traces in the database: SQLite
    /// leaves copies of rows behind when it moves them from page to page. Only for the server, as it
    /// alone knows that no upload is under way. Also at the start, if it ended in between.
    pub async fn clean(&self) -> Done<()> {
        let mut db = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let used: Vec<String> = sqlx::query_scalar("SELECT file FROM characters")
            .fetch_all(&mut *db)
            .await?;
        let contents = self.contents.clone();
        let sweep = move || {
            let used: HashSet<String> = used.into_iter().collect();
            for file in std::fs::read_dir(&contents)? {
                let file = file?;
                if !file.file_name().to_str().is_some_and(|n| used.contains(n)) {
                    std::fs::remove_file(file.path())?;
                }
            }
            private::sync(&contents)
        };
        beside(sweep).await?;
        db.commit().await?;
        // It is small without the contents.
        sqlx::query("VACUUM").execute(&self.pool).await?;
        Ok(())
    }

    /// For a change by somebody whose key may have been revoked since the request began.
    async fn begin(&self, by: &Caller) -> Done<Transaction<'static, Sqlite>> {
        let mut db = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let there: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM keys WHERE id = ?")
            .bind(&by.key)
            .fetch_one(&mut *db)
            .await?;
        match there {
            0 => Err(Code::NoKey.into()),
            _ => Ok(db),
        }
    }

    /// The same for what only a game master may do.
    async fn begin_as_game_master(&self, by: &Caller) -> Done<Transaction<'static, Sqlite>> {
        match by.me.game_master {
            true => self.begin(by).await,
            false => Err(Code::OnlyGameMaster.into()),
        }
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }

    pub async fn setting(&self, name: &str) -> Done<Option<String>> {
        let found = sqlx::query_scalar("SELECT value FROM settings WHERE name = ?");
        Ok(found.bind(name).fetch_optional(&self.pool).await?)
    }

    pub async fn set(&self, name: &str, value: &str) -> Done<()> {
        sqlx::query("INSERT OR REPLACE INTO settings (name, value) VALUES (?, ?)")
            .bind(name)
            .bind(value)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // -- Invitations and keys --

    pub async fn invite(&self, by: &Caller, member: Option<&str>) -> Done<(Token, OpenInvitation)> {
        let mut db = self.begin_as_game_master(by).await?;
        sqlx::query("DELETE FROM invitations WHERE expires <= ?")
            .bind(now())
            .execute(&mut *db)
            .await?;
        if let Some(member) = member {
            let there: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM members WHERE id = ?")
                .bind(member)
                .fetch_one(&mut *db)
                .await?;
            if there == 0 {
                return Err(Code::NotThere.into());
            }
        }
        let open: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM invitations")
            .fetch_one(&mut *db)
            .await?;
        if open >= MOST_OPEN {
            return Err(Code::TooManyInvitations.into());
        }
        let made = Self::invitation(&mut db, Some(&by.key), member, false).await?;
        db.commit().await?;
        Ok(made)
    }

    async fn invitation(
        db: &mut sqlx::SqliteConnection,
        by: Option<&str>,
        member: Option<&str>,
        game_master: bool,
    ) -> Done<(Token, OpenInvitation)> {
        let code = Token::new()?;
        let now = now();
        let invitation = OpenInvitation {
            id: code.id(),
            member: member.map(str::to_string),
            created: now,
            expires: now + DAYS * 24 * HOUR,
        };
        sqlx::query(
            "INSERT INTO invitations (id, hash, member, made_by, game_master, created, expires)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&invitation.id)
        .bind(&code.hash()[..])
        .bind(member)
        .bind(by)
        .bind(game_master)
        .bind(now)
        .bind(invitation.expires)
        .execute(db)
        .await?;
        Ok((code, invitation))
    }

    /// For the first game master, or the one there is, who lost the key. All other invitations with
    /// which one becomes the game master end, as they may be in wrong hands. `only`: so do all keys.
    pub async fn invite_game_master(&self, only: bool) -> Done<Token> {
        let mut db = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let found = "SELECT id FROM members WHERE game_master ORDER BY created LIMIT 1";
        let known: Option<String> = sqlx::query_scalar(found).fetch_optional(&mut *db).await?;
        sqlx::query(
            "DELETE FROM invitations
             WHERE game_master OR member IN (SELECT id FROM members WHERE game_master)",
        )
        .execute(&mut *db)
        .await?;
        if only {
            sqlx::query("DELETE FROM keys WHERE member = ?")
                .bind(&known)
                .execute(&mut *db)
                .await?;
        }
        let (code, _) = Self::invitation(&mut db, None, known.as_deref(), true).await?;
        db.commit().await?;
        Ok(code)
    }

    pub async fn invitations(&self) -> Done<Vec<OpenInvitation>> {
        let rows: Vec<(String, Option<String>, i64, i64)> = sqlx::query_as(
            "SELECT id, member, created, expires FROM invitations WHERE expires > ? ORDER BY created",
        )
        .bind(now())
        .fetch_all(&self.pool)
        .await?;
        let open = |(id, member, created, expires)| OpenInvitation {
            id,
            member,
            created,
            expires,
        };
        Ok(rows.into_iter().map(open).collect())
    }

    pub async fn take_back(&self, by: &Caller, invitation: &str) -> Done<()> {
        let mut db = self.begin_as_game_master(by).await?;
        let done = sqlx::query("DELETE FROM invitations WHERE id = ?");
        gone(done.bind(invitation).execute(&mut *db).await?)?;
        Ok(db.commit().await?)
    }

    /// Uses up an invitation for a new key.
    pub async fn join(&self, code: &Token, name: &str) -> Done<(Token, Me)> {
        let now = now();
        #[derive(FromRow)]
        struct Found {
            hash: Vec<u8>,
            member: Option<String>,
            game_master: bool,
            expires: i64,
        }
        let mut db = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let found: Option<Found> = sqlx::query_as(
            "SELECT hash, member, game_master, expires FROM invitations WHERE id = ?",
        )
        .bind(code.id())
        .fetch_optional(&mut *db)
        .await?;
        let found = found.filter(|f| code.is(&f.hash) && f.expires > now);
        let found = found.ok_or(Code::NoInvitation)?;
        // Of two at the same time only one finds it here.
        let used = sqlx::query("DELETE FROM invitations WHERE id = ?")
            .bind(code.id())
            .execute(&mut *db)
            .await?;
        if used.rows_affected() != 1 {
            return Err(Code::NoInvitation.into());
        }
        let me = match found.member {
            Some(id) => {
                let known: (String, bool) =
                    sqlx::query_as("SELECT name, game_master FROM members WHERE id = ?")
                        .bind(&id)
                        .fetch_one(&mut *db)
                        .await?;
                Me {
                    id,
                    name: known.0,
                    game_master: known.1,
                }
            }
            None => {
                let members: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM members")
                    .fetch_one(&mut *db)
                    .await?;
                if members >= MOST_MEMBERS {
                    return Err(Code::TooManyMembers.into());
                }
                let me = Me {
                    id: random_id()?,
                    name: name.trim().to_string(),
                    game_master: found.game_master,
                };
                sqlx::query(
                    "INSERT INTO members (id, name, game_master, created) VALUES (?, ?, ?, ?)",
                )
                .bind(&me.id)
                .bind(&me.name)
                .bind(me.game_master)
                .bind(now)
                .execute(&mut *db)
                .await?;
                me
            }
        };
        let key = Token::new()?;
        sqlx::query("INSERT INTO keys (id, member, hash, created, used) VALUES (?, ?, ?, ?, ?)")
            .bind(key.id())
            .bind(&me.id)
            .bind(&key.hash()[..])
            .bind(now)
            .bind(now)
            .execute(&mut *db)
            .await?;
        db.commit().await?;
        Ok((key, me))
    }

    /// Whose key it is.
    pub async fn caller(&self, key: &Token) -> Done<Caller> {
        #[derive(FromRow)]
        struct Found {
            hash: Vec<u8>,
            used: i64,
            id: String,
            name: String,
            game_master: bool,
        }
        let found: Option<Found> = sqlx::query_as(
            "SELECT k.hash, k.used, m.id, m.name, m.game_master
             FROM keys k JOIN members m ON m.id = k.member WHERE k.id = ?",
        )
        .bind(key.id())
        .fetch_optional(&self.pool)
        .await?;
        let Some(found) = found.filter(|f| key.is(&f.hash)) else {
            let former: Option<Vec<u8>> =
                sqlx::query_scalar("SELECT hash FROM former_keys WHERE id = ?")
                    .bind(key.id())
                    .fetch_optional(&self.pool)
                    .await?;
            return Err(match former.is_some_and(|hash| key.is(&hash)) {
                true => Code::NoMember.into(),
                false => Code::NoKey.into(),
            });
        };
        let now = now();
        if now - found.used >= HOUR {
            sqlx::query("UPDATE keys SET used = ? WHERE id = ?")
                .bind(now)
                .bind(key.id())
                .execute(&self.pool)
                .await?;
        }
        Ok(Caller {
            key: key.id(),
            me: Me {
                id: found.id,
                name: found.name,
                game_master: found.game_master,
            },
        })
    }

    pub async fn members(&self) -> Done<Vec<Member>> {
        let rows: Vec<(String, String, bool, u32)> = sqlx::query_as(
            "SELECT id, name, game_master, (SELECT COUNT(*) FROM characters WHERE owner = m.id)
             FROM members m ORDER BY created, id",
        )
        .fetch_all(&self.pool)
        .await?;
        let keys: Vec<(String, String, i64, i64)> =
            sqlx::query_as("SELECT member, id, created, used FROM keys ORDER BY created, id")
                .fetch_all(&self.pool)
                .await?;
        let of = |member: &str| {
            let own = keys.iter().filter(|(of, ..)| of == member);
            own.map(|(_, id, created, used)| Key {
                id: id.clone(),
                created: *created,
                used: *used,
            })
            .collect()
        };
        let member = |(id, name, game_master, characters): (String, _, _, _)| Member {
            keys: of(&id),
            id,
            name,
            game_master,
            characters,
        };
        Ok(rows.into_iter().map(member).collect())
    }

    /// With keys, characters and invitations.
    pub async fn remove_member(&self, by: &Caller, id: &str) -> Done<()> {
        self.remove(self.begin_as_game_master(by).await?, id).await
    }

    pub async fn leave(&self, by: &Caller) -> Done<()> {
        self.remove(self.begin(by).await?, &by.me.id).await
    }

    async fn remove(&self, mut db: Transaction<'static, Sqlite>, id: &str) -> Done<()> {
        sqlx::query(
            "INSERT INTO former_keys (id, hash) SELECT id, hash FROM keys WHERE member = ?",
        )
        .bind(id)
        .execute(&mut *db)
        .await?;
        let done = sqlx::query("DELETE FROM members WHERE id = ?");
        gone(done.bind(id).execute(&mut *db).await?)?;
        db.commit().await?;
        self.clean().await
    }

    /// With the invitations that were made with it.
    pub async fn revoke(&self, by: &Caller, key: &str) -> Done<()> {
        let mut db = self.begin_as_game_master(by).await?;
        let done = sqlx::query("DELETE FROM keys WHERE id = ?");
        gone(done.bind(key).execute(&mut *db).await?)?;
        Ok(db.commit().await?)
    }

    // -- Characters --

    /// Those the caller may know of.
    pub async fn characters(&self, me: &Me) -> Done<Vec<Listed>> {
        let sql = format!("{LISTED} WHERE ?1 OR c.shared OR c.owner = ?2 ORDER BY c.name, c.id");
        let rows = sqlx::query(&sql)
            .bind(me.game_master)
            .bind(&me.id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .map(|r| listed(r, me))
            .collect::<Result<_, _>>()?)
    }

    /// How long the content is, for those who may read it.
    pub async fn bytes(&self, me: &Me, id: &str) -> Done<i64> {
        let sql = "SELECT bytes FROM characters WHERE id = ?3 AND (?1 OR shared OR owner = ?2)";
        let found = sqlx::query_scalar(sql)
            .bind(me.game_master)
            .bind(&me.id)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        found.ok_or(Code::NotThere.into())
    }

    pub async fn character(&self, by: &Caller, id: &str) -> Done<Character> {
        let sql = LISTED.replace("SELECT ", "SELECT c.file, ");
        let sql = format!("{sql} WHERE c.id = ?3 AND (?1 OR c.shared OR c.owner = ?2)");
        // Nobody takes the file away as long as this has the only connection.
        let mut db = self.begin(by).await?;
        let me = &by.me;
        let row = sqlx::query(&sql)
            .bind(me.game_master)
            .bind(&me.id)
            .bind(id)
            .fetch_optional(&mut *db)
            .await?;
        let row = row.ok_or(Code::NotThere)?;
        let path = self.contents.join(row.try_get::<String, _>("file")?);
        Ok(Character {
            about: listed(&row, me)?,
            content: beside(move || std::fs::read_to_string(path)).await?,
        })
    }

    /// Refuses what belongs to others, or once did. Who can't see it doesn't learn whether it is
    /// still there.
    async fn place(db: &mut sqlx::SqliteConnection, me: &Me, id: &str) -> Done<Place> {
        let found: Option<(String, bool)> =
            sqlx::query_as("SELECT owner, shared FROM characters WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *db)
                .await?;
        match found {
            Some((owner, _)) if owner == me.id => return Ok(Place::Mine),
            Some((_, shared)) if shared || me.game_master => return Err(Code::NotYours.into()),
            Some(_) => return Err(Code::NotThere.into()),
            None => {}
        }
        let graves: Vec<String> = sqlx::query_scalar("SELECT member FROM graves WHERE hash = ?")
            .bind(&Sha256::digest(id)[..])
            .fetch_all(db)
            .await?;
        match graves.contains(&me.id) {
            true => Ok(Place::Grave),
            false if graves.is_empty() => Ok(Place::Free),
            false => Err(Code::NotThere.into()),
        }
    }

    async fn has_room_for_graves(db: &mut sqlx::SqliteConnection, me: &Me) -> Done<()> {
        let graves: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM graves WHERE member = ?")
            .bind(&me.id)
            .fetch_one(db)
            .await?;
        match graves < MOST_GRAVES {
            true => Ok(()),
            false => Err(Code::TooManyCharacters.into()),
        }
    }

    async fn has_room(
        db: &mut sqlx::SqliteConnection,
        me: &Me,
        instead_of: &str,
        new: &Upload,
    ) -> Done<()> {
        let (count, bytes): (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COALESCE(SUM(bytes), 0)
             FROM characters WHERE owner = ? AND id <> ?",
        )
        .bind(&me.id)
        .bind(instead_of)
        .fetch_one(db)
        .await?;
        match count < MOST_CHARACTERS && bytes + new.content.len() as i64 <= MOST_OF_MEMBER {
            true => Ok(()),
            false => Err(Code::TooManyCharacters.into()),
        }
    }

    /// For what may come late. Only asked for one's own.
    async fn is_newest(db: &mut sqlx::SqliteConnection, id: &str, revision: i64) -> Done<()> {
        let before: Option<i64> =
            sqlx::query_scalar("SELECT revision FROM characters WHERE id = ?")
                .bind(id)
                .fetch_optional(db)
                .await?;
        match before.is_some_and(|before| revision < before) {
            true => Err(Code::Older.into()),
            false => Ok(()),
        }
    }

    /// A new character, or an own one as it is now. Sent again, it is the same.
    pub async fn put(&self, by: &Caller, id: &str, new: Put) -> Done<Listed> {
        let me = &by.me;
        let mut db = self.begin(by).await?;
        let place = Self::place(&mut db, me, id).await?;
        match place {
            Place::Mine => {}
            Place::Grave => return Err(Code::Deleted.into()),
            Place::Free => Self::has_room_for_graves(&mut db, me).await?,
        }
        Self::is_newest(&mut db, id, new.revision).await?;
        let shared: Option<bool> = sqlx::query_scalar("SELECT shared FROM characters WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *db)
            .await?;
        if shared.unwrap_or(false) != new.shared {
            return Err(Code::SharedChanged.into());
        }
        let (revision, new) = (new.revision, new.upload);
        Self::has_room(&mut db, me, id, &new).await?;
        // It is on the disk before the row says so. Without a row it is cleaned away.
        let file = random_id()?;
        let (path, bytes) = (self.contents.join(&file), new.content.len() as i64);
        beside(move || private::write(&path, &new.content)).await?;
        sqlx::query(
            "INSERT INTO characters (id, owner, name, edition, format, created, updated, file,
             bytes, revision) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, edition = excluded.edition,
             format = excluded.format, updated = excluded.updated, file = excluded.file,
             bytes = excluded.bytes, revision = excluded.revision",
        )
        .bind(id)
        .bind(&me.id)
        .bind(&new.name)
        .bind(&new.edition)
        .bind(new.format)
        .bind(now())
        .bind(file)
        .bind(bytes)
        .bind(revision)
        .execute(&mut *db)
        .await?;
        db.commit().await?;
        if place == Place::Mine {
            self.clean().await?;
        }
        self.about(me, id).await
    }

    async fn about(&self, me: &Me, id: &str) -> Done<Listed> {
        let row = sqlx::query(&format!("{LISTED} WHERE c.id = ?"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(listed(&row.ok_or(Code::NotThere)?, me)?)
    }

    pub async fn share(&self, by: &Caller, id: &str, new: Sharing) -> Done<Listed> {
        let me = &by.me;
        let mut db = self.begin(by).await?;
        if Self::place(&mut db, me, id).await? != Place::Mine {
            return Err(Code::NotThere.into());
        }
        Self::is_newest(&mut db, id, new.revision).await?;
        sqlx::query("UPDATE characters SET shared = ?, revision = ? WHERE id = ?")
            .bind(new.shared)
            .bind(new.revision)
            .bind(id)
            .execute(&mut *db)
            .await?;
        db.commit().await?;
        self.about(me, id).await
    }

    /// For ever, also if it never came or was deleted before.
    pub async fn delete(&self, by: &Caller, id: &str) -> Done<()> {
        let me = &by.me;
        let mut db = self.begin(by).await?;
        match Self::place(&mut db, me, id).await? {
            Place::Mine => {}
            // It may not have come to the cleaning the last time.
            Place::Grave => {
                drop(db);
                return self.clean().await;
            }
            Place::Free => Self::has_room_for_graves(&mut db, me).await?,
        }
        sqlx::query("DELETE FROM characters WHERE id = ?")
            .bind(id)
            .execute(&mut *db)
            .await?;
        sqlx::query("INSERT INTO graves (hash, member) VALUES (?, ?)")
            .bind(&Sha256::digest(id)[..])
            .bind(&me.id)
            .execute(&mut *db)
            .await?;
        db.commit().await?;
        self.clean().await
    }
}

/// Files are slow, and shouldn't hold up others.
async fn beside<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Done<T> {
    let done = tokio::task::spawn_blocking(work).await;
    let done = done.map_err(|e| Refused::Broken(e.to_string()))?;
    Ok(done?)
}

fn gone(done: sqlx::sqlite::SqliteQueryResult) -> Done<()> {
    match done.rows_affected() {
        0 => Err(Code::NotThere.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
impl Store {
    /// Somebody new, as if invited at the server itself.
    pub async fn somebody(&self, name: &str, game_master: bool) -> (Token, Caller) {
        let mut db = self.pool.acquire().await.unwrap();
        let made = Self::invitation(&mut db, None, None, game_master).await;
        let (code, _) = made.unwrap();
        drop(db);
        let (key, _) = self.join(&code, name).await.unwrap();
        let caller = self.caller(&key).await.unwrap();
        (key, caller)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> (tempfile::TempDir, Store) {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path()).await.unwrap();
        (folder, store)
    }

    fn upload(content: &str) -> Put {
        let upload = Upload {
            name: "Testa".to_string(),
            edition: "SR5".to_string(),
            format: 1,
            content: content.to_string(),
        };
        Put {
            revision: 1,
            shared: false,
            upload,
        }
    }

    fn code<T>(refused: Done<T>) -> Code {
        match refused {
            Err(Refused::Code(code)) => code,
            Err(Refused::Broken(why)) => panic!("{why}"),
            Ok(_) => panic!("it was done"),
        }
    }

    /// Everything in the folder, as it is on the disk.
    fn on_disk(folder: &Path) -> Vec<u8> {
        let mut all = vec![];
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            match path.is_dir() {
                true => all.extend(on_disk(&path)),
                false => all.extend(std::fs::read(path).unwrap()),
            }
        }
        all
    }

    /// Numbers of all marks such as "<M000123>".
    fn marks(bytes: &[u8]) -> std::collections::BTreeSet<usize> {
        let starts = bytes.windows(2).enumerate().filter(|(_, w)| w == b"<M");
        let number = |(at, _): (usize, _)| {
            let digits = std::str::from_utf8(bytes.get(at + 2..at + 8)?).ok()?;
            digits.parse().ok()
        };
        starts.filter_map(number).collect()
    }

    /// Rows move from page to page of the database when others come and go, and once left copies of
    /// themselves behind.
    #[tokio::test]
    async fn nothing_deleted_is_left_after_thousands_of_changes() {
        // In memory, where there is such a folder: the files are read very often.
        let folder = tempfile::tempdir_in("/dev/shm").or_else(|_| tempfile::tempdir());
        let folder = folder.unwrap();
        let store = Store::open(folder.path()).await.unwrap();
        let mut dice: u64 = 5;
        let mut roll = move |sides: usize| {
            dice = dice
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) as usize % sides
        };
        let (_, gm) = store.somebody("GM", true).await;
        let mut people: Vec<Caller> = vec![];
        // Owner, id and mark.
        let mut live: Vec<(String, String, usize)> = vec![];
        for step in 0..3_000 {
            while people.len() < 6 {
                let name = format!("<M{:06}>", 500_000 + 10 * step + people.len());
                people.push(store.somebody(&name, false).await.1);
            }
            let me = people[roll(6)].clone();
            let own: Vec<usize> = (0..live.len()).filter(|i| live[*i].0 == me.me.id).collect();
            match roll(100) {
                0 => {
                    store.remove_member(&gm, &me.me.id).await.unwrap();
                    people.retain(|p| p.key != me.key);
                    live.retain(|l| l.0 != me.me.id);
                }
                1..=45 if !own.is_empty() => {
                    let (_, id, _) = live.swap_remove(own[roll(own.len())]);
                    store.delete(&me, &id).await.unwrap();
                }
                n if own.len() < 45 || n > 80 => {
                    let mark = format!("<M{step:06}>");
                    let length = [1, 3, 20, 100, 450, 900, 5_000][roll(7)];
                    let mut new = upload(&mark.repeat(length));
                    new.upload.name = format!("{mark}{}", "n".repeat(roll(80)));
                    new.revision = step as i64;
                    let known = own.first().filter(|_| n > 80).copied();
                    let id = known.map_or_else(|| random_id().unwrap(), |i| live[i].1.clone());
                    store.put(&me, &id, new).await.unwrap();
                    live.retain(|l| l.1 != id);
                    live.push((me.me.id.clone(), id, step));
                }
                _ => {}
            }
            if step % 10 == 0 {
                let mut there: Vec<usize> = live.iter().map(|l| l.2).collect();
                there.sort_unstable();
                let found = marks(&on_disk(folder.path()));
                let of_characters: Vec<usize> =
                    found.iter().filter(|m| **m < 500_000).copied().collect();
                assert_eq!(of_characters, there, "after {step}");
                assert_eq!(found.len() - there.len(), people.len(), "after {step}");
            }
        }
    }

    fn has(bytes: &[u8], text: &str) -> bool {
        bytes.windows(text.len()).any(|w| w == text.as_bytes())
    }

    #[tokio::test]
    async fn an_invitation_works_once_and_not_for_ever() {
        let (_folder, store) = store().await;
        let (_, gm) = store.somebody("GM", true).await;
        let (code_, open) = store.invite(&gm, None).await.unwrap();
        assert_eq!(open.expires - open.created, 7 * 24 * 60 * 60);
        let store = std::sync::Arc::new(store);
        let tries = (0..8).map(|i| {
            let (store, code) = (store.clone(), code_.clone());
            tokio::spawn(async move { store.join(&code, &format!("P{i}")).await.is_ok() })
        });
        let mut worked = 0;
        for one in tries.collect::<Vec<_>>() {
            worked += usize::from(one.await.unwrap());
        }
        assert_eq!(worked, 1);
        assert_eq!(store.members().await.unwrap().len(), 2);

        let (old, _) = store.invite(&gm, None).await.unwrap();
        sqlx::query("UPDATE invitations SET expires = ?")
            .bind(now())
            .execute(&store.pool)
            .await
            .unwrap();
        assert!(store.invitations().await.unwrap().is_empty());
        assert_eq!(code(store.join(&old, "P").await), Code::NoInvitation);

        let (back, open) = store.invite(&gm, None).await.unwrap();
        store.take_back(&gm, &open.id).await.unwrap();
        assert_eq!(code(store.join(&back, "P").await), Code::NoInvitation);
        assert_eq!(code(store.take_back(&gm, &open.id).await), Code::NotThere);
        // The same place with another secret.
        let (real, _) = store.invite(&gm, None).await.unwrap();
        let mut text = real.reveal();
        let last = if text.ends_with('A') { "Q" } else { "A" };
        text.replace_range(text.len() - 1.., last);
        if let Some(wrong) = Token::read(&text) {
            assert_eq!(wrong.id(), real.id());
            assert_eq!(code(store.join(&wrong, "P").await), Code::NoInvitation);
        }
        assert!(store.join(&real, "P").await.is_ok());
    }

    #[tokio::test]
    async fn a_new_invitation_gives_a_member_another_key() {
        let (_folder, store) = store().await;
        let first = store.invite_game_master(false).await.unwrap();
        let (old, gm) = store.join(&first, "GM").await.unwrap();
        assert!(gm.game_master);
        let again = store.invite_game_master(false).await.unwrap();
        let (new, same) = store.join(&again, "Somebody").await.unwrap();
        assert_eq!(same, gm);
        let gm = store.caller(&new).await.unwrap();
        let keys = &store.members().await.unwrap()[0].keys;
        assert_eq!(keys.len(), 2);
        store.revoke(&gm, &old.id()).await.unwrap();
        assert_eq!(code(store.caller(&old).await), Code::NoKey);
        assert_eq!(store.caller(&new).await.unwrap().me, gm.me);
        assert_eq!(code(store.invite(&gm, Some("x")).await), Code::NotThere);
        // Only the last invitation for the game master counts.
        let lost = store.invite_game_master(false).await.unwrap();
        store.invite_game_master(false).await.unwrap();
        assert_eq!(code(store.join(&lost, "GM").await), Code::NoInvitation);
    }

    #[tokio::test]
    async fn a_revoked_key_can_do_nothing_more() {
        let (folder, store) = store().await;
        let (_, gm) = store.somebody("GM", true).await;
        let (stolen, thief) = store.somebody("GM on a laptop", true).await;
        let (_, player) = store.somebody("P", false).await;
        let id = random_id().unwrap();
        store.put(&thief, &id, upload("a")).await.unwrap();
        let (code_, _) = store.invite(&thief, None).await.unwrap();
        let (own, _) = store.invite(&gm, None).await.unwrap();
        store.revoke(&gm, &stolen.id()).await.unwrap();

        // What was asked for before, and comes to its end only now.
        let files = || {
            std::fs::read_dir(folder.path().join(CONTENTS))
                .unwrap()
                .count()
        };
        let (key, member) = (&player.key, &player.me.id);
        assert_eq!(code(store.put(&thief, &id, upload("b")).await), Code::NoKey);
        assert_eq!(files(), 1);
        let share = Sharing {
            shared: true,
            revision: 9,
        };
        assert_eq!(code(store.share(&thief, &id, share).await), Code::NoKey);
        assert_eq!(code(store.delete(&thief, &id).await), Code::NoKey);
        assert_eq!(code(store.character(&thief, &id).await), Code::NoKey);
        assert_eq!(code(store.invite(&thief, None).await), Code::NoKey);
        assert_eq!(code(store.take_back(&thief, &own.id()).await), Code::NoKey);
        assert_eq!(code(store.revoke(&thief, key).await), Code::NoKey);
        assert_eq!(code(store.remove_member(&thief, member).await), Code::NoKey);
        assert_eq!(code(store.leave(&thief).await), Code::NoKey);
        assert_eq!(store.members().await.unwrap().len(), 3);

        // Its invitations are gone, those of others aren't.
        assert_eq!(code(store.join(&code_, "X").await), Code::NoInvitation);
        assert!(store.join(&own, "X").await.is_ok());

        // Those of a member who is removed, too.
        let (_, other) = store.somebody("Another GM", true).await;
        let (code_, _) = store.invite(&other, None).await.unwrap();
        store.remove_member(&gm, &other.me.id).await.unwrap();
        assert_eq!(code(store.join(&code_, "X").await), Code::NoInvitation);
    }

    #[tokio::test]
    async fn the_game_master_always_gets_back_in() {
        let (_folder, store) = store().await;
        let first = store.invite_game_master(false).await.unwrap();
        let (stolen, _) = store.join(&first, "GM").await.unwrap();
        let thief = store.caller(&stolen).await.unwrap();
        let (again, _) = store.invite(&thief, Some(&thief.me.id)).await.unwrap();
        for _ in 1..MOST_OPEN {
            store.invite(&thief, None).await.unwrap();
        }
        assert_eq!(
            code(store.invite(&thief, None).await),
            Code::TooManyInvitations
        );
        let new = store.invite_game_master(true).await.unwrap();
        assert_eq!(code(store.caller(&stolen).await), Code::NoKey);
        assert_eq!(code(store.join(&again, "GM").await), Code::NoInvitation);
        assert!(store.invitations().await.unwrap().len() == 1);
        let (_, gm) = store.join(&new, "GM").await.unwrap();
        assert_eq!(gm, thief.me);
    }

    /// As if the server had ended between the file and the row.
    #[tokio::test]
    async fn contents_without_a_character_are_cleaned_away() {
        let (folder, store) = store().await;
        let (_, me) = store.somebody("P", false).await;
        let id = random_id().unwrap();
        store.put(&me, &id, upload("STAYS")).await.unwrap();
        let orphan = folder.path().join(CONTENTS).join(random_id().unwrap());
        private::write(&orphan, "ORPHAN").unwrap();
        store.clean().await.unwrap();
        let disk = on_disk(folder.path());
        assert!(has(&disk, "STAYS") && !has(&disk, "ORPHAN"));
        assert_eq!(store.character(&me, &id).await.unwrap().content, "STAYS");
    }

    #[tokio::test]
    async fn what_is_deleted_is_gone_from_the_disk() {
        let (folder, store) = store().await;
        let (_, gm) = store.somebody("GM", true).await;
        let (invitation, _) = store.invite(&gm, None).await.unwrap();
        let (key, _) = store.join(&invitation, "NAMEHERE").await.unwrap();
        let me = store.caller(&key).await.unwrap();
        // Short ones share a page with others, long ones fill pages of their own.
        for length in [1, 2000, 300_000] {
            let mark = |n: usize| format!("MARK{n}-{length}-").repeat(length / 10 + 1);
            let (one, new) = (random_id().unwrap(), random_id().unwrap());
            store.put(&me, &one, upload("other")).await.unwrap();
            store.put(&me, &new, upload(&mark(1))).await.unwrap();
            assert!(has(&on_disk(folder.path()), "MARK1-"));
            store.put(&me, &new, upload(&mark(2))).await.unwrap();
            let disk = on_disk(folder.path());
            assert!(!has(&disk, "MARK1-") && has(&disk, "MARK2-"));
            store.delete(&me, &new).await.unwrap();
            let disk = on_disk(folder.path());
            assert!(!has(&disk, "MARK") && !has(&disk, &new), "{length}");
            store.delete(&me, &one).await.unwrap();
        }
        // Many of all sizes, so that what is left moves around in the file.
        let mut there = vec![];
        for i in 0..40usize {
            let content = format!("<MANY{i:02}>").repeat(1 + (i * i * 37) % 900);
            let id = random_id().unwrap();
            store.put(&me, &id, upload(&content)).await.unwrap();
            there.push((i, id));
        }
        for step in 0..40usize {
            let (i, id) = there.swap_remove(step * 17 % there.len());
            if step % 3 == 0 {
                let changed = store.put(&me, &id, upload("other")).await;
                changed.unwrap();
            } else {
                store.delete(&me, &id).await.unwrap();
            }
            let disk = on_disk(folder.path());
            assert!(!has(&disk, &format!("MANY{i:02}")), "{i}");
            let left = there
                .iter()
                .all(|(i, _)| has(&disk, &format!("MANY{i:02}")));
            assert!(left);
        }
        for one in store.characters(&me.me).await.unwrap() {
            store.delete(&me, &one.id).await.unwrap();
        }
        let last = upload(&"LASTMARK".repeat(1000));
        store.put(&me, &random_id().unwrap(), last).await.unwrap();
        let disk = on_disk(folder.path());
        assert!(has(&disk, "LASTMARK") && has(&disk, "NAMEHERE"));
        // Neither the key nor the code was ever there.
        for secret in [&key, &invitation] {
            assert!(!has(&disk, &secret.reveal()));
        }
        store.remove_member(&gm, &me.me.id).await.unwrap();
        let disk = on_disk(folder.path());
        assert!(!has(&disk, "LASTMARK") && !has(&disk, "NAMEHERE"));
        assert!(store.characters(&me.me).await.unwrap().is_empty());
        let graves: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM graves")
            .fetch_one(&store.pool)
            .await
            .unwrap();
        assert_eq!(graves, 0);
    }

    #[tokio::test]
    async fn nobody_can_fill_the_disk() {
        let (_folder, store) = store().await;
        let (_, gm) = store.somebody("GM", true).await;
        let (_, me) = store.somebody("P", false).await;
        let ids: Vec<_> = (0..=MOST_CHARACTERS)
            .map(|_| random_id().unwrap())
            .collect();
        let (more, ids) = ids.split_last().unwrap();
        for id in ids {
            store.put(&me, id, upload("a")).await.unwrap();
        }
        let refused = store.put(&me, more, upload("a")).await;
        assert_eq!(code(refused), Code::TooManyCharacters);
        // One that is there already can still be changed.
        store.put(&me, &ids[1], upload("b")).await.unwrap();
        for id in ids {
            store.delete(&me, id).await.unwrap();
        }
        let big = "a".repeat((MOST_OF_MEMBER / 2) as usize);
        let new: Vec<_> = (0..3).map(|_| random_id().unwrap()).collect();
        store.put(&me, &new[0], upload(&big)).await.unwrap();
        store.put(&me, &new[1], upload(&big)).await.unwrap();
        for (id, content) in [(&new[2], "a"), (&new[0], &format!("{big}a"))] {
            let refused = store.put(&me, id, upload(content)).await;
            assert_eq!(code(refused), Code::TooManyCharacters);
        }
        // Not even with ids that are deleted.
        let fill = "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?)
                    INSERT INTO graves (hash, member) SELECT randomblob(32), ? FROM n";
        sqlx::query(fill)
            .bind(MOST_GRAVES)
            .bind(&me.me.id)
            .execute(&store.pool)
            .await
            .unwrap();
        let refused = store.delete(&me, &random_id().unwrap()).await;
        assert_eq!(code(refused), Code::TooManyCharacters);
        store.delete(&me, &new[0]).await.unwrap();
        let refused = store.put(&me, &random_id().unwrap(), upload("a")).await;
        assert_eq!(code(refused), Code::TooManyCharacters);

        for _ in 0..MOST_OPEN {
            store.invite(&gm, None).await.unwrap();
        }
        let more = store.invite(&gm, None).await;
        assert_eq!(code(more), Code::TooManyInvitations);
    }
}
