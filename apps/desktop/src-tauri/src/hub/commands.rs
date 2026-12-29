//! What the app can do with hubs. Nothing here runs by itself: every request is a click.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyper::Method;
use personafix_core::model::said::Said;
use personafix_core::say;
use personafix_core::sheets::shared::Share;
use personafix_hub::protocol::{
    Character, Code, Invitation, Invite, Invited, Join, Joined, Listed, Me, Member, NotInvited,
    OpenInvitation, Put, Sharing, Trust, is_character_id, is_name,
};
use personafix_hub::token::{Token, random_id};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tauri::State;

use super::client::{Ask, Failure, Place, ask, error};
use super::keep::{Copy, Hub, Keep, Known, Source, State as Is, checked};
use super::snapshot::{self, FORMAT, tidy_name};
use crate::commands::deletion;
use crate::commands::game_master_only::{may_be_sent, may_be_shared};
use crate::commands::sheets::{Data, Preview};
use crate::commands::{get_campaign, get_pool};
use crate::error::AppError;
use crate::pages::Paper;
use crate::state::{AppState, OpenCampaign};

fn now() -> Duration {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default()
}

fn random_name() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// A hub with the key for it.
struct Line {
    hub: Hub,
    key: Token,
}

impl Line {
    fn to(keep: &Keep, hub: &str) -> Result<Self, AppError> {
        Ok(Line {
            hub: keep.known()?.hub(hub)?.clone(),
            key: keep.key(hub)?,
        })
    }

    async fn ask<T: DeserializeOwned>(&self, asked: Ask<'_>) -> Result<T, Failure> {
        let place = Place {
            address: &self.hub.address,
            trust: &self.hub.trust,
        };
        ask(place, Some(&self.key), asked).await
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failure> {
        self.ask(Ask::new(Method::GET, path)).await
    }

    async fn delete(&self, path: &str) -> Result<(), Failure> {
        self.ask(Ask::new(Method::DELETE, path)).await
    }
}

/// The way to a character, whose id comes from a hub or a screen.
fn at(id: &str) -> Result<String, AppError> {
    match is_character_id(id) {
        true => Ok(format!("/characters/{id}")),
        false => Err(Failure::Odd.into()),
    }
}

// -- Hubs --

/// A hub the player belongs to.
#[derive(Debug, PartialEq, Serialize)]
pub struct ShownHub {
    pub id: String,
    name: String,
    address: String,
    pub me: Me,
    /// Whether the certificate is the server's own, known by the invitation.
    own_certificate: bool,
    /// Copies there that are still to be deleted.
    pending: usize,
    /// Characters that this computer has sent there, or tried to.
    copies: usize,
    /// Other hubs that say that the player is the same member. If this one is one of them at a new
    /// address or with a new certificate, `hub_replace` can put it in the other's place.
    pub may_replace: Vec<String>,
}

fn shown(known: &Known, hub: &Hub) -> ShownHub {
    let count = |deleting| {
        let copies = known.copies.iter().filter(|c| c.hub == hub.id);
        copies.filter(|c| c.is_deleting() == deleting).count()
    };
    ShownHub {
        id: hub.id.clone(),
        name: hub.name.clone(),
        address: hub.address.clone(),
        me: hub.me.clone(),
        own_certificate: matches!(hub.trust, Trust::Certificate(_)),
        pending: count(true),
        copies: count(false),
        may_replace: known
            .hubs
            .iter()
            .filter(|h| h.id != hub.id && h.me.id == hub.me.id)
            .map(|h| h.id.clone())
            .collect(),
    }
}

pub fn list(keep: &Keep) -> Result<Vec<ShownHub>, AppError> {
    let known = keep.known()?;
    Ok(known.hubs.iter().map(|h| shown(&known, h)).collect())
}

fn checked_name(name: &str) -> Result<String, AppError> {
    match is_name(name) {
        true => Ok(name.trim().to_string()),
        false => Err(AppError::validation(say!(
            "A name is one line of at most 100 letters"
        ))),
    }
}

/// `hub_name`: what the player calls it. "": its address. Only the very same place with
/// the same member is a hub that is already known. Everything else is a new one beside it.
pub async fn join(
    keep: &Keep,
    invitation: &str,
    name: &str,
    hub_name: &str,
) -> Result<ShownHub, AppError> {
    let invitation = Invitation::read(invitation).map_err(|e| {
        AppError::validation(match e {
            NotInvited::Unreadable => {
                say!("This is no invitation to a hub. Copy the whole line that you were sent")
            }
            NotInvited::Newer => say!("This invitation is for a newer version of the app"),
        })
    })?;
    let name = checked_name(name)?;
    let hub_name = match hub_name.trim() {
        "" => invitation.address.clone(),
        hub_name => checked_name(hub_name)?,
    };
    // A computer that can't keep the key shouldn't use up the invitation.
    keep.check()?;
    let place = Place {
        address: &invitation.address,
        trust: &invitation.trust,
    };
    let asked = Ask::new(Method::POST, "/join").with(&Join {
        code: invitation.code.reveal(),
        name,
    })?;
    let joined: Joined = ask(place, None, asked).await?;
    let key = Token::read(&joined.key).ok_or(Failure::Odd)?;
    let me = Me {
        id: checked(&joined.me.id)?.to_string(),
        name: tidy_name(&joined.me.name),
        ..joined.me
    };
    let new = Hub {
        id: random_name(),
        name: hub_name,
        address: invitation.address,
        trust: invitation.trust,
        me,
    };
    // Whoever comes back with a new key still has the same copies there.
    let same =
        |h: &&mut Hub| h.me.id == new.me.id && h.trust == new.trust && h.address == new.address;
    let hub = keep.change(|known| match known.hubs.iter_mut().find(same) {
        Some(before) => {
            before.name.clone_from(&new.name);
            before.id.clone()
        }
        None => {
            known.hubs.push(new.clone());
            new.id.clone()
        }
    })?;
    keep.set_key(&hub, Some(&key))?;
    let known = keep.known()?;
    Ok(shown(&known, known.hub(&hub)?))
}

/// The player says that `old` is now `new`, at another address or with another certificate. The
/// copies of the old one are then looked for at the new one. No request, and no key gets around.
pub async fn replace(keep: &Keep, old: &str, new: &str) -> Result<(), AppError> {
    let mut both = [old, new];
    both.sort();
    let _first = keep.lock(both[0]).await?;
    let known = keep.known()?;
    if old == new || known.hub(old)?.me.id != known.hub(new)?.me.id {
        return Err(AppError::validation(say!(
            "You are somebody else at the other hub, so it can't take this one's place"
        )));
    }
    let _second = keep.lock(both[1]).await?;
    keep.change(|known| {
        // Gone in the meantime: then nothing is moved to nowhere.
        known.hub(new)?;
        known.hubs.retain(|h| h.id != old);
        for copy in known.copies.iter_mut().filter(|c| c.hub == old) {
            copy.hub = new.to_string();
        }
        Ok::<_, AppError>(())
    })??;
    keep.set_key(old, None)
}

pub fn rename(keep: &Keep, hub: &str, name: &str) -> Result<(), AppError> {
    let name = checked_name(name)?;
    keep.change(|known| {
        known.hub(hub)?;
        for known in known.hubs.iter_mut().filter(|h| h.id == hub) {
            known.name.clone_from(&name);
        }
        Ok(())
    })?
}

/// Deletes the player's characters there, and the membership.
pub async fn leave(keep: &Keep, hub: &str) -> Result<(), AppError> {
    let _lock = keep.lock(hub).await?;
    let line = Line::to(keep, hub)?;
    // From here on there is no way back.
    keep.change(|known| {
        for copy in known.copies.iter_mut().filter(|c| c.hub == hub) {
            copy.state = Is::Deleting;
        }
    })?;
    match line.delete("/me").await {
        // Left before, and the answer was lost. Or the game master was faster.
        Ok(()) | Err(Failure::Refused(Code::NoMember)) => {}
        Err(failure) => return Err(failure.into()),
    }
    keep.change(|known| known.drop_hub(hub))?;
    keep.set_key(hub, None)
}

/// Only here. What is on the hub stays there, and the player knows.
pub async fn forget(keep: &Keep, hub: &str) -> Result<(), AppError> {
    let _lock = keep.lock(hub).await?;
    keep.set_key(hub, None)?;
    keep.change(|known| known.drop_hub(hub))
}

// -- For the game master --

pub async fn members(keep: &Keep, hub: &str) -> Result<Vec<Member>, AppError> {
    let mut all: Vec<Member> = Line::to(keep, hub)?.get("/members").await?;
    for member in &mut all {
        member.name = tidy_name(&member.name);
    }
    Ok(all)
}

/// With all characters of the member.
pub async fn remove_member(keep: &Keep, hub: &str, member: &str) -> Result<(), AppError> {
    let line = Line::to(keep, hub)?;
    if line.hub.me.id == member {
        let said = say!("That is you. Leave the hub instead");
        return Err(AppError::validation(said));
    }
    let path = format!("/members/{}", checked(member)?);
    Ok(line.delete(&path).await?)
}

pub async fn revoke_key(keep: &Keep, hub: &str, key: &str) -> Result<(), AppError> {
    let line = Line::to(keep, hub)?;
    if line.key.id() == key {
        let said = say!("That is the computer you are using. Leave the hub instead");
        return Err(AppError::validation(said));
    }
    let path = format!("/keys/{}", checked(key)?);
    Ok(line.delete(&path).await?)
}

/// `member`: one who lost the key or has another computer. None: somebody new.
pub async fn invite(keep: &Keep, hub: &str, member: Option<String>) -> Result<Invited, AppError> {
    let asked = Ask::new(Method::POST, "/invitations").with(&Invite { member })?;
    let invited: Invited = Line::to(keep, hub)?.ask(asked).await?;
    match Invitation::read(&invited.invitation) {
        Ok(_) => Ok(invited),
        Err(_) => Err(Failure::Odd.into()),
    }
}

pub async fn invitations(keep: &Keep, hub: &str) -> Result<Vec<OpenInvitation>, AppError> {
    Ok(Line::to(keep, hub)?.get("/invitations").await?)
}

pub async fn take_back_invitation(keep: &Keep, hub: &str, id: &str) -> Result<(), AppError> {
    let path = format!("/invitations/{}", checked(id)?);
    Ok(Line::to(keep, hub)?.delete(&path).await?)
}

// -- One's own characters --

/// What the player would send, to be looked at first.
#[derive(Debug, Serialize)]
pub struct Look {
    /// To be given to the upload, which only sends exactly this.
    pub print: String,
    /// What the hub's server itself is told about it.
    name: String,
    edition: String,
    bytes: usize,
    /// Everything that is sent.
    pub content: String,
    /// The same as pages, as others see it.
    preview: Preview,
}

pub async fn look(
    pool: &SqlitePool,
    game: Data<'_>,
    original: Option<&SqlitePool>,
    character: &str,
    share: Share,
    language: &str,
    paper: Paper,
) -> Result<Look, AppError> {
    may_be_sent(pool, character).await?;
    let made = snapshot::make(pool, game, character, share).await?;
    let content = made.upload.content;
    Ok(Look {
        print: made.print,
        name: made.upload.name,
        edition: made.upload.edition,
        bytes: content.len(),
        preview: snapshot::show(content.clone(), original, language, paper).await?,
        content,
    })
}

/// Asks for a change of a copy that only counts if nothing newer was done with it, and writes its
/// revision down first. `new`: what is asked for with that revision.
async fn in_turn<'a>(
    keep: &Keep,
    line: &Line,
    id: &str,
    new: impl Fn(i64) -> Result<Ask<'a>, AppError>,
) -> Result<Listed, AppError> {
    let hub = &line.hub.id;
    let turn = |after: i64| {
        // By the clock, so that it is also higher if this file comes back from a backup.
        let next = |last: i64| last.saturating_add(1).max(now().as_millis() as i64);
        keep.change(
            |known| match known.copies.iter_mut().find(|c| c.is(hub, id)) {
                Some(copy) => {
                    copy.revision = next(copy.revision.max(after));
                    copy.revision
                }
                None => next(after),
            },
        )
    };
    let first = line.ask(new(turn(0)?)?).await;
    if first != Err(Failure::Refused(Code::Older)) {
        return Ok(first?);
    }
    // Another computer of the player, whose clock is ahead. What is clicked now is the newest.
    let all: Vec<Listed> = line.get("/characters").await?;
    let last = all.iter().find(|c| c.id == id).and_then(|c| c.revision);
    let last = last.ok_or(Failure::Refused(Code::Older))?;
    Ok(line.ask(new(turn(last)?)?).await?)
}

