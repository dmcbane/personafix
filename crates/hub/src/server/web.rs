//! The requests, and who may make them.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{FromRequestParts, Path, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde::de::DeserializeOwned;
use tokio::time::timeout;

use super::Hub;
use super::limits::neighborhood;
use super::places::{Guest, LargePlace, STILL};
use super::store::{Caller, Refused};
use crate::protocol::{
    Character, Code, Invitation, Invite, Invited, Join, Joined, Listed, MOST_BODY, MOST_BYTES, Me,
    Member, OpenInvitation, Problem, Put, Sharing, Upload, is_character_id, is_name,
};
use crate::token::Token;

/// Of requests that aren't characters.
const SMALL: usize = 4 << 10;
/// For a small body as a whole.
const SHORT: Duration = Duration::from_secs(10);
/// From here on only a few are in memory at the same time.
const LARGE: usize = 256 << 10;

/// Where a request comes from.
#[derive(Clone, Copy)]
pub struct Origin(pub IpAddr);

type Done<T> = Result<Json<T>, Refused>;
type Shared = State<Arc<Hub>>;

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        let code = match self {
            Refused::Code(code) => code,
            Refused::Broken(why) => {
                eprintln!("A request failed: {why}");
                Code::Failed
            }
        };
        let status = match code {
            Code::Odd => StatusCode::BAD_REQUEST,
            Code::NoKey | Code::NoMember => StatusCode::UNAUTHORIZED,
            Code::NoInvitation | Code::NotYours | Code::OnlyGameMaster => StatusCode::FORBIDDEN,
            Code::NotThere => StatusCode::NOT_FOUND,
            Code::Deleted => StatusCode::GONE,
            Code::TooOften => StatusCode::TOO_MANY_REQUESTS,
            Code::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Code::Older
            | Code::SharedChanged
            | Code::TooManyCharacters
            | Code::TooManyMembers
            | Code::TooManyInvitations => StatusCode::CONFLICT,
            Code::Failed | Code::Unknown => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(Problem { code })).into_response()
    }
}

/// Behind a proxy all come from this computer. The proxy adds the real one at the end. None: it
/// doesn't.
fn origin(hub: &Hub, parts: &Parts) -> Option<IpAddr> {
    let real = match hub.behind_proxy {
        true => {
            let mut all = parts.headers.get_all("x-forwarded-for").iter();
            let last = all.next_back()?.to_str().ok()?.rsplit(',').next()?.trim();
            last.parse().ok()?
        }
        false => {
            let peer = parts.extensions.get::<Origin>();
            peer.map_or(IpAddr::from([0, 0, 0, 0]), |p| p.0)
        }
    };
    Some(neighborhood(real))
}

async fn caller(hub: &Hub, parts: &Parts) -> Result<Caller, Refused> {
    let key = parts.headers.get(header::AUTHORIZATION);
    let key = key.and_then(|k| k.to_str().ok()?.strip_prefix("Bearer "));
    let key = key.and_then(Token::read).ok_or(Code::NoKey)?;
    hub.store.caller(&key).await
}

/// What `guard` has found out.
#[derive(Clone)]
struct Known(Result<Caller, Code>);

/// Before anything else is looked at. Those with a valid key are counted by it, so that nobody else
/// can use up what they have.
async fn guard(State(hub): Shared, mut request: Request, next: Next) -> Response {
    let mut answer = match admit(&hub, request).await {
        Ok((admitted, from)) => {
            request = admitted;
            let answer = next.run(request).await;
            if answer.extensions().get::<Wrong>().is_some() {
                hub.limits.wrong.count(from);
            }
            answer
        }
        Err(refused) => refused.into_response(),
    };
    let headers = answer.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let plain = HeaderValue::from_static("nosniff");
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, plain);
    answer
}

async fn admit(hub: &Hub, request: Request) -> Result<(Request, IpAddr), Refused> {
    let (mut parts, body) = request.into_parts();
    let from = origin(hub, &parts).ok_or_else(|| {
        Refused::Broken(
            "the web server in front of the hub doesn't say from where requests come. It has to \
             set the header X-Forwarded-For, see docs/hub.md"
                .to_string(),
        )
    })?;
    let guest = parts.extensions.get::<Arc<Guest>>();
    let limits = &hub.limits;
    let known = match caller(hub, &parts).await {
        Ok(caller) => {
            let room = guest.is_none_or(|g| g.is_known(&caller.key));
            if !limits.keys.count(caller.key.clone()) || !room {
                return Err(Code::TooOften.into());
            }
            Ok(caller)
        }
        Err(Refused::Code(code)) => {
            if hub.behind_proxy
                && let Some(guest) = guest
            {
                guest.comes_from(from);
            }
            if !limits.addresses.count(from) || !limits.wrong.open(&from) {
                return Err(Code::TooOften.into());
            }
            Err(code)
        }
        Err(broken) => return Err(broken),
    };
    parts.extensions.insert(Known(known));
    Ok((Request::from_parts(parts, body), from))
}

