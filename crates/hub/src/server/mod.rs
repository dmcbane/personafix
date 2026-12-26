//! The server.

mod limits;
mod places;
mod private;
mod store;
mod tls;
mod web;

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Extension;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use crate::protocol::{Invitation, Trust, canonical, split_address};
use limits::{Limits, neighborhood};
use places::{Large, Line, Places};
pub use private::is_outside;
pub use store::DAYS;
use store::{Refused, Store};
use tls::Tls;
use web::Origin;

pub const PORT: u16 = 8645;
const HANDSHAKE: Duration = Duration::from_secs(10);
/// For a whole request with its answer, also over a slow line.
const REQUEST: Duration = Duration::from_secs(300);

pub(crate) struct Hub {
    store: Store,
    limits: Limits,
    large: Large,
    /// What invitations say.
    address: String,
    trust: Trust,
    behind_proxy: bool,
}

/// How the server is reached.
#[derive(Debug, Clone, Default)]
pub enum Certificate {
    #[default]
    Own,
    Files {
        certificate: PathBuf,
        key: PathBuf,
    },
    /// A proxy on this computer has it.
    Proxy,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub folder: PathBuf,
    pub listen: SocketAddr,
    /// Host, with or without a port. None: as the last time.
    pub public: Option<String>,
    pub certificate: Certificate,
}

fn told(refused: Refused) -> String {
    match refused {
        Refused::Code(code) => format!("{code:?}"),
        Refused::Broken(why) => why,
    }
}

/// No other server may use the folder.
fn alone(folder: &Path) -> Result<std::fs::File, String> {
    let path = folder.join("lock");
    let told = |e: std::io::Error| format!("{}: {e}", path.display());
    private::make(&path).map_err(told)?;
    let file = std::fs::File::options()
        .write(true)
        .open(&path)
        .map_err(told)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(format!(
            "Another server is running with {}",
            folder.display()
        )),
        Err(std::fs::TryLockError::Error(e)) => Err(told(e)),
    }
}