/// Where a character is to go, as the player was shown it.
#[derive(Debug, Clone, Deserialize)]
pub struct Target {
    pub hub: String,
    /// The copy that is replaced. None: it is a new one.
    pub id: Option<String>,
    /// Whether the group can see the copy.
    pub shared: bool,
}

/// Sends a character for the first time or brings its copy up to date. Whether the group sees it
/// stays as it is, and at first it doesn't.
pub async fn upload(
    keep: &Keep,
    pool: &SqlitePool,
    game: Data<'_>,
    to: &Target,
    source: &Source,
    share: Share,
    print: &str,
) -> Result<(), AppError> {
    may_be_sent(pool, &source.character).await?;
    let hub = &*to.hub;
    let _lock = keep.lock(hub).await?;
    let line = Line::to(keep, hub)?;
    let made = snapshot::make(pool, game, &source.character, share).await?;
    if made.print != print {
        return Err(AppError::validation(say!(
            "The character has changed since you looked at it. Look at it again"
        )));
    }
    let new = random_id().map_err(|_| Failure::Odd)?;
    let id = keep.change(|known| {
        let is_own = |c: &Copy| c.hub == hub && c.is_from(source) && !c.is_deleting();
        let is_it = |c: &Copy| is_own(c) && to.id.as_ref().is_none_or(|id| *id == c.id);
        let at = match (known.copies.iter().position(is_it), &to.id) {
            (Some(at), Some(_)) => at,
            // Never another one than the player was shown.
            (None, Some(_)) => return Err(gone()),
            (Some(_), None) => {
                return Err(AppError::validation(say!(
                    "The character has a copy on this hub by now. Go back and update that one"
                )));
            }
            (None, None) => {
                known.copies.push(Copy {
                    hub: hub.to_string(),
                    id: new,
                    source: Some(source.clone()),
                    name: String::new(),
                    state: Is::Wanted,
                    revision: 0,
                    print: None,
                    uploaded: None,
                    shared: false,
                });
                known.copies.len() - 1
            }
        };
        known.set_share(source, Some(share));
        let copy = &mut known.copies[at];
        copy.name.clone_from(&made.upload.name);
        copy.print = None;
        Ok(copy.id.clone())
    })??;
    // It may have been deleted since it was read. Whoever does that looks at the records afterwards,
    // so either this is seen there, or that is seen here.
    if let Err(e) = deletion::is_there(pool, &source.character).await {
        keep.change(|known| {
            let is_new = |c: &Copy| c.is(hub, &id) && c.revision == 0;
            known.copies.retain(|c| !is_new(c));
            known.set_share(source, None);
        })?;
        return Err(e);
    }
    let path = at(&id)?;
    let put = |revision| {
        let upload = made.upload.clone();
        let put = Put {
            revision,
            shared: to.shared,
            upload,
        };
        Ok(Ask::new(Method::PUT, &path).with(&put)?.large())
    };
    let about = match in_turn(keep, &line, &id, put).await {
        Ok(about) => about,
        Err(e) => {
            return Err(match &*e.kind {
                "hub_deleted" => {
                    keep.change(|known| known.deleted(hub, &id))?;
                    e
                }
                "hub_shared_changed" => {
                    set_shared(keep, hub, &id, !to.shared)?;
                    who_can_read_it(!to.shared)
                }
                _ => e,
            });
        }
    };
    keep.change(|known| {
        for copy in known.copies.iter_mut().filter(|c| c.is(hub, &id)) {
            copy.shared = about.shared;
            copy.print = Some(made.print.clone());
            copy.uploaded = Some(now().as_secs() as i64);
        }
    })
}