/// On answers to a wrong key or code.
#[derive(Clone, Copy)]
struct Wrong;

pub struct Guess(Refused);

impl IntoResponse for Guess {
    fn into_response(self) -> Response {
        let wrong = matches!(self.0, Refused::Code(Code::NoKey | Code::NoInvitation));
        let mut answer = self.0.into_response();
        if wrong {
            answer.extensions_mut().insert(Wrong);
        }
        answer
    }
}

impl FromRequestParts<Arc<Hub>> for Caller {
    type Rejection = Guess;

    async fn from_request_parts(parts: &mut Parts, _: &Arc<Hub>) -> Result<Self, Guess> {
        let known = parts.extensions.get::<Known>().cloned();
        let known = known.map_or(Err(Code::NoKey), |k| k.0);
        known.map_err(|code| Guess(code.into()))
    }
}

struct GameMaster(Caller);

impl FromRequestParts<Arc<Hub>> for GameMaster {
    type Rejection = Guess;

    async fn from_request_parts(parts: &mut Parts, hub: &Arc<Hub>) -> Result<Self, Guess> {
        let caller = Caller::from_request_parts(parts, hub).await?;
        match caller.me.game_master {
            true => Ok(GameMaster(caller)),
            false => Err(Guess(Code::OnlyGameMaster.into())),
        }
    }
}

/// Read only once the one who asks is known.
async fn read<T: DeserializeOwned>(mut body: Body, most: usize) -> Result<T, Refused> {
    let mut all = vec![];
    while let Some(frame) = timeout(STILL, body.frame()).await.map_err(|_| Code::Odd)? {
        // Broken off.
        let frame = frame.map_err(|_| Code::Odd)?;
        if let Ok(data) = frame.into_data() {
            if all.len() + data.len() > most {
                return Err(Code::TooLarge.into());
            }
            all.extend_from_slice(&data);
        }
    }
    serde_json::from_slice(&all).map_err(|_| Code::Odd.into())
}

async fn read_small<T: DeserializeOwned>(body: Body) -> Result<T, Refused> {
    let read = timeout(SHORT, read(body, SMALL)).await;
    read.map_err(|_| Code::Odd)?
}

/// A change goes on to its end when the one who asked for it breaks off, as deleted things have to
/// be cleaned away after it.
async fn finish<T: Send + 'static>(
    work: impl Future<Output = Result<T, Refused>> + Send + 'static,
) -> Result<T, Refused> {
    let done = tokio::spawn(work).await;
    done.map_err(|e| Refused::Broken(e.to_string()))?
}

/// An answer that keeps its place until it is sent.
struct Sent {
    text: Vec<u8>,
    _place: LargePlace,
}

impl AsRef<[u8]> for Sent {
    fn as_ref(&self) -> &[u8] {
        &self.text
    }
}

async fn join(State(hub): Shared, body: Body) -> Result<Json<Joined>, Guess> {
    let join: Join = read_small(body).await.map_err(Guess)?;
    let code = Token::read(&join.code).ok_or(Guess(Code::NoInvitation.into()))?;
    if !is_name(&join.name) {
        return Err(Guess(Code::Odd.into()));
    }
    let joined = finish(async move { hub.store.join(&code, &join.name).await }).await;
    let (key, me) = joined.map_err(Guess)?;
    Ok(Json(Joined {
        key: key.reveal(),
        me,
    }))
}

async fn me(caller: Caller) -> Json<Me> {
    Json(caller.me)
}

async fn leave(State(hub): Shared, caller: Caller) -> Done<()> {
    let left = finish(async move { hub.store.leave(&caller).await });
    Ok(Json(left.await?))
}

async fn members(_: GameMaster, State(hub): Shared) -> Done<Vec<Member>> {
    Ok(Json(hub.store.members().await?))
}

async fn remove(gm: GameMaster, State(hub): Shared, Path(id): Path<String>) -> Done<()> {
    let removed = finish(async move { hub.store.remove_member(&gm.0, &id).await });
    Ok(Json(removed.await?))
}

