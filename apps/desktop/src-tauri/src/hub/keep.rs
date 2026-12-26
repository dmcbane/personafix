//! What the app knows of hubs, in its own folder and never in a campaign: which ones there are,
//! which characters have a copy where, and what is still to be deleted. The keys have a file of
//! their own that only this user can read.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use personafix_core::model::said::Said;
use personafix_core::say;
use personafix_core::sheets::shared::Share;
use personafix_hub::protocol::{Me, Trust};
use personafix_hub::token::Token;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::client::{Failure, error};
use crate::commands::house_rules::own_file;
use crate::error::AppError;

const HUBS: &str = "hubs.json";
const KEYS: &str = "keys.json";
/// What begins like this is only half written.
const HALF: &str = "new-";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hub {
    pub id: String,
    /// What the player calls it.
    pub name: String,
    pub address: String,
    pub trust: Trust,
    /// Who the player is there.
    pub me: Me,
}

/// Which character of which file. Files get copied and passed around, and somebody can make one with
/// the ids of another, so the id of a character alone says nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Its id, and where its file is.
    pub campaign: String,
    pub file: String,
    pub character: String,
}

/// A character's copy that is on a hub, or may be. It is written down before the first byte is sent,
/// and only goes when the hub says that the copy is gone, or when the player gives it up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    pub hub: String,
    /// Chosen here at random.
    pub id: String,
    /// The character that was sent. None: it was sent from another computer.
    pub source: Option<Source>,
    /// Of the character.
    pub name: String,
    pub state: State,
    /// Of the last upload or sharing. Each has a higher one, so that one that comes late changes
    /// nothing.
    pub revision: i64,
    /// Of what is there. None: it isn't known what is.
    pub print: Option<String>,
    /// Seconds since 1970. None: the hub hasn't said yet that it has it.
    pub uploaded: Option<i64>,
    /// Whether the group can see it, or perhaps can.
    pub shared: bool,
}

impl Copy {
    pub fn is(&self, hub: &str, id: &str) -> bool {
        self.hub == hub && self.id == id
    }

    pub fn is_from(&self, source: &Source) -> bool {
        self.source.as_ref() == Some(source)
    }

    /// From another file with a character that has the same id: perhaps the same one, and perhaps not.
    pub fn is_like(&self, source: &Source) -> bool {
        let like = |s: &Source| s.character == source.character && s != source;
        self.source.as_ref().is_some_and(like)
    }

    pub fn is_deleting(&self) -> bool {
        self.state != State::Wanted
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Wanted,
    /// To be deleted, and no hub has been asked yet.
    Marked,
    /// A hub was asked to delete it, or may have been. There is no way back from this.
    Deleting,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    version: u32,
    pub hubs: Vec<Hub>,
    pub copies: Vec<Copy>,
    /// What was chosen for each character the last time.
    pub shares: Vec<(Source, Share)>,
}

impl Default for Known {
    fn default() -> Self {
        Known {
            version: VERSION,
            hubs: vec![],
            copies: vec![],
            shares: vec![],
        }
    }
}

impl Known {
    pub fn hub(&self, id: &str) -> Result<&Hub, AppError> {
        let found = self.hubs.iter().find(|h| h.id == id);
        found.ok_or_else(|| error("hub_no_member", no_member()))
    }

    pub fn share(&self, source: &Source) -> Option<Share> {
        let found = self.shares.iter().find(|(of, _)| of == source);
        found.map(|(_, share)| *share)
    }

    pub fn set_share(&mut self, source: &Source, share: Option<Share>) {
        self.shares.retain(|(of, _)| of != source);
        self.shares.extend(share.map(|s| (source.clone(), s)));
    }

    /// The hub says that it is gone.
    pub fn deleted(&mut self, hub: &str, id: &str) {
        self.copies.retain(|c| !c.is(hub, id));
    }

    /// With all that was there: the hub says that it is gone, or the player gives it up.
    pub fn drop_hub(&mut self, hub: &str) {
        self.hubs.retain(|h| h.id != hub);
        self.copies.retain(|c| c.hub != hub);
    }
}

pub fn no_member() -> Said {
    say!("You aren't a member of this hub any more")
}

/// Ids come from files, hubs and screens, and become part of names and addresses.
pub fn checked(id: &str) -> Result<&str, AppError> {
    let fine = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric());
    match fine {
        true => Ok(id),
        false => Err(Failure::Odd.into()),
    }
}

/// The folder with these files.
#[derive(Debug, Clone)]
pub struct Keep(PathBuf);