/// A character's copy on one hub.
#[derive(Debug, PartialEq, Serialize)]
pub struct CopyState {
    hub: String,
    hub_name: String,
    /// For the other commands.
    pub id: String,
    /// Whether the group can see it, or perhaps can, as far as this computer knows.
    pub shared: bool,
    /// None: no upload came through for sure.
    pub uploaded: Option<i64>,
    /// Another upload would change something.
    pub out_of_date: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Copies {
    /// What was chosen the last time.
    pub share: Share,
    pub copies: Vec<CopyState>,
    /// Sent from other campaign files, where a character has the same id. `adopt` makes one a copy
    /// of this character, if the player says so.
    pub elsewhere: Vec<Sent>,
}

/// A copy on a hub, and where it came from.
#[derive(Debug, PartialEq, Serialize)]
pub struct Sent {
    pub hub: String,
    hub_name: String,
    pub id: String,
    /// Of the character.
    name: String,
    /// The campaign's.
    pub file: String,
}

fn sent(known: &Known, wanted: impl Fn(&Copy) -> bool) -> Vec<Sent> {
    let from = |c: &Copy| c.source.as_ref().map(|s| s.file.clone());
    let sent = |copy: &Copy| Sent {
        hub: copy.hub.clone(),
        hub_name: hub_name(known, copy),
        id: copy.id.clone(),
        name: copy.name.clone(),
        file: from(copy).unwrap_or_default(),
    };
    let copies = known.copies.iter().filter(|c| wanted(c));
    copies.map(sent).collect()
}

/// Asks no hub, so it says what was so the last time.
pub async fn copies(
    keep: &Keep,
    pool: &SqlitePool,
    game: Data<'_>,
    source: &Source,
) -> Result<Copies, AppError> {
    let known = keep.known()?;
    let share = known.share(source).unwrap_or_default();
    let is_own = |c: &&Copy| c.is_from(source) && !c.is_deleting();
    let own: Vec<&Copy> = known.copies.iter().filter(is_own).collect();
    let print = match own.is_empty() {
        true => None,
        false => Some(
            snapshot::make(pool, game, &source.character, share)
                .await?
                .print,
        ),
    };
    let state = |copy: &Copy| CopyState {
        hub: copy.hub.clone(),
        hub_name: hub_name(&known, copy),
        id: copy.id.clone(),
        shared: copy.shared,
        uploaded: copy.uploaded,
        out_of_date: copy.print != print,
    };
    Ok(Copies {
        share,
        copies: own.into_iter().map(state).collect(),
        elsewhere: sent(&known, |c| c.is_like(source) && !c.is_deleting()),
    })
}

/// The player says that a copy which was sent from another file is this character's: the file was
/// moved, or this is the one that goes on.
pub fn adopt(keep: &Keep, source: &Source, hub: &str, id: &str) -> Result<(), AppError> {
    let is_it = |c: &&mut Copy| c.is(hub, id) && c.is_like(source) && !c.is_deleting();
    keep.change(|known| {
        let copy = known.copies.iter_mut().find(is_it).ok_or_else(gone)?;
        let before = copy.source.replace(source.clone());
        if known.share(source).is_none() {
            let share = before.and_then(|before| known.share(&before));
            known.set_share(source, share);
        }
        Ok(())
    })?
}

fn gone() -> AppError {
    Failure::Refused(Code::NotThere).into()
}

/// Of a hub that isn't known, which can't be unless somebody has changed the file, "?".
fn hub_name(known: &Known, copy: &Copy) -> String {
    known
        .hub(&copy.hub)
        .map_or("?".to_string(), |h| h.name.clone())
}

/// Whether the whole group sees it, or only the game master.
pub async fn share(keep: &Keep, hub: &str, id: &str, shared: bool) -> Result<(), AppError> {
    if shared {
        let known = keep.known()?;
        let copy = known.copies.iter().find(|c| c.is(hub, id));
        if let Some(from) = copy.and_then(|c| c.source.as_ref()) {
            may_be_shared(Path::new(&from.file), &from.character).await?;
        }
    }
    let _lock = keep.lock(hub).await?;
    let line = Line::to(keep, hub)?;
    let path = format!("{}/shared", at(id)?);
    // If the answer gets lost, the group may see it.
    if shared {
        set_shared(keep, hub, id, true)?;
    }
    let sharing = |revision| Ok(Ask::new(Method::PUT, &path).with(&Sharing { shared, revision })?);
    let about = in_turn(keep, &line, id, sharing).await?;
    set_shared(keep, hub, id, about.shared)
}

fn set_shared(keep: &Keep, hub: &str, id: &str, shared: bool) -> Result<(), AppError> {
    keep.change(|known| {
        for copy in known.copies.iter_mut().filter(|c| c.is(hub, id)) {
            copy.shared = shared;
        }
    })
}

/// The hub knows it better than this computer.
fn who_can_read_it(shared: bool) -> AppError {
    let said = match shared {
        true => say!(
            "Nothing was sent: your group can read this copy, probably since you shared it from \
             another computer. If the group is to have it like this, send it again"
        ),
        false => say!(
            "Nothing was sent: your group can't read this copy any more, probably since you \
             stopped sharing it from another computer. You can send it again"
        ),
    };
    error("hub_shared_changed", said)
}

// -- Everybody's characters --

#[derive(Debug, Serialize)]
pub struct ListedCharacter {
    #[serde(flatten)]
    pub about: Listed,
    /// The app's own id, if this computer has sent it.
    pub character: Option<String>,
    /// It takes a newer app to open it.
    newer: bool,
}

/// A hub can say anything.
fn tidy(about: &mut Listed) {
    for text in [&mut about.name, &mut about.owner_name, &mut about.edition] {
        *text = tidy_name(text);
    }
}

pub async fn characters(keep: &Keep, hub: &str) -> Result<Vec<ListedCharacter>, AppError> {
    let mut all: Vec<Listed> = Line::to(keep, hub)?.get("/characters").await?;
    for one in &mut all {
        at(&one.id)?;
        tidy(one);
    }
    // What was done from another computer. If this one has asked for something newer, its answer is
    // still to come, or was lost.
    let news = |c: &Copy| {
        let is_it = |a: &&Listed| a.mine && c.is(hub, &a.id) && a.shared != c.shared;
        let newer = |a: &&Listed| a.revision.is_some_and(|r| r >= c.revision);
        all.iter().filter(is_it).find(newer).map(|a| a.shared)
    };
    if keep.known()?.copies.iter().any(|c| news(c).is_some()) {
        keep.change(|known| {
            for copy in known.copies.iter_mut() {
                copy.shared = news(copy).unwrap_or(copy.shared);
            }
        })?;
    }
    let known = keep.known()?;
    let own = |id: &str| {
        let copy = known.copies.iter().find(|c| c.is(hub, id))?;
        Some(copy.source.as_ref()?.character.clone())
    };
    let listed = |about: Listed| ListedCharacter {
        character: own(&about.id),
        newer: about.format > FORMAT,
        about,
    };
    Ok(all.into_iter().map(listed).collect())
}

#[derive(Debug, Serialize)]
pub struct Opened {
    pub about: Listed,
    pub preview: Preview,
}

pub async fn open(
    keep: &Keep,
    original: Option<&SqlitePool>,
    hub: &str,
    id: &str,
    language: &str,
    paper: Paper,
) -> Result<Opened, AppError> {
    let path = at(id)?;
    let asked = Ask::new(Method::GET, &path).large();
    let found: Character = Line::to(keep, hub)?.ask(asked).await?;
    let mut about = found.about;
    tidy(&mut about);
    Ok(Opened {
        about,
        preview: snapshot::show(found.content, original, language, paper).await?,
    })
}

// -- Deleting --

/// A copy that is, or may be, still on a hub although it should be gone.
#[derive(Debug, PartialEq, Serialize)]
pub struct StillThere {
    pub hub: String,
    hub_name: String,
    pub id: String,
    /// Of the character.
    pub name: String,
    /// Why, if it was just tried.
    pub why: Option<Said>,
}

fn still_there(known: &Known, copy: &Copy, why: Option<Said>) -> StillThere {
    StillThere {
        hub: copy.hub.clone(),
        hub_name: hub_name(known, copy),
        id: copy.id.clone(),
        name: copy.name.clone(),
        why,
    }
}

pub fn pending(keep: &Keep) -> Result<Vec<StillThere>, AppError> {
    let known = keep.known()?;
    let all = known.copies.iter().filter(|c| c.is_deleting());
    Ok(all.map(|c| still_there(&known, c, None)).collect())
}

/// Written down first, so that nothing is forgotten if the app ends in between. Returns those that
/// weren't to go before.
fn mark(keep: &Keep, wanted: impl Fn(&Copy) -> bool) -> Result<Vec<CopyId>, AppError> {
    let mut marked = vec![];
    let is_it = |c: &Copy| !c.is_deleting() && wanted(c);
    // Whoever never had a copy gets no file about them either.
    if keep.known()?.copies.iter().any(is_it) {
        keep.change(|known| {
            for copy in known.copies.iter_mut().filter(|c| is_it(c)) {
                copy.state = Is::Marked;
                marked.push(id_of(copy));
            }
        })?;
    }
    Ok(marked)
}

async fn delete_one(keep: &Keep, copy: &Copy) -> Result<(), AppError> {
    let (line, path) = (Line::to(keep, &copy.hub)?, at(&copy.id)?);
    // It may be wanted again, but not from here on.
    let is_to_go = keep.change(|known| {
        let is_it = |c: &&mut Copy| c.is(&copy.hub, &copy.id) && c.is_deleting();
        let found = known.copies.iter_mut().find(is_it);
        found.map(|c| c.state = Is::Deleting).is_some()
    })?;
    if !is_to_go {
        return Ok(());
    }
    match line.delete(&path).await {
        // All of a member's characters go with the member.
        Ok(()) | Err(Failure::Refused(Code::NoMember)) => {}
        Err(failure) => return Err(failure.into()),
    }
    keep.change(|known| known.deleted(&copy.hub, &copy.id))
}

/// Returns those that couldn't be deleted. They stay written down.
async fn delete_at(
    keep: &Keep,
    hub: &str,
    wanted: &(impl Fn(&Copy) -> bool + Sync),
) -> Result<Vec<StillThere>, AppError> {
    let _lock = keep.lock(hub).await?;
    let is_it = |c: &Copy| c.hub == hub && wanted(c);
    mark(keep, is_it)?;
    let known = keep.known()?;
    let mut left = vec![];
    let mut away = None;
    for copy in known.copies.iter().filter(|c| is_it(c)) {
        if away.is_none()
            && let Err(e) = delete_one(keep, copy).await
        {
            // The hub would say the same to each copy.
            let is_away = matches!(&*e.kind, "hub_away" | "hub_no_key");
            let why = Some(e.told());
            if is_away {
                away.clone_from(&why);
            }
            left.push(still_there(&known, copy, why));
        } else if away.is_some() {
            left.push(still_there(&known, copy, away.clone()));
        }
    }
    Ok(left)
}

/// What goes wrong at one hub doesn't hold up the others.
async fn delete_at_all(
    keep: &Keep,
    hubs: BTreeSet<String>,
    wanted: impl Fn(&Copy) -> bool + Sync,
) -> Result<Vec<StillThere>, AppError> {
    let mut left = vec![];
    for hub in hubs {
        match delete_at(keep, &hub, &wanted).await {
            Ok(some) => left.extend(some),
            Err(e) => {
                let (known, why) = (keep.known()?, e.told());
                let copies = known.copies.iter().filter(|c| c.hub == hub && wanted(c));
                left.extend(copies.map(|c| still_there(&known, c, Some(why.clone()))));
            }
        }
    }
    Ok(left)
}

/// Asks the hubs to delete what is to go, and returns what is left. `only`: some of it.
pub async fn retry(keep: &Keep, only: Option<&[CopyId]>) -> Result<Vec<StillThere>, AppError> {
    let is_it = |c: &Copy| c.is_deleting() && only.is_none_or(|some| is_among(some, c));
    let copies = keep.known()?.copies.into_iter().filter(is_it);
    delete_at_all(keep, copies.map(|c| c.hub).collect(), is_it).await
}

/// One copy, which may have been sent from another computer.
pub async fn delete(
    keep: &Keep,
    hub: &str,
    id: &str,
    name: &str,
) -> Result<Vec<StillThere>, AppError> {
    at(id)?;
    keep.change(|known| {
        known.hub(hub)?;
        if !known.copies.iter().any(|c| c.is(hub, id)) {
            known.copies.push(Copy {
                hub: hub.to_string(),
                id: id.to_string(),
                source: None,
                name: tidy_name(name),
                state: Is::Marked,
                revision: 0,
                print: None,
                uploaded: None,
                shared: false,
            });
        }
        Ok::<_, AppError>(())
    })??;
    delete_at_all(keep, [hub.to_string()].into(), |c| c.is(hub, id)).await
}

/// What a hub has of a character that is about to be deleted here.
#[derive(Debug, PartialEq, Serialize)]
pub struct ToGo {
    /// Its copies, which go with it.
    pub own: Vec<Sent>,
    /// Those from other files, which only go if the player says so.
    pub elsewhere: Vec<Sent>,
}

pub fn to_go(keep: &Keep, source: &Source) -> Result<ToGo, AppError> {
    let known = keep.known()?;
    Ok(ToGo {
        own: sent(&known, |c| c.is_from(source)),
        elsewhere: sent(&known, |c| c.is_like(source) && !c.is_deleting()),
    })
}

/// A copy by the ids that a hub and its character have.
#[derive(Debug, Deserialize)]
pub struct CopyId {
    pub hub: String,
    pub id: String,
}

/// A character that was deleted here.
#[derive(Debug, Serialize)]
pub struct Deleted {
    /// What couldn't be cleaned up.
    pub note: Option<Said>,
    /// Its copies, for `retry`. No hub was asked yet.
    pub copies: Vec<StillThere>,
}

/// Deletes a character from the campaign, for good. That its copies are to go is written down
/// first. This waits for no hub, not even for an upload that is under way. `also`: copies from
/// other files that the player wants to go, too.
pub async fn delete_here(
    keep: &Keep,
    pool: &SqlitePool,
    source: &Source,
    also: &[CopyId],
) -> Result<Deleted, AppError> {
    deletion::is_there(pool, &source.character).await?;
    // Those marked here, and not what was to go before.
    let is_chosen = |c: &Copy| c.is_like(source) && is_among(also, c);
    let marked = mark(keep, |c| c.is_from(source) || is_chosen(c))?;
    let failed = match deletion::delete_character_db(pool, &source.character).await {
        Ok(note) => {
            return Ok(match deleted(keep, source, &marked) {
                Ok(copies) => Deleted { note, copies },
                // It is gone all the same.
                Err(e) => Deleted {
                    note: Some(say!(
                        "What the app knows of its copies on hubs couldn't be changed: {why}",
                        why = e.told()
                    )),
                    copies: vec![],
                },
            });
        }
        Err(e) => e,
    };
    let there = deletion::is_there(pool, &source.character).await;
    if there.is_err_and(|e| e.kind == "not_found") {
        return Err(failed);
    }
    // Nothing is lost, so the copies are wanted again: those that no hub was asked to delete in the
    // meantime. Whoever asks one changes the state first, in the same file.
    let back = keep.change(|known| {
        for copy in known.copies.iter_mut() {
            if copy.state == Is::Marked && is_among(&marked, copy) {
                copy.state = Is::Wanted;
            }
        }
    });
    match back {
        Ok(()) => Err(failed),
        Err(e) => Err(AppError::validation(say!(
            "{why}. Its copies on hubs are still marked to be deleted: {also}",
            why = failed.told(),
            also = e.told()
        ))),
    }
}

fn id_of(copy: &Copy) -> CopyId {
    let (hub, id) = (copy.hub.clone(), copy.id.clone());
    CopyId { hub, id }
}

fn is_among(some: &[CopyId], copy: &Copy) -> bool {
    some.iter().any(|one| copy.is(&one.hub, &one.id))
}

fn deleted(keep: &Keep, source: &Source, marked: &[CopyId]) -> Result<Vec<StillThere>, AppError> {
    // One can have been on its way while the character went. Any later one sees that it is gone.
    mark(keep, |c| c.is_from(source))?;
    if keep.known()?.share(source).is_some() {
        keep.change(|known| known.set_share(source, None))?;
    }
    let known = keep.known()?;
    // Also those that were to go before: they were announced with the others.
    let is_it = |c: &&Copy| c.is_deleting() && (c.is_from(source) || is_among(marked, c));
    let copies = known.copies.iter().filter(is_it);
    Ok(copies.map(|c| still_there(&known, c, None)).collect())
}

/// The player leaves it on the hub, if it is still there.
pub fn give_up(keep: &Keep, hub: &str, id: &str) -> Result<(), AppError> {
    keep.change(|known| known.copies.retain(|c| !(c.is(hub, id) && c.is_deleting())))
}

// -- For the frontend --

/// The open campaign with one of its characters.
async fn source(
    state: &State<'_, AppState>,
    character: String,
) -> Result<(SqlitePool, Source), AppError> {
    let OpenCampaign { pool, path } = get_campaign(state).await?;
    // However it was opened.
    let file = std::fs::canonicalize(&path).unwrap_or(path);
    let campaign = sqlx::query_scalar("SELECT id FROM campaigns LIMIT 1");
    let source = Source {
        campaign: campaign.fetch_one(&pool).await?,
        file: file.display().to_string(),
        character,
    };
    Ok((pool, source))
}

#[tauri::command]
pub async fn hub_list() -> Result<Vec<ShownHub>, AppError> {
    list(&Keep::own()?)
}

#[tauri::command]
pub async fn hub_join(
    invitation: String,
    name: String,
    hub_name: String,
) -> Result<ShownHub, AppError> {
    join(&Keep::own()?, &invitation, &name, &hub_name).await
}

#[tauri::command]
pub async fn hub_replace(old: String, new: String) -> Result<(), AppError> {
    replace(&Keep::own()?, &old, &new).await
}

#[tauri::command]
pub async fn hub_rename(hub: String, name: String) -> Result<(), AppError> {
    rename(&Keep::own()?, &hub, &name)
}

#[tauri::command]
pub async fn hub_leave(hub: String) -> Result<(), AppError> {
    leave(&Keep::own()?, &hub).await
}

#[tauri::command]
pub async fn hub_forget(hub: String) -> Result<(), AppError> {
    forget(&Keep::own()?, &hub).await
}

#[derive(Serialize)]
pub struct Group {
    members: Vec<Member>,
    /// Which of the keys is this computer's. That is no secret.
    this_computer: String,
}

#[tauri::command]
pub async fn hub_members(hub: String) -> Result<Group, AppError> {
    let keep = Keep::own()?;
    Ok(Group {
        members: members(&keep, &hub).await?,
        this_computer: keep.key(&hub)?.id(),
    })
}

#[tauri::command]
pub async fn hub_remove_member(hub: String, member: String) -> Result<(), AppError> {
    remove_member(&Keep::own()?, &hub, &member).await
}

#[tauri::command]
pub async fn hub_revoke_key(hub: String, key: String) -> Result<(), AppError> {
    revoke_key(&Keep::own()?, &hub, &key).await
}

#[tauri::command]
pub async fn hub_invite(hub: String, member: Option<String>) -> Result<Invited, AppError> {
    invite(&Keep::own()?, &hub, member).await
}

#[tauri::command]
pub async fn hub_invitations(hub: String) -> Result<Vec<OpenInvitation>, AppError> {
    invitations(&Keep::own()?, &hub).await
}

#[tauri::command]
pub async fn hub_take_back_invitation(hub: String, id: String) -> Result<(), AppError> {
    take_back_invitation(&Keep::own()?, &hub, &id).await
}

#[tauri::command]
pub async fn hub_copies(
    state: State<'_, AppState>,
    character_id: String,
) -> Result<Copies, AppError> {
    let (pool, source) = source(&state, character_id).await?;
    copies(&Keep::own()?, &pool, Data::Own(&state), &source).await
}

#[tauri::command]
pub async fn hub_adopt(
    state: State<'_, AppState>,
    character_id: String,
    hub: String,
    id: String,
) -> Result<(), AppError> {
    let (_, source) = source(&state, character_id).await?;
    adopt(&Keep::own()?, &source, &hub, &id)
}

#[tauri::command]
pub async fn hub_look(
    state: State<'_, AppState>,
    character_id: String,
    share: Share,
    language: String,
    paper: Paper,
) -> Result<Look, AppError> {
    let pool = get_pool(&state).await?;
    let original = state.original_data().await;
    let (game, original, id) = (Data::Own(&state), original.as_ref(), &character_id);
    look(&pool, game, original, id, share, &language, paper).await
}

#[tauri::command]
pub async fn hub_upload(
    state: State<'_, AppState>,
    to: Target,
    character_id: String,
    share: Share,
    print: String,
) -> Result<(), AppError> {
    let (pool, source) = source(&state, character_id).await?;
    let (keep, game) = (Keep::own()?, Data::Own(&state));
    upload(&keep, &pool, game, &to, &source, share, &print).await
}

#[tauri::command]
pub async fn hub_share(
    state: State<'_, AppState>,
    hub: String,
    id: String,
    shared: bool,
) -> Result<(), AppError> {
    let keep = Keep::own()?;
    // The campaign in view may have been moved since the character was sent.
    if let (true, Ok(pool)) = (shared, get_pool(&state).await) {
        let known = keep.known()?;
        let copy = known.copies.iter().find(|c| c.is(&hub, &id));
        if let Some(from) = copy.and_then(|c| c.source.as_ref()) {
            may_be_sent(&pool, &from.character).await?;
        }
    }
    share(&keep, &hub, &id, shared).await
}

#[tauri::command]
pub async fn hub_characters(hub: String) -> Result<Vec<ListedCharacter>, AppError> {
    characters(&Keep::own()?, &hub).await
}

#[tauri::command]
pub async fn hub_open(
    state: State<'_, AppState>,
    hub: String,
    id: String,
    language: String,
    paper: Paper,
    view: String,
) -> Result<Opened, AppError> {
    let work = async {
        // It can be read without any game data as well.
        let original = state.original_data().await;
        let keep = Keep::own()?;
        open(&keep, original.as_ref(), &hub, &id, &language, paper).await
    };
    state.reading.open(view, work).await
}

/// The view was closed, so nobody waits for its character any more.
#[tauri::command]
pub fn hub_close(state: State<'_, AppState>, view: String) {
    state.reading.close(&view);
}

#[tauri::command]
pub async fn delete_character(
    state: State<'_, AppState>,
    character_id: String,
    also: Vec<CopyId>,
) -> Result<Deleted, AppError> {
    let (pool, source) = source(&state, character_id).await?;
    let done = delete_here(&Keep::own()?, &pool, &source, &also).await?;
    // It may have been for this one.
    *state.proposed.lock().await = None;
    Ok(done)
}

#[tauri::command]
pub async fn hub_to_go(state: State<'_, AppState>, character_id: String) -> Result<ToGo, AppError> {
    to_go(&Keep::own()?, &source(&state, character_id).await?.1)
}

#[tauri::command]
pub async fn hub_delete(
    hub: String,
    id: String,
    name: String,
) -> Result<Vec<StillThere>, AppError> {
    delete(&Keep::own()?, &hub, &id, &name).await
}

#[tauri::command]
pub async fn hub_pending() -> Result<Vec<StillThere>, AppError> {
    pending(&Keep::own()?)
}

#[tauri::command]
pub async fn hub_retry(only: Option<Vec<CopyId>>) -> Result<Vec<StillThere>, AppError> {
    retry(&Keep::own()?, only.as_deref()).await
}

#[tauri::command]
pub async fn hub_give_up(hub: String, id: String) -> Result<(), AppError> {
    give_up(&Keep::own()?, &hub, &id)
}

/// Where a character goes if this is all that the player was shown.
#[cfg(test)]
pub fn target(keep: &Keep, hub: &str, source: &Source) -> Target {
    let known = keep.known().unwrap();
    let is_it = |c: &&Copy| c.hub == hub && c.is_from(source) && !c.is_deleting();
    let copy = known.copies.iter().find(is_it);
    Target {
        hub: hub.to_string(),
        id: copy.map(|c| c.id.clone()),
        shared: copy.is_some_and(|c| c.shared),
    }
}

/// As if it was deleted here just now.
#[cfg(test)]
pub async fn delete_everywhere(keep: &Keep, source: &Source) -> Result<Vec<StillThere>, AppError> {
    let copies = deleted(keep, source, &[])?;
    let id = |c: StillThere| CopyId {
        hub: c.hub,
        id: c.id,
    };
    let all: Vec<_> = copies.into_iter().map(id).collect();
    retry(keep, Some(&all)).await
}

#[cfg(test)]
mod tests {
    use personafix_core::model::attributes::Metatype;
    use personafix_core::model::edition::Edition;