/// Files of an older version, or copied back from a backup, can be open to others.
async fn open(folder: &Path) -> Result<Store, String> {
    private::folder(folder)?;
    for name in [tls::KEY, tls::CERTIFICATE] {
        let path = folder.join(name);
        private::close(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Store::open(folder).await
}

pub struct Server {
    hub: Arc<Hub>,
    listener: TcpListener,
    tls: Option<Tls>,
    /// Held as long as the server is there.
    _alone: std::fs::File,
}

impl Server {
    pub async fn start(options: Options) -> Result<Self, String> {
        let proxy = matches!(options.certificate, Certificate::Proxy);
        if proxy && !options.listen.ip().is_loopback() {
            return Err(
                "Behind a proxy the server speaks without encryption, so it only listens on this \
                 computer: use an address such as 127.0.0.1:8645"
                    .to_string(),
            );
        }
        private::folder(&options.folder)?;
        let alone = alone(&options.folder)?;
        let store = open(&options.folder).await?;
        private::clean(&options.folder).map_err(|e| e.to_string())?;
        store.clean().await.map_err(told)?;
        let listener = TcpListener::bind(options.listen).await;
        let listener = listener.map_err(|e| format!("{} can't be used: {e}", options.listen))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();

        let public = match options.public {
            Some(public) => public,
            None => store.setting("public").await.map_err(told)?.ok_or(
                "Say with --public under which address the players reach the server, such as \
                 --public example.org",
            )?,
        };
        let address = match split_address(&public) {
            Some(_) => public.clone(),
            // A proxy is where websites are.
            None => format!("{public}:{}", if proxy { 443 } else { port }),
        };
        let bad = || format!("\"{public}\" is no address. Use one such as example.org");
        let (host, _) = split_address(&address).ok_or_else(bad)?;
        let address = canonical(&address).ok_or_else(bad)?;
        let tls = match &options.certificate {
            Certificate::Own => Some(tls::own(&options.folder, &host)?),
            Certificate::Files { certificate, key } => Some(tls::from_files(certificate, key)?),
            Certificate::Proxy => None,
        };
        let trust = match (&options.certificate, &tls) {
            (Certificate::Own, Some(tls)) => Trust::Certificate(tls.print.clone()),
            _ => Trust::Roots,
        };
        let written = serde_json::json!(trust).to_string();
        for (name, value) in [
            ("public", &public),
            ("address", &address),
            ("trust", &written),
        ] {
            store.set(name, value).await.map_err(told)?;
        }
        Ok(Server {
            hub: Arc::new(Hub {
                store,
                limits: Limits::default(),
                large: Large::default(),
                address,
                trust,
                behind_proxy: proxy,
            }),
            listener,
            tls,
            _alone: alone,
        })
    }

    pub fn local(&self) -> std::io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Under which address invitations have it.
    pub fn address(&self) -> &str {
        &self.hub.address
    }

    /// Until `stop` is done.
    pub async fn run(self, stop: impl Future<Output = ()>) {
        let router = web::router(self.hub.clone());
        let acceptor = self.tls.map(|tls| TlsAcceptor::from(tls.config));
        let places = Arc::new(Places::default());
        let accept = async {
            loop {
                let (stream, peer) = match self.listener.accept().await {
                    Ok(new) => new,
                    Err(e) => {
                        // Such as too many open files, which passes.
                        eprintln!("A connection failed: {e}");
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        continue;
                    }
                };
                let from = peer.ip();
                // A proxy tells the real address only later.
                let direct = (!self.hub.behind_proxy).then(|| neighborhood(from));
                let guest = places.enter(direct);
                let router = router.clone().layer(Extension(guest.clone()));
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let served = async {
                        // Whoever breaks off or speaks something else isn't worth a line.
                        match acceptor {
                            Some(acceptor) => {
                                let shaken = acceptor.accept(stream);
                                let shaken = tokio::time::timeout(HANDSHAKE, shaken);
                                if let Ok(Ok(stream)) = shaken.await {
                                    answer(stream, router, from).await;
                                }
                            }
                            None => answer(stream, router, from).await,
                        }
                    };
                    tokio::select! {
                        () = served => {}
                        () = guest.ended() => {}
                    }
                });
            }
        };
        tokio::select! {
            () = accept => {}
            () = stop => {}
        }
        self.hub.store.close().await;
    }
}

/// One request.
async fn answer(stream: impl AsyncRead + AsyncWrite + Unpin, router: Router, from: IpAddr) {
    let service = TowerToHyperService::new(router.layer(Extension(Origin(from))));
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HANDSHAKE)
        .keep_alive(false)
        .max_buf_size(16 << 10)
        .serve_connection(TokioIo::new(Line::new(stream)), service);
    // Too slow, or broken off: there is nobody to tell.
    let _ = tokio::time::timeout(REQUEST, connection).await;
}

/// A line for the first game master, or for one who lost the key. It works while the server runs.
/// `only`: the keys there are end now.
pub async fn invite_game_master(folder: &Path, only: bool) -> Result<String, String> {
    let never = "Start the server once with \"serve\" first, so that it knows its address";
    if !folder.join(store::FILE).exists() {
        return Err(never.to_string());
    }
    let store = open(folder).await?;
    let address = store.setting("address").await.map_err(told)?;
    let trust = store.setting("trust").await.map_err(told)?;
    let (Some(address), Some(trust)) = (address, trust) else {
        return Err(never.to_string());
    };
    let trust = serde_json::from_str(&trust).map_err(|e| e.to_string())?;
    let code = store.invite_game_master(only).await.map_err(told)?;
    store.close().await;
    let invitation = Invitation {
        address,
        trust,
        code,
    };
    Ok(invitation.reveal())
}

#[cfg(test)]
mod tests;
