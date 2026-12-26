//! Requests to a hub: one connection for each. It follows no redirects, uses no proxy, and sends
//! nothing before it knows that it speaks with the right server.

use std::sync::Arc;
use std::time::Duration;

use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Bytes;
use hyper::client::conn::http1;
use hyper::{Method, Request, header};
use hyper_util::rt::TokioIo;
use personafix_core::model::said::Said;
use personafix_core::say;
use personafix_hub::protocol::{Code, Problem, Trust, split_address};
use personafix_hub::token::Token;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use super::keep::no_member;
use crate::error::AppError;

const CONNECT: Duration = Duration::from_secs(10);
/// For lists and the like, and for a whole character over a slow line.
const SHORT: Duration = Duration::from_secs(30);
const LONG: Duration = Duration::from_secs(300);
/// Of an answer that isn't a character.
const SMALL: usize = 4 << 20;

/// Where a hub is, and how the app knows it.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub address: &'a str,
    pub trust: &'a Trust,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The hub may still have done what it was asked for, and only the answer is missing.
    Away,
    /// Another server than the one the player was invited to, or a certificate nobody vouches for.
    /// Nothing was sent.
    Stranger {
        pinned: bool,
    },
    Refused(Code),
    /// The answer can't be understood.
    Odd,
}

/// An error with a kind of its own, for the screens to tell apart.
pub fn error(kind: &str, said: Said) -> AppError {
    AppError {
        kind: kind.to_string(),
        message: said.to_string(),
        said: Some(Box::new(said)),
    }
}

impl From<Failure> for AppError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Away => error(
                "hub_away",
                say!("The hub can't be reached. Is its server running, and are you online?"),
            ),
            Failure::Stranger { pinned: true } => error(
                "hub_stranger",
                say!(
                    "This isn't the server you were invited to, so nothing was sent. If the game \
                     master has set it up anew, ask for a new invitation"
                ),
            ),
            Failure::Stranger { pinned: false } => error(
                "hub_stranger",
                say!(
                    "The hub's certificate isn't valid for its address, or this computer doesn't \
                     trust it. Nothing was sent"
                ),
            ),
            Failure::Odd => error(
                "hub_odd",
                say!("The answer of the hub can't be read. Its server or this app may be too old"),
            ),
            Failure::Refused(Code::NoKey) => error(
                "hub_no_key",
                say!(
                    "The hub doesn't know this computer any more. Ask the game master for a new \
                     invitation"
                ),
            ),
            Failure::Refused(Code::NoMember) => error("hub_no_member", no_member()),
            Failure::Refused(Code::Deleted) => error(
                "hub_deleted",
                say!(
                    "This copy was deleted from another computer. Send the character again if the \
                     hub is to have it"
                ),
            ),
            Failure::Refused(code @ Code::SharedChanged) => {
                error("hub_shared_changed", refusal(code))
            }
            Failure::Refused(Code::NotThere) => {
                error("hub_not_there", say!("This isn't on the hub any more"))
            }
            Failure::Refused(code) => error("hub_refused", refusal(code)),
        }
    }
}

fn refusal(code: Code) -> Said {
    match code {
        Code::NoInvitation => {
            say!("This invitation was used already, taken back, or is too old. Ask for a new one")
        }
        // Only answered to an upload, which says more.
        Code::SharedChanged => say!("Who can read this copy has changed. Look at it again"),
        Code::Older => say!("Something newer was done with this copy in the meantime. Try again"),
        Code::NotYours => say!("Only its player can change this character on the hub"),
        Code::OnlyGameMaster => say!("Only the game master can do this"),
        Code::TooOften => say!("That was too often for the hub. Wait a few minutes"),
        Code::TooLarge => {
            say!("The character is too large for the hub. A smaller portrait may help")
        }
        Code::TooManyCharacters => {
            say!("You have no more room on this hub. Delete a character there first")
        }
        Code::TooManyMembers => say!("This hub has no room for another member"),
        Code::TooManyInvitations => {
            say!("There are too many open invitations. Take some of them back first")
        }
        Code::Failed => say!("The hub couldn't do it. Its server's window says why"),
        Code::NoKey
        | Code::NoMember
        | Code::Deleted
        | Code::NotThere
        | Code::Odd
        | Code::Unknown => {
            say!("The hub didn't understand this app. One of them may be too old")
        }
    }
}

// -- The certificate --

/// Knows one certificate by its print, whatever it says about names and dates. That the server has
/// the key for it is checked as always.
#[derive(Debug)]
struct Pinned {
    print: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let print = Sha256::digest(certificate);
        let print: String = print.iter().map(|b| format!("{b:02x}")).collect();
        match print.eq_ignore_ascii_case(&self.print) {
            true => Ok(ServerCertVerified::assertion()),
            false => Err(CertificateError::ApplicationVerificationFailure.into()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let all = &self.provider.signature_verification_algorithms;
        verify_tls12_signature(message, certificate, signed, all)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let all = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, certificate, signed, all)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        let all = &self.provider.signature_verification_algorithms;
        all.supported_schemes()
    }
}