    use super::super::client::tests::{Fake, answer};
    use super::super::keep::from;
    use super::*;
    use crate::commands::campaign::create_campaign_db;
    use crate::commands::character::create_character_db;
    use crate::commands::test_support::setup_test_db;

    /// A server that lets everybody in as the member with this id.
    async fn hub(member: &str) -> Fake {
        let key = Token::new().unwrap().reveal();
        let me = Me {
            id: member.to_string(),
            name: "Ann".to_string(),
            game_master: false,
        };
        let joined = serde_json::to_string(&Joined { key, me }).unwrap();
        Fake::new(&answer("200 OK", "", &joined)).await
    }

    fn invitation(address: &str, trust: Trust) -> String {
        let code = Token::new().unwrap();
        let address = address.to_string();
        Invitation {
            address,
            trust,
            code,
        }
        .reveal()
    }

    async fn go(keep: &Keep, address: &str, trust: Trust) -> ShownHub {
        let line = invitation(address, trust);
        join(keep, &line, "Ann", "").await.unwrap()
    }

    #[tokio::test]
    async fn an_invitation_never_changes_a_known_hub() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        let real = hub("a1").await;
        let mine = go(&keep, &real.address, real.trust()).await;
        let copy = |hub: &str, character: &str, id: &str| Copy {
            hub: hub.to_string(),
            id: id.to_string(),
            source: Some(from(character)),
            name: "Testa".to_string(),
            state: Is::Wanted,
            revision: 0,
            print: None,
            uploaded: None,
            shared: false,
        };
        keep.change(|k| k.copies.push(copy(&mine.id, "c", "t")))
            .unwrap();
        let first = keep.known().unwrap().hubs[0].clone();
        let old_key = keep.key(&mine.id).unwrap();

