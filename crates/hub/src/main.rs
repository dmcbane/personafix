//! The program that a group runs for itself. See `docs/hub.md`.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use personafix_hub::server::{self, Certificate, DAYS, Options, PORT, Server};

/// A small server where a group shares its characters.
#[derive(Parser)]
#[command(version)]
struct Asked {
    /// Where everything is kept. Without it, a folder among those of this user's programs.
    #[arg(long, global = true)]
    data: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Runs the server until it is stopped with Ctrl+C.
    Serve {
        /// Where to listen.
        #[arg(long, default_value_t = SocketAddr::from(([0, 0, 0, 0], PORT)))]
        listen: SocketAddr,
        /// The address players reach it at, such as example.org or 203.0.113.5:8645. It is
        /// remembered.
        #[arg(long)]
        public: Option<String>,
        /// A certificate that browsers trust, with all that belong to it, as a PEM file. Without
        /// it, the server makes its own.
        #[arg(long, requires = "key", conflicts_with = "behind_proxy")]
        certificate: Option<PathBuf>,
        /// The key of the certificate, as a PEM file.
        #[arg(long, requires = "certificate")]
        key: Option<PathBuf>,
        /// A web server on this computer has the certificate and passes requests on. The hub then
        /// speaks without encryption, and only with this computer.
        #[arg(long)]
        behind_proxy: bool,
    },
    /// Writes an invitation for the game master: the first one, or one who lost the key. Earlier
    /// invitations for the game master end.
    InviteGm {
        /// Also ends all keys that the game master has, such as when a computer was stolen.
        #[arg(long)]
        revoke_keys: bool,
    },
}

async fn stopped() {
    let wait = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut end) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = wait => {}
                _ = end.recv() => {}
            }
            return;
        }
    }
    let _ = wait.await;
}

async fn run(asked: Asked) -> Result<(), String> {
    let folder = asked
        .data
        .or_else(|| Some(dirs::data_dir()?.join("personafix-hub")));
    let folder = folder.ok_or("Say with --data where to keep everything")?;
    match asked.command {
        Command::Serve {
            mut listen,
            public,
            certificate,
            key,
            behind_proxy,
        } => {
            let certificate = match (certificate, key) {
                (Some(certificate), Some(key)) => Certificate::Files { certificate, key },
                _ if behind_proxy => Certificate::Proxy,
                _ => Certificate::Own,
            };
            if behind_proxy && listen == SocketAddr::from(([0, 0, 0, 0], PORT)) {
                listen = SocketAddr::from(([127, 0, 0, 1], PORT));
            }
            let options = Options {
                folder: folder.clone(),
                listen,
                public,
                certificate,
            };
            let server = Server::start(options).await?;
            let local = server.local().map_err(|e| e.to_string())?;
            println!("Listening on {local}");
            println!("Players reach it at {}", server.address());
            println!("Everything is kept in {}", folder.display());
            let home = dirs::home_dir().unwrap_or_default();
            if cfg!(windows) && server::is_outside(&folder, &home) {
                eprintln!(
                    "Take care: other users of this computer may be able to read {}, which has \
                     the characters and keys of the group. A folder inside {} is only yours.",
                    folder.display(),
                    home.display()
                );
            }
            server.run(stopped()).await;
            Ok(())
        }
        Command::InviteGm { revoke_keys } => {
            let line = server::invite_game_master(&folder, revoke_keys).await?;
            println!("{line}");
            eprintln!("It works once, within {DAYS} days. Give it to nobody but the game master.");
            Ok(())
        }
    }
}

// Each thread can keep the memory of a large character for the next one, so a big computer must not
// start one for each core.
#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    match run(Asked::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