/// Those that this computer trusts.
fn own_roots() -> RootCertStore {
    let mut roots = RootCertStore::empty();
    // Some can always be too odd to read. Without any, no server is trusted, and the player is
    // told so.
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    roots
}

fn config(trust: &Trust, roots: impl FnOnce() -> RootCertStore) -> Result<ClientConfig, Failure> {
    #[expect(
        deprecated,
        reason = "it builds everywhere without other tools; the other one needs a C toolchain"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier: Arc<dyn ServerCertVerifier> = match trust {
        Trust::Certificate(print) => Arc::new(Pinned {
            print: print.clone(),
            provider: provider.clone(),
        }),
        Trust::Roots => {
            let roots = roots();
            let made = WebPkiServerVerifier::builder_with_provider(roots.into(), provider.clone());
            made.build()
                .map_err(|_| Failure::Stranger { pinned: false })?
        }
    };
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| Failure::Odd)?;
    let config = config
        .dangerous()
        .with_custom_certificate_verifier(verifier);
    Ok(config.with_no_client_auth())
}

/// Whether the server showed a certificate that isn't the right one, or not its own.
fn is_stranger(e: &std::io::Error) -> bool {
    let inner = e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>());
    matches!(inner, Some(rustls::Error::InvalidCertificate(_)))
}

// -- Requests --

pub struct Ask<'a> {
    method: Method,
    /// Below `/v1`.
    path: &'a str,
    body: Bytes,
    within: Duration,
    /// Bytes of the answer.
    most: usize,
}

impl<'a> Ask<'a> {
    pub fn new(method: Method, path: &'a str) -> Self {
        Ask {
            method,
            path,
            body: Bytes::new(),
            within: SHORT,
            most: SMALL,
        }
    }

    pub fn with(self, body: &impl Serialize) -> Result<Self, Failure> {
        let body = serde_json::to_vec(body).map_err(|_| Failure::Odd)?;
        Ok(Ask {
            body: body.into(),
            ..self
        })
    }

    /// Something of a character's size goes one way or the other.
    pub fn large(self) -> Self {
        Ask {
            within: LONG,
            most: personafix_hub::protocol::MOST_BODY,
            ..self
        }
    }
}

pub async fn ask<T: DeserializeOwned>(
    place: Place<'_>,
    key: Option<&Token>,
    ask: Ask<'_>,
) -> Result<T, Failure> {
    ask_with(place, key, ask, own_roots).await
}