        // It says that the player is the same member, but it is another place.
        let thief = hub("a1").await;
        let other = go(&keep, &thief.address, thief.trust()).await;
        assert_ne!(other.id, mine.id);
        assert_eq!(other.may_replace, std::slice::from_ref(&mine.id));
        let known = keep.known().unwrap();
        assert_eq!((known.hubs.len(), &known.hubs[0]), (2, &first));
        assert_eq!(known.copies[0].hub, mine.id);
        assert_eq!(keep.key(&mine.id).unwrap(), old_key);
        // The same address with another certificate isn't even reached.
        for trust in [Trust::Certificate("ab".repeat(32)), Trust::Roots] {
            let line = invitation(&real.address, trust);
            let refused = join(&keep, &line, "Ann", "").await.unwrap_err();
            assert_eq!(refused.kind, "hub_stranger");
        }
        assert_eq!(keep.known().unwrap(), known);

        // The very same place gives a new key. How the address is spelled doesn't matter.
        let shouted = real.trust();
        let Trust::Certificate(print) = &shouted else {
            panic!()
        };
        let shouted = Trust::Certificate(print.to_uppercase());
        let address = real.address.replace(':', ".:0");
        let again = go(&keep, &address, shouted).await;
        assert_eq!(again.id, mine.id);
        assert_eq!(keep.known().unwrap(), known);

