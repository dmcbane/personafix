//! A character of a hub takes a while to open, and its player may not want to wait for it.

use std::sync::{Mutex, PoisonError};

use tokio::sync::oneshot;

use super::commands::Opened;
use crate::error::AppError;
use personafix_core::say;

/// The one that is being opened, by the id of its view.
#[derive(Default)]
pub struct Reading(Mutex<Option<(String, oneshot::Sender<()>)>>);

impl Reading {
    /// Ends when it is opened, when its view is closed or when another one is wanted. `work` is then
    /// dropped, with all that belongs to it.
    pub async fn open(
        &self,
        view: String,
        work: impl Future<Output = Result<Opened, AppError>>,
    ) -> Result<Opened, AppError> {
        let (own, closed) = oneshot::channel();
        // Dropping the last one ends it.
        self.set(Some((view.clone(), own)));
        let done = tokio::select! {
            done = work => done,
            _ = closed => return Err(AppError::validation(say!("It was closed"))),
        };
        self.close(&view);
        done
    }

    pub fn close(&self, view: &str) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if now.as_ref().is_some_and(|(id, _)| id == view) {
            *now = None;
        }
    }

    fn set(&self, new: Option<(String, oneshot::Sender<()>)>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = new;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    struct Dropped(Arc<AtomicUsize>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn only_one_is_opened_and_it_ends_with_its_view() {
        let reading = Reading::default();
        let dropped = Arc::new(AtomicUsize::new(0));
        let slow = || {
            let own = Dropped(dropped.clone());
            async move {
                let _own = own;
                std::future::pending().await
            }
        };
        let soon = || tokio::time::sleep(Duration::from_millis(20));
        let (first, second, ()) = tokio::join!(
            reading.open("a".to_string(), slow()),
            async {
                soon().await;
                reading.open("b".to_string(), slow()).await
            },
            async {
                soon().await;
                soon().await;
                assert_eq!(dropped.load(Ordering::SeqCst), 1);
                // It is closed late, and another one is open already.
                reading.close("a");
                soon().await;
                assert_eq!(dropped.load(Ordering::SeqCst), 1);
                reading.close("b");
            },
        );
        assert!(first.is_err() && second.is_err());
        assert_eq!(dropped.load(Ordering::SeqCst), 2);
        let failed = async { Err(AppError::validation(say!("The hub is gone"))) };
        let failed = reading.open("c".to_string(), failed).await;
        assert!(failed.unwrap_err().message.contains("gone"));
    }
}
