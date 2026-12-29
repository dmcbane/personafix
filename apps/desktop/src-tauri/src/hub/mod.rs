//! The online hub: servers that groups run themselves, see `docs/hub.md`. The app only speaks with
//! one when the player asks for something there. Keys never leave this module.

mod client;
pub mod commands;
pub(crate) mod keep;
mod picture;
pub mod reading;
mod snapshot;
pub mod viewer;

#[cfg(test)]
mod end_to_end;
#[cfg(all(test, unix))]
mod never_forgotten;

/// When the app starts.
pub fn start() {
    if let Err(e) = keep::Keep::own().and_then(|k| k.tidy()) {
        eprintln!("{e}");
    }
}