        // Another member, or another hub, can't take the place of one.
        let second = go_as("b2", &keep).await;
        assert!(second.may_replace.is_empty());
        for (old, new) in [(&mine.id, &second.id), (&mine.id, &mine.id)] {
            assert!(replace(&keep, old, new).await.is_err());
        }
        // The player says that the other one is the new place.
        keep.change(|k| {
            k.copies.push(copy(&mine.id, "d", "t2"));
            k.copies.push(copy(&other.id, "d", "t3"));
        })
        .unwrap();
        replace(&keep, &mine.id, &other.id).await.unwrap();
        let known = keep.known().unwrap();
        let copies: Vec<_> = known.copies.iter().map(|c| (&*c.hub, &*c.id)).collect();
        let there = &*other.id;
        assert_eq!(copies, [(there, "t"), (there, "t2"), (there, "t3")]);
        assert_eq!(known.hubs.len(), 2);
        assert!(keep.key(&mine.id).is_err() && keep.key(&other.id).is_ok());
        // It never hears a key of the old one.
        let heard = String::from_utf8(thief.heard()).unwrap();
        assert!(!heard.contains("authorization") && !heard.contains(&old_key.reveal()));
        assert!(join(&keep, "personafix-hub:x", "Ann", "").await.is_err());
    }