async fn revoke(gm: GameMaster, State(hub): Shared, Path(id): Path<String>) -> Done<()> {
    Ok(Json(hub.store.revoke(&gm.0, &id).await?))
}

async fn invitations(_: GameMaster, State(hub): Shared) -> Done<Vec<OpenInvitation>> {
    Ok(Json(hub.store.invitations().await?))
}

async fn invite(gm: GameMaster, State(hub): Shared, body: Body) -> Done<Invited> {
    let wanted: Invite = read_small(body).await?;
    let (code, open) = hub.store.invite(&gm.0, wanted.member.as_deref()).await?;
    let invitation = Invitation {
        address: hub.address.clone(),
        trust: hub.trust.clone(),
        code,
    };
    Ok(Json(Invited {
        invitation: invitation.reveal(),
        open,
    }))
}

async fn take_back(gm: GameMaster, State(hub): Shared, Path(id): Path<String>) -> Done<()> {
    Ok(Json(hub.store.take_back(&gm.0, &id).await?))
}

fn check(new: &Upload) -> Result<(), Refused> {
    if new.content.len() > MOST_BYTES {
        return Err(Code::TooLarge.into());
    }
    let edition = new.edition.chars().all(|c| c.is_ascii_alphanumeric());
    match is_name(&new.name) && edition && (1..=10).contains(&new.edition.len()) {
        true => Ok(()),
        false => Err(Code::Odd.into()),
    }
}

fn check_id(id: &str) -> Result<(), Refused> {
    match is_character_id(id) {
        true => Ok(()),
        false => Err(Code::Odd.into()),
    }
}

async fn list(State(hub): Shared, caller: Caller) -> Done<Vec<Listed>> {
    Ok(Json(hub.store.characters(&caller.me).await?))
}

async fn open(
    State(hub): Shared,
    caller: Caller,
    Path(id): Path<String>,
) -> Result<Response, Refused> {
    if hub.store.bytes(&caller.me, &id).await? <= LARGE as i64 {
        return Ok(Json(hub.store.character(&caller, &id).await?).into_response());
    }
    let place = hub.large.take(&caller.key).await.ok_or(Code::TooOften)?;
    let character: Character = hub.store.character(&caller, &id).await?;
    let text = serde_json::to_vec(&character).map_err(|e| Refused::Broken(e.to_string()))?;
    let sent = Bytes::from_owner(Sent {
        text,
        _place: place,
    });
    Ok(([(header::CONTENT_TYPE, "application/json")], sent).into_response())
}

async fn save(
    State(hub): Shared,
    caller: Caller,
    Path(id): Path<String>,
    body: Body,
) -> Done<Listed> {
    check_id(&id)?;
    let small = body.size_hint().upper().is_some_and(|n| n <= LARGE as u64);
    let place = match small {
        true => None,
        false => Some(hub.large.take(&caller.key).await.ok_or(Code::TooOften)?),
    };
    let new: Put = read(body, MOST_BODY).await?;
    check(&new.upload)?;
    let done = finish(async move {
        let _place = place;
        hub.store.put(&caller, &id, new).await
    });
    Ok(Json(done.await?))
}

async fn erase(State(hub): Shared, caller: Caller, Path(id): Path<String>) -> Done<()> {
    check_id(&id)?;
    let done = finish(async move { hub.store.delete(&caller, &id).await });
    Ok(Json(done.await?))
}

async fn share(
    State(hub): Shared,
    caller: Caller,
    Path(id): Path<String>,
    body: Body,
) -> Done<Listed> {
    let new: Sharing = read_small(body).await?;
    Ok(Json(hub.store.share(&caller, &id, new).await?))
}

async fn nothing() -> Refused {
    Code::Odd.into()
}

pub fn router(hub: Arc<Hub>) -> Router {
    let v1 = Router::new()
        .route("/join", post(join))
        .route("/me", get(me).delete(leave))
        .route("/members", get(members))
        .route("/members/{id}", delete(remove))
        .route("/keys/{id}", delete(revoke))
        .route("/invitations", get(invitations).post(invite))
        .route("/invitations/{id}", delete(take_back))
        .route("/characters", get(list))
        .route("/characters/{id}", get(open).put(save).delete(erase))
        .route("/characters/{id}/shared", put(share));
    Router::new()
        .nest("/v1", v1)
        .fallback(nothing)
        .method_not_allowed_fallback(nothing)
        .layer(middleware::from_fn_with_state(hub.clone(), guard))
        .with_state(hub)
}
