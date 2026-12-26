//! The online hub: a small server that a group runs itself, where its characters can be seen by
//! the game master, and by the others if their player wants that. See `docs/hub.md`.

pub mod protocol;
#[cfg(feature = "server")]
pub mod server;
pub mod token;