async fn ask_with<T: DeserializeOwned>(
    place: Place<'_>,
    key: Option<&Token>,
    ask: Ask<'_>,
    roots: impl FnOnce() -> RootCertStore + Send + 'static,
) -> Result<T, Failure> {
    let (host, port) = split_address(place.address).ok_or(Failure::Odd)?;
    let name = ServerName::try_from(host.clone()).map_err(|_| Failure::Odd)?;
    let trust = place.trust.clone();
    // Reading the computer's own certificates takes a moment.
    let config = tokio::task::spawn_blocking(move || config(&trust, roots)).await;
    let config = config.map_err(|_| Failure::Odd)??;

    let connect = async {
        let stream = TcpStream::connect((host.as_str(), port)).await?;
        let connector = TlsConnector::from(Arc::new(config));
        connector.connect(name, stream).await
    };
    let stream = tokio::time::timeout(CONNECT, connect).await;
    let stream = stream
        .map_err(|_| Failure::Away)?
        .map_err(|e| match is_stranger(&e) {
            true => Failure::Stranger {
                pinned: *place.trust != Trust::Roots,
            },
            false => Failure::Away,
        })?;

    let request = Request::builder()
        .method(ask.method)
        .uri(format!("/v1{}", ask.path))
        .header(header::HOST, place.address)
        .header(header::CONTENT_TYPE, "application/json");
    let request = match key {
        Some(key) => {
            let value = format!("Bearer {}", key.reveal());
            let value = header::HeaderValue::try_from(value);
            let mut value = value.map_err(|_| Failure::Odd)?;
            value.set_sensitive(true);
            request.header(header::AUTHORIZATION, value)
        }
        None => request,
    };
    let request = request.body(Full::new(ask.body));
    let request = request.map_err(|_| Failure::Odd)?;

    let speak = async {
        let handshake = http1::handshake(TokioIo::new(stream)).await;
        let (mut sender, connection) = handshake.map_err(|_| Failure::Away)?;
        let answer = async {
            let answer = sender
                .send_request(request)
                .await
                .map_err(|_| Failure::Away)?;
            let status = answer.status();
            let body = Limited::new(answer.into_body(), ask.most).collect().await;
            let body = body.map_err(|e| match e.is::<LengthLimitError>() {
                true => Failure::Odd,
                false => Failure::Away,
            })?;
            Ok((status, body.to_bytes()))
        };
        tokio::pin!(answer);
        // The connection has to be moved along while the answer is waited for.
        tokio::select! {
            done = &mut answer => done,
            _ = connection => answer.await,
        }
    };
    let (status, body) = tokio::time::timeout(ask.within, speak)
        .await
        .map_err(|_| Failure::Away)??;
    match status.is_success() {
        true => serde_json::from_slice(&body).map_err(|_| Failure::Odd),
        false => {
            let problem: Result<Problem, _> = serde_json::from_slice(&body);
            Err(problem.map_or(Failure::Odd, |p| Failure::Refused(p.code)))
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use rustls::server::{ClientHello, ResolvesServerCert};
    use rustls::sign::CertifiedKey;
    use rustls::{ServerConfig, SupportedProtocolVersion};
    use serde_json::{Value, json};
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    /// A server that writes down what it is sent and always answers the same.
    pub struct Fake {
        pub address: String,
        print: String,
        certificate: CertificateDer<'static>,
        heard: Arc<Mutex<Vec<u8>>>,
    }

    #[derive(Debug)]
    struct Always(Arc<CertifiedKey>);

    impl ResolvesServerCert for Always {
        fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    impl Fake {
        /// `stolen`: it shows a certificate that it doesn't have the key for.
        async fn made(
            answer: &str,
            stolen: bool,
            version: &'static SupportedProtocolVersion,
        ) -> Self {
            Fake::named("127.0.0.1", answer, stolen, version).await
        }

        async fn named(
            name: &str,
            answer: &str,
            stolen: bool,
            version: &'static SupportedProtocolVersion,
        ) -> Self {
            let made = || rcgen::generate_simple_self_signed([name.to_string()]).unwrap();
            let (shown, other) = (made(), made());
            let key = if stolen { &other } else { &shown };
            #[expect(deprecated, reason = "as above")]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let der = rustls::pki_types::PrivateKeyDer::try_from(key.signing_key.serialize_der());
            let key = provider.key_provider.load_private_key(der.unwrap());
            let certified = CertifiedKey::new(vec![shown.cert.der().clone()], key.unwrap());
            let config = ServerConfig::builder_with_provider(provider)
                .with_protocol_versions(&[version])
                .unwrap()
                .with_no_client_auth()
                .with_cert_resolver(Arc::new(Always(Arc::new(certified))));
            let print = Sha256::digest(shown.cert.der());
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let fake = Fake {
                address: listener.local_addr().unwrap().to_string(),
                print: print.iter().map(|b| format!("{b:02x}")).collect(),
                certificate: shown.cert.der().clone(),
                heard: Arc::default(),
            };
            let (heard, answer) = (fake.heard.clone(), answer.to_string());
            let acceptor = TlsAcceptor::from(Arc::new(config));
            tokio::spawn(async move {
                loop {
                    let (stream, _) = listener.accept().await.unwrap();
                    let Ok(mut stream) = acceptor.accept(stream).await else {
                        continue;
                    };
                    let mut request = vec![];
                    let mut some = vec![0; 1 << 16];
                    while !whole(&request) {
                        match stream.read(&mut some).await {
                            Ok(n) if n > 0 => request.extend(&some[..n]),
                            _ => break,
                        }
                    }
                    heard.lock().unwrap().extend(&request);
                    // The other side can have hung up.
                    let _ = stream.write_all(answer.as_bytes()).await;
                    let _ = stream.shutdown().await;
                }
            });
            fake
        }

        pub async fn new(answer: &str) -> Self {
            Fake::made(answer, false, &rustls::version::TLS13).await
        }

        pub fn trust(&self) -> Trust {
            Trust::Certificate(self.print.clone())
        }

        pub fn heard(&self) -> Vec<u8> {
            self.heard.lock().unwrap().clone()
        }
    }

    fn whole(request: &[u8]) -> bool {
        let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
            return false;
        };
        let head = String::from_utf8_lossy(&request[..end]).to_lowercase();
        let mut lines = head.lines();
        let length = lines.find_map(|l| l.strip_prefix("content-length: "));
        let length = length.map_or(0, |l| l.parse::<usize>().unwrap());
        request.len() >= end + 4 + length
    }

    pub fn answer(status: &str, headers: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\n{headers}\r\n{body}")
    }

    async fn put(address: &str, trust: &Trust, key: &Token) -> Result<Value, Failure> {
        let asked = Ask::new(Method::PUT, "/me").with(&json!({"private": 1}))?;
        ask(Place { address, trust }, Some(key), asked).await
    }

    #[tokio::test]
    async fn only_the_server_from_the_invitation_is_told_anything() {
        let key = Token::new().unwrap();
        let pinned = Failure::Stranger { pinned: true };
        let yes = answer("200 OK", "", "[1]");
        for version in [&rustls::version::TLS12, &rustls::version::TLS13] {
            let right = Fake::made(&yes, false, version).await;
            let trust = right.trust();
            let answer = put(&right.address, &trust, &key).await;
            assert_eq!(answer, Ok(json!([1])));
            let heard = String::from_utf8(right.heard()).unwrap();
            assert!(heard.starts_with("PUT /v1/me HTTP/1.1\r\n") && heard.contains("private"));
            assert!(heard.contains(&key.reveal()));

            // Another certificate.
            let other = Fake::made(&yes, false, version).await;
            assert_eq!(put(&other.address, &trust, &key).await, Err(pinned));
            // The right certificate, which everybody can see, without its key.
            let thief = Fake::made(&yes, true, version).await;
            let refused = put(&thief.address, &thief.trust(), &key).await;
            assert_eq!(refused, Err(pinned));
            // One that no computer trusts.
            let refused = put(&other.address, &Trust::Roots, &key).await;
            assert_eq!(refused, Err(Failure::Stranger { pinned: false }));
            assert!(other.heard().is_empty() && thief.heard().is_empty());
        }
    }

    #[tokio::test]
    async fn a_trusted_certificate_counts_for_its_own_name_only() {
        let yes = answer("200 OK", "", "[1]");
        for (name, right) in [("127.0.0.1", true), ("example.org", false)] {
            let fake = Fake::named(name, &yes, false, &rustls::version::TLS13).await;
            let mut roots = RootCertStore::empty();
            roots.add(fake.certificate.clone()).unwrap();
            let place = Place {
                address: &fake.address,
                trust: &Trust::Roots,
            };
            let asked = Ask::new(Method::GET, "/me");
            let answer = ask_with::<Value>(place, None, asked, || roots).await;
            match right {
                true => assert_eq!(answer, Ok(json!([1]))),
                false => assert_eq!(answer, Err(Failure::Stranger { pinned: false })),
            }
            assert_eq!(fake.heard().is_empty(), !right);
        }
    }

    #[tokio::test]
    async fn odd_answers_are_refused() {
        let key = Token::new().unwrap();
        let elsewhere = Fake::new(&answer("200 OK", "", "[1]")).await;
        let to = format!("location: https://{}/v1/me\r\n", elsewhere.address);
        let long = "HTTP/1.1 200 OK\r\ncontent-length: 99999999999\r\n\r\n[1]";
        let endless = format!("HTTP/1.1 200 OK\r\n\r\n[{}]", " ".repeat(SMALL));
        let many = format!("HTTP/1.1 200 OK\r\n{}\r\n[1]", "a: b\r\n".repeat(10_000));
        for (answer, expected) in [
            (answer("302 Found", &to, ""), Failure::Odd),
            (answer("307 Again", &to, ""), Failure::Odd),
            (answer("200 OK", "", "<html>"), Failure::Odd),
            (answer("500 No", "", "<html>"), Failure::Odd),
            (long.to_string(), Failure::Away),
            (endless, Failure::Odd),
            (many, Failure::Away),
            (String::new(), Failure::Away),
            (
                answer("404 No", "", r#"{"code": "not_there"}"#),
                Failure::Refused(Code::NotThere),
            ),
            (
                answer("400 No", "", r#"{"code": "from_the_future"}"#),
                Failure::Refused(Code::Unknown),
            ),
        ] {
            let fake = Fake::new(&answer).await;
            let failure = put(&fake.address, &fake.trust(), &key).await;
            assert_eq!(failure, Err(expected), "{answer:.80}");
        }
        assert!(elsewhere.heard().is_empty());

        // Nobody there.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        drop(listener);
        let failure = put(&address, &elsewhere.trust(), &key).await.unwrap_err();
        assert_eq!(failure, Failure::Away);
        assert_eq!(AppError::from(failure).kind, "hub_away");
    }

    #[tokio::test]
    async fn a_silent_server_does_not_hold_up_the_app() {
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = silent.local_addr().unwrap().to_string();
        let trust = Trust::Certificate("ab".repeat(32));
        let started = std::time::Instant::now();
        let failure = put(&address, &trust, &Token::new().unwrap()).await;
        assert_eq!(failure, Err(Failure::Away));
        assert!(started.elapsed() < CONNECT + Duration::from_secs(5));
    }
}