    /// Twenty wrong ones, and the hub takes nothing from this address for a while.
    #[tokio::test]
    async fn a_revoked_key_is_tried_once_and_not_for_each_copy() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        let real = hub("a1").await;
        let mine = go(&keep, &real.address, real.trust()).await;
        let no = Fake::new(&answer("401 No", "", r#"{"code":"no_key"}"#)).await;
        keep.change(|k| {
            k.hubs[0].address = no.address.clone();
            k.hubs[0].trust = no.trust();
            k.copies.extend((0..25).map(|i| Copy {
                hub: mine.id.clone(),
                id: format!("{i:064}"),
                source: Some(from("c")),
                name: "Testa".to_string(),
                state: Is::Deleting,
                revision: 0,
                print: None,
                uploaded: None,
                shared: false,
            }));
        })
        .unwrap();
        let left = retry(&keep, None).await.unwrap();
        assert!(left.len() == 25 && left.iter().all(|l| l.why.is_some()));
        let heard = String::from_utf8(no.heard()).unwrap();
        assert_eq!(heard.matches("DELETE /v1/").count(), 1);
    }

    #[tokio::test]
    async fn what_a_hub_says_of_a_character_is_plain_text() {
        let about = |id: &str| {
            serde_json::json!({
                "id": id, "owner": "m", "owner_name": "A\u{202e}nn", "mine": false,
                "name": "Te\u{200b}sta\n", "edition": format!("S\u{202e}R5{}", "x".repeat(9999)),
                "format": 1, "shared": true, "created": 1, "updated": 1, "bytes": 1,
            })
        };
        for (id, fine) in [("0".repeat(64), true), ("../me".to_string(), false)] {
            let list = serde_json::json!([about(&id)]).to_string();
            let fake = Fake::new(&answer("200 OK", "", &list)).await;
            let folder = tempfile::tempdir().unwrap();
            let keep = Keep::at(folder.path().to_path_buf());
            let me = Me {
                id: "m2".to_string(),
                name: "Bob".to_string(),
                game_master: false,
            };
            let hub = Hub {
                id: "h".to_string(),
                name: "Hub".to_string(),
                address: fake.address.clone(),
                trust: fake.trust(),
                me,
            };
            keep.change(|k| k.hubs.push(hub)).unwrap();
            keep.set_key("h", Some(&Token::new().unwrap())).unwrap();
            let all = characters(&keep, "h").await;
            if !fine {
                assert_eq!(all.unwrap_err().kind, "hub_odd");
                continue;
            }
            let about = &all.unwrap()[0].about;
            assert_eq!((&*about.name, &*about.owner_name), ("Testa", "Ann"));
            assert!(about.edition.starts_with("SR5") && about.edition.len() <= 100);
        }
    }

    /// As while an upload is under way in another window.
    #[tokio::test]
    async fn an_action_waits_for_the_one_before_and_looks_again() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        let (one, two) = (hub("a1").await, hub("a1").await);
        let mine = go(&keep, &one.address, one.trust()).await.id;
        let other = go(&keep, &two.address, two.trust()).await.id;
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, metatype) = (Edition::SR5, Metatype::Elf);
        create_character_db(&pool, "a", "c1", &edition, "Testa", &metatype, None)
            .await
            .unwrap();
        let (game, id) = (Data::Same(None), "0".repeat(64));
        let print = snapshot::make(&pool, game, "a", Share::default()).await;
        let print = print.unwrap().print;