fn told(path: &Path, e: &dyn std::fmt::Display) -> AppError {
    AppError {
        kind: "io".to_string(),
        message: format!("{}: {e}", path.display()),
        said: None,
    }
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> Result<T, AppError> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| {
            // Not what is in it: that can be a key.
            let place = format!("line {}, column {} can't be read", e.line(), e.column());
            told(path, &place)
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(told(path, &e)),
    }
}

/// Replaces the file at once, and is only done when it is on the disk. The new one is only for this
/// user from the start.
fn write(path: &Path, content: &impl Serialize) -> Result<(), AppError> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let text = serde_json::to_vec_pretty(content)?;
    let write = || {
        let mut new = tempfile::Builder::new().prefix(HALF).tempfile_in(folder)?;
        new.write_all(&text)?;
        new.as_file().sync_all()?;
        new.persist(path).map_err(|e| e.error)?;
        // That it has the new name is written in the folder.
        #[cfg(unix)]
        std::fs::File::open(folder)?.sync_all()?;
        Ok(())
    };
    write().map_err(|e: std::io::Error| told(path, &e))
}

/// Takes the rights of all others away. On Windows those of the user's folder see to that.
fn close(path: &Path, mode: u32) -> Result<(), AppError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let open = |m: &std::fs::Metadata| m.permissions().mode() & 0o077 != 0;
        if std::fs::metadata(path).is_ok_and(|m| open(&m)) {
            let closed = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
            closed.map_err(|e| told(path, &e))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

impl Keep {
    #[cfg(test)]
    pub fn at(folder: PathBuf) -> Self {
        Keep(folder)
    }

    #[cfg(test)]
    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn own() -> Result<Self, AppError> {
        Ok(Keep(own_file("hub")?))
    }

    pub fn known(&self) -> Result<Known, AppError> {
        let path = self.0.join(HUBS);
        let known: Known = read(&path)?;
        match known.version {
            VERSION => Ok(known),
            _ => Err(told(&path, &"it is from another version of the app")),
        }
    }

    /// Until the file is dropped, nobody else has this lock: no other window and no other running
    /// app. The system lets go of it when the app ends.
    fn wait_for(&self, name: &str) -> Result<File, AppError> {
        std::fs::create_dir_all(&self.0).map_err(|e| told(&self.0, &e))?;
        close(&self.0, 0o700)?;
        let path = self.0.join(name);
        let lock = File::create(&path).map_err(|e| told(&path, &e))?;
        lock.lock().map_err(|e| told(&path, &e))?;
        Ok(lock)
    }

    /// For a whole action at a hub that changes something. What is known has to be read after this.
    pub async fn lock(&self, hub: &str) -> Result<File, AppError> {
        let (keep, name) = (self.clone(), format!("{}.lock", checked(hub)?));
        let lock = tokio::task::spawn_blocking(move || keep.wait_for(&name)).await;
        lock.map_err(|e| told(&self.0, &e))?
    }

    /// Nobody else changes the files in the meantime.
    fn alone<T>(&self, work: impl FnOnce() -> Result<T, AppError>) -> Result<T, AppError> {
        let _lock = self.wait_for("lock")?;
        work()
    }

    /// Takes away what is only half written, perhaps with keys, since the app ended in between.
    pub fn tidy(&self) -> Result<(), AppError> {
        if !self.0.exists() {
            return Ok(());
        }
        let clean = || {
            for file in std::fs::read_dir(&self.0)? {
                let file = file?;
                if file.file_name().to_string_lossy().starts_with(HALF) {
                    std::fs::remove_file(file.path())?;
                }
            }
            Ok(())
        };
        self.alone(|| clean().map_err(|e: std::io::Error| told(&self.0, &e)))
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut Known) -> T) -> Result<T, AppError> {
        self.alone(|| {
            let mut known = self.known()?;
            let before = known.clone();
            let done = change(&mut known);
            if known != before {
                write(&self.0.join(HUBS), &known)?;
            }
            Ok(done)
        })
    }

    fn keys(&self) -> Result<HashMap<String, String>, AppError> {
        let path = self.0.join(KEYS);
        close(&path, 0o600)?;
        read(&path)
    }

    /// Whether keys can be kept here.
    pub fn check(&self) -> Result<(), AppError> {
        self.alone(|| {
            self.known()?;
            write(&self.0.join(KEYS), &self.keys()?)
        })
    }

    pub fn key(&self, hub: &str) -> Result<Token, AppError> {
        let keys = self.keys()?;
        let key = keys.get(hub).and_then(|key| Token::read(key));
        let gone = || {
            say!(
                "The key for this hub is gone from this computer. Ask the game master for a new \
                 invitation"
            )
        };
        key.ok_or_else(|| error("hub_no_key", gone()))
    }

    /// None: throws it away.
    pub fn set_key(&self, hub: &str, key: Option<&Token>) -> Result<(), AppError> {
        self.alone(|| {
            let mut keys = self.keys()?;
            match key {
                Some(key) => keys.insert(hub.to_string(), key.reveal()),
                None => keys.remove(hub),
            };
            write(&self.0.join(KEYS), &keys)
        })
    }
}