        let before = (keep.known().unwrap(), one.heard(), two.heard());
        let lock = keep.lock(&mine).await.unwrap();
        let soon = std::time::Duration::from_millis(300);
        let waits = |what: &str, over: bool| {
            assert!(!over, "{what}");
            let now = (keep.known().unwrap(), one.heard(), two.heard());
            assert!(now == before, "{what}");
        };
        macro_rules! waits {
            ($($action:expr),* $(,)?) => {$(
                let done = tokio::time::timeout(soon, $action).await;
                waits(stringify!($action), done.is_ok());
            )*};
        }
        let choice = Share::default();
        let to = target(&keep, &mine, &from("a"));
        waits!(
            upload(&keep, &pool, game, &to, &from("a"), choice, &print),
            share(&keep, &mine, &id, true),
            leave(&keep, &mine),
            forget(&keep, &mine),
            replace(&keep, &mine, &other),
            replace(&keep, &other, &mine),
        );
        // The hub is forgotten while the upload waits.
        let source = from("a");
        let all = async {
            let (sent, ()) = tokio::join!(
                upload(&keep, &pool, game, &to, &source, choice, &print),
                async {
                    tokio::time::sleep(soon).await;
                    keep.change(|k| k.drop_hub(&mine)).unwrap();
                    drop(lock);
                }
            );
            sent
        };
        assert_eq!(all.await.unwrap_err().kind, "hub_no_member");
        assert!(keep.known().unwrap().copies.is_empty() && one.heard() == before.1);
    }

    /// The file goes at once, whatever the hubs are doing.
    #[tokio::test]
    async fn a_character_is_deleted_here_without_waiting_for_a_hub() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("hub");
        let keep = Keep::at(place.clone());
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, metatype) = (Edition::SR5, Metatype::Elf);
        for id in ["a", "b", "c"] {
            create_character_db(&pool, id, "c1", &edition, id, &metatype, None)
                .await
                .unwrap();
        }
        // Whoever never uses a hub doesn't even get the folder.
        let done = delete_here(&keep, &pool, &from("c"), &[]).await.unwrap();
        assert!(done.note.is_none() && done.copies.is_empty());
        assert!(retry(&keep, None).await.unwrap().is_empty());
        assert!(to_go(&keep, &from("c")).unwrap().own.is_empty() && !place.exists());

        let server = hub("a1").await;
        let mine = go(&keep, &server.address, server.trust()).await;
        let copy = |character: &str| Copy {
            hub: mine.id.clone(),
            id: character.repeat(64),
            source: Some(from(character)),
            name: "Testa".to_string(),
            state: Is::Wanted,
            revision: 0,
            print: None,
            uploaded: None,
            shared: false,
        };
        keep.change(|k| k.copies.extend([copy("a"), copy("b")]))
            .unwrap();
        assert_eq!(to_go(&keep, &from("a")).unwrap().own.len(), 1);
        let heard = server.heard();
        let _upload = keep.lock(&mine.id).await.unwrap();
        let soon = std::time::Duration::from_secs(5);
        let done = tokio::time::timeout(soon, delete_here(&keep, &pool, &from("a"), &[])).await;
        let done = done.unwrap().unwrap();
        assert!(done.note.is_none() && server.heard() == heard);
        assert!(done.copies.len() == 1 && done.copies[0].id == "a".repeat(64));
        let shown = list(&keep).unwrap();
        assert_eq!((shown[0].copies, shown[0].pending), (1, 1));
        let left = pending(&keep).unwrap();
        assert!(left.len() == 1 && left[0].name == "Testa");
        assert_eq!(keep.known().unwrap().copies[1], copy("b"));
        // One that isn't there marks nothing.
        keep.change(|k| k.copies.push(copy("x"))).unwrap();
        let odd = delete_here(&keep, &pool, &from("x"), &[])
            .await
            .unwrap_err();
        assert_eq!(odd.kind, "not_found");
        assert_eq!(pending(&keep).unwrap().len(), 1);
    }

    /// Files get copied, and anybody can make one with the same ids.
    #[tokio::test]
    async fn a_character_of_another_file_is_another_one() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().join("hub"));
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, metatype) = (Edition::SR5, Metatype::Elf);
        create_character_db(&pool, "a", "c1", &edition, "Testa", &metatype, None)
            .await
            .unwrap();
        let server = hub("a1").await;
        let mine = go(&keep, &server.address, server.trust()).await.id;
        let id = |n: usize| n.to_string().repeat(64);
        let copy = |n: usize, source: Source| Copy {
            hub: mine.clone(),
            id: id(n),
            source: Some(source),
            name: "Testa".to_string(),
            state: Is::Wanted,
            revision: 0,
            print: None,
            uploaded: None,
            shared: false,
        };
        let backup = Source {
            file: "/backup/mine.srx".to_string(),
            ..from("a")
        };
        let crafted = Source {
            campaign: "c2".to_string(),
            ..from("a")
        };
        let notes = Share {
            notes: true,
            ..Default::default()
        };
        let set = |k: &mut Known| {
            k.copies = vec![
                copy(1, from("a")),
                copy(2, backup.clone()),
                copy(3, crafted.clone()),
            ];
            k.set_share(&from("a"), Some(notes));
        };
        let states = || {
            let known = keep.known().unwrap();
            let states = known.copies.into_iter().map(|c| c.state);
            states.collect::<Vec<_>>()
        };
        let game = Data::Same(None);
        keep.change(set).unwrap();
        for (source, own) in [(&from("a"), 1), (&backup, 2), (&crafted, 3)] {
            let found = copies(&keep, &pool, game, source).await.unwrap();
            assert_eq!(found.copies.len(), 1);
            assert_eq!(found.copies[0].id, id(own));
            assert_eq!(found.elsewhere.len(), 2);
            assert!(found.elsewhere.iter().all(|c| c.id != id(own)));
            // Nor is what was chosen for the other one ticked for it.
            assert_eq!(found.share.notes, own == 1);
            let going = to_go(&keep, source).unwrap();
            assert_eq!((going.own.len(), going.elsewhere), (1, found.elsewhere));
        }

        // The other file's character goes, and only its own copy is to go with it.
        let failing = "CREATE TRIGGER stop BEFORE DELETE ON characters
                       BEGIN SELECT RAISE(ABORT, 'stopped'); END";
        sqlx::query(failing).execute(&pool).await.unwrap();
        let heard = server.heard();
        // Nothing is deleted, so all of it is as before.
        let before = keep.known().unwrap();
        let also = [CopyId {
            hub: mine.clone(),
            id: id(3),
        }];
        let failed = delete_here(&keep, &pool, &backup, &also).await.unwrap_err();
        assert!(failed.message.contains("stopped"));
        assert_eq!(keep.known().unwrap(), before);
        // What was to go before stays so.
        set_state(&keep, 1, Is::Marked);
        assert!(delete_here(&keep, &pool, &backup, &also).await.is_err());
        assert_eq!(states(), [Is::Wanted, Is::Marked, Is::Wanted]);
        set_state(&keep, 1, Is::Wanted);
        sqlx::query("DROP TRIGGER stop")
            .execute(&pool)
            .await
            .unwrap();
        let done = delete_here(&keep, &pool, &backup, &also).await.unwrap();
        let ids: Vec<_> = done.copies.into_iter().map(|c| c.id).collect();
        assert_eq!(ids, [id(2), id(3)]);
        assert_eq!(states(), [Is::Wanted, Is::Marked, Is::Marked]);
        assert!(server.heard() == heard);
        // Whatever the hub says to it, there is no way back once it was asked.
        // Only what this deletion was about is asked for.
        set_state(&keep, 0, Is::Marked);
        let done = [2, 3].map(|n| CopyId {
            hub: mine.clone(),
            id: id(n),
        });
        let left = retry(&keep, Some(&done)).await.unwrap();
        set_state(&keep, 0, Is::Wanted);
        assert!(server.heard() != heard);
        let known = keep.known().unwrap();
        assert_eq!(known.copies[0], copy(1, from("a")));
        assert!(known.copies[1..].iter().all(|c| c.state == Is::Deleting));
        assert_eq!(left.len(), known.copies.len() - 1);

        // Another one's copy only becomes this one's when the player says so.
        keep.change(set).unwrap();
        for (hub, n) in [("x", 1), (&*mine, 2), (&*mine, 7)] {
            assert!(adopt(&keep, &backup, hub, &id(n)).is_err());
        }
        adopt(&keep, &backup, &mine, &id(1)).unwrap();
        let found = copies(&keep, &pool, game, &from("a")).await.unwrap();
        assert!(found.copies.is_empty() && found.elsewhere.len() == 3);
        let known = keep.known().unwrap();
        assert_eq!(known.copies[0].source, Some(backup.clone()));
        // With what was chosen for it.
        assert_eq!(known.share(&backup), Some(notes));
    }

    /// One hub can have two copies of a character. The player clicks on one of them.
    #[tokio::test]
    async fn only_the_copy_that_was_shown_is_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().join("hub"));
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, metatype) = (Edition::SR5, Metatype::Elf);
        create_character_db(&pool, "a", "c1", &edition, "Testa", &metatype, None)
            .await
            .unwrap();
        // It refuses all, and one can hear what for.
        let server = hub("a1").await;
        let mine = go(&keep, &server.address, server.trust()).await.id;
        let copy = |n: &str, shared| Copy {
            hub: mine.clone(),
            id: n.repeat(64),
            source: Some(from("a")),
            name: "Testa".to_string(),
            state: Is::Wanted,
            revision: 1,
            print: Some("old".to_string()),
            uploaded: Some(1),
            shared,
        };
        let both = [copy("1", true), copy("2", false)];
        keep.change(|k| k.copies = both.to_vec()).unwrap();
        let (game, choice) = (Data::Same(None), Share::default());
        let made = snapshot::make(&pool, game, "a", choice).await.unwrap();
        let to = |id: Option<&str>, shared| Target {
            hub: mine.clone(),
            id: id.map(|id| id.repeat(64)),
            shared,
        };
        let send = async |to: Target| {
            let source = from("a");
            upload(&keep, &pool, game, &to, &source, choice, &made.print).await
        };
        let heard = server.heard();
        // One that is gone, and a new one although there are some.
        for to in [to(Some("3"), false), to(None, false)] {
            assert!(send(to).await.is_err());
        }
        assert_eq!(keep.known().unwrap().copies, both);
        assert!(server.heard() == heard);
        assert!(send(to(Some("2"), false)).await.is_err());
        let known = keep.known().unwrap();
        assert_eq!(known.copies[0], both[0]);
        assert!(known.copies[1].print.is_none());
        let heard = String::from_utf8_lossy(&server.heard()).into_owned();
        assert!(heard.contains(&format!("PUT /v1/characters/{}", "2".repeat(64))));
        assert!(!heard.contains(&format!("PUT /v1/characters/{}", "1".repeat(64))));
    }

    /// What was to go before is asked for again, and a hub that doesn't know the key only once.
    #[tokio::test]
    async fn pending_copies_go_along_and_no_key_is_said_once() {
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().join("hub"));
        let pool = setup_test_db().await;
        create_campaign_db(&pool, "c1", "Campaign", "SR5")
            .await
            .unwrap();
        let (edition, metatype) = (Edition::SR5, Metatype::Elf);
        create_character_db(&pool, "a", "c1", &edition, "Testa", &metatype, None)
            .await
            .unwrap();
        let server = hub("a1").await;
        let mine = go(&keep, &server.address, server.trust()).await.id;
        let copy = |n: &str| Copy {
            hub: mine.clone(),
            id: n.repeat(64),
            source: Some(from("a")),
            name: "Testa".to_string(),
            state: Is::Deleting,
            revision: 1,
            print: None,
            uploaded: None,
            shared: false,
        };
        keep.change(|k| k.copies = vec![copy("1"), copy("2")])
            .unwrap();
        let done = delete_here(&keep, &pool, &from("a"), &[]).await.unwrap();
        assert_eq!(done.copies.len(), 2);
        let refusing = Fake::new(&answer("401 No", "", r#"{"code": "no_key"}"#)).await;
        keep.change(|k| {
            k.hubs[0].address.clone_from(&refusing.address);
            k.hubs[0].trust = refusing.trust();
        })
        .unwrap();
        let left = retry(&keep, None).await.unwrap();
        assert!(left.len() == 2 && left.iter().all(|l| l.why.is_some()));
        let heard = String::from_utf8_lossy(&refusing.heard()).into_owned();
        assert_eq!(heard.matches("DELETE ").count(), 1);
    }

    fn set_state(keep: &Keep, at: usize, state: Is) {
        keep.change(|k| k.copies[at].state = state).unwrap();
    }

    async fn go_as(member: &str, keep: &Keep) -> ShownHub {
        let fake = hub(member).await;
        go(keep, &fake.address, fake.trust()).await
    }
}