/// A character of the file that the tests use.
#[cfg(test)]
pub fn from(character: &str) -> Source {
    Source {
        campaign: "c1".to_string(),
        file: "/campaigns/mine.srx".to_string(),
        character: character.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_kept_apart_and_for_this_user_only() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("hub");
        let keep = Keep::at(place.clone());
        assert_eq!(keep.known().unwrap(), Known::default());
        assert_eq!(keep.key("a").unwrap_err().kind, "hub_no_key");
        let key = Token::new().unwrap();
        keep.set_key("a", Some(&key)).unwrap();
        let shares = |k: &mut Known| k.set_share(&from("c"), Some(Share::default()));
        keep.change(shares).unwrap();
        assert_eq!(keep.key("a").unwrap(), key);
        let text = std::fs::read_to_string(place.join(HUBS)).unwrap();
        assert!(!text.contains(&key.reveal()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            let open = |p: &Path, mode| {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            let path = place.join(KEYS);
            assert_eq!((mode(&path), mode(&place)), (0o600, 0o700));
            // Opened to others, as by copying it from elsewhere: closed when it is next used.
            open(&path, 0o644);
            open(&place, 0o755);
            keep.key("a").unwrap();
            assert_eq!(mode(&path), 0o600);
            keep.set_key("b", Some(&key)).unwrap();
            assert_eq!((mode(&path), mode(&place)), (0o600, 0o700));
        }
        keep.set_key("a", None).unwrap();
        assert!(keep.key("a").is_err());
    }

    #[test]
    fn half_written_files_go_when_the_app_starts() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        keep.set_key("a", Some(&Token::new().unwrap())).unwrap();
        let half = folder.path().join(format!("{HALF}abc"));
        std::fs::write(&half, "a key").unwrap();
        keep.tidy().unwrap();
        assert!(!half.exists() && keep.key("a").is_ok());
        // It makes no folder for those who use no hub.
        let none = folder.path().join("none");
        Keep::at(none.clone()).tidy().unwrap();
        assert!(!none.exists());
    }

    #[test]
    fn a_broken_file_is_told_without_what_is_in_it() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        std::fs::write(folder.path().join(KEYS), r#"{"a": "SECRET", "b": SECRET}"#).unwrap();
        let error = keep.key("a").unwrap_err();
        assert!(error.message.contains("line 1") && !error.message.contains("SECRET"));
        // It isn't replaced by an empty one.
        assert!(keep.set_key("a", None).is_err());
        // Neither is one that is cut off, empty, or from a version that knows more.
        let start = serde_json::to_string(&Known::default()).unwrap();
        let newer = start.replace("\"version\":1", "\"version\":2");
        let more = start.replace('{', "{\"more\":1,");
        assert!(newer != start && more != start);
        for text in ["[", "", "{}", &newer, &more] {
            std::fs::write(folder.path().join(HUBS), text).unwrap();
            assert!(
                keep.known().is_err() && keep.change(|_| ()).is_err(),
                "{text}"
            );
            assert_eq!(
                std::fs::read_to_string(folder.path().join(HUBS)).unwrap(),
                text
            );
        }
    }

    #[tokio::test]
    async fn only_one_action_at_a_hub_runs_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let (one, two) = (folder.path().to_path_buf(), folder.path().to_path_buf());
        let (one, two) = (Keep::at(one), Keep::at(two));
        let lock = one.lock("a").await.unwrap();
        let soon = std::time::Duration::from_millis(100);
        assert!(tokio::time::timeout(soon, two.lock("a")).await.is_err());
        // Neither another hub nor what is written has to wait.
        two.lock("b").await.unwrap();
        two.change(|_| ()).unwrap();
        drop(lock);
        two.lock("a").await.unwrap();
        for odd in ["", "../a", "a/b"] {
            assert!(two.lock(odd).await.is_err());
        }
    }

    #[test]
    fn changes_at_the_same_time_all_count() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        std::thread::scope(|s| {
            for i in 0..20 {
                let keep = &keep;
                s.spawn(move || {
                    let source = from(&i.to_string());
                    let set = |k: &mut Known| k.set_share(&source, Some(Share::default()));
                    keep.change(set).unwrap()
                });
            }
        });
        assert_eq!(keep.known().unwrap().shares.len(), 20);
    }
}
