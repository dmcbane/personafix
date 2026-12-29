//! Who may be connected at the same time, and how much of what is large there may be at once.

use std::collections::{BTreeMap, HashMap};
use std::io::IoSlice;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, Sleep, timeout};

/// Those who haven't shown a valid key yet.
pub const STRANGERS: usize = 100;
pub const KNOWN: usize = 100;
pub const FROM_ONE: usize = 20;
const LARGE: usize = 3;
/// How long somebody waits until others are done with what is large.
const PATIENCE: Duration = Duration::from_secs(60);
/// How long nothing may move on a line.
pub const STILL: Duration = Duration::from_secs(20);
/// How much the system is given at once. Windows takes all of it, however much that is, and an
/// answer that is out of our hands has no place among the large ones any more.
const PIECE: usize = 64 << 10;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many connections each key has.
#[derive(Default)]
struct Keys(Mutex<HashMap<String, usize>>);

struct Place(Arc<Keys>, String);

impl Keys {
    fn take(self: &Arc<Self>, key: &str) -> Option<Place> {
        let mut all = lock(&self.0);
        let own = all.entry(key.to_string()).or_default();
        if *own >= FROM_ONE {
            return None;
        }
        *own += 1;
        Some(Place(self.clone(), key.to_string()))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut all = lock(&self.0.0);
        if let Some(own) = all.get_mut(&self.1) {
            *own -= 1;
            if *own == 0 {
                all.remove(&self.1);
            }
        }
    }
}

struct Stranger {
    /// None: a proxy hasn't told it yet.
    address: Option<IpAddr>,
    end: Arc<Notify>,
}

/// By number. The highest came last.
#[derive(Default)]
struct Strangers {
    last: u64,
    all: BTreeMap<u64, Stranger>,
}

impl Strangers {
    /// Ends the oldest one from this address if it has all its places, or else the oldest of all if
    /// there are no others. Nobody new is ever turned away, as it may be somebody with a key.
    fn make_room(&mut self, address: Option<IpAddr>) {
        let same = |s: &Stranger| address.is_some() && s.address == address;
        let mut own = self.all.iter().filter(|(_, s)| same(s)).map(|(n, _)| *n);
        let first = own.next();
        let oldest = match own.count() + 1 >= FROM_ONE {
            true => first,
            false => None,
        };
        let any = || self.all.keys().next().copied();
        let full = self.all.len() >= STRANGERS;
        if let Some(number) = oldest.or_else(|| any().filter(|_| full))
            && let Some(gone) = self.all.remove(&number)
        {
            gone.end.notify_one();
        }
    }
}

/// When there are too many strangers, the oldest has to go. So nobody can keep others out by just
/// staying, and those with a key have places of their own.
pub struct Places {
    strangers: Mutex<Strangers>,
    known: Arc<Semaphore>,
    keys: Arc<Keys>,
}

impl Default for Places {
    fn default() -> Self {
        Places {
            strangers: Mutex::default(),
            known: Arc::new(Semaphore::new(KNOWN)),
            keys: Arc::default(),
        }
    }
}

/// A connection. It has its place until it ends.
pub struct Guest {
    number: u64,
    places: Arc<Places>,
    end: Arc<Notify>,
    known: Mutex<Option<(OwnedSemaphorePermit, Place)>>,
}

impl Places {
    pub fn enter(self: &Arc<Self>, address: Option<IpAddr>) -> Arc<Guest> {
        let end = Arc::new(Notify::new());
        let mut strangers = lock(&self.strangers);
        strangers.make_room(address);
        strangers.last += 1;
        let number = strangers.last;
        let new = Stranger {
            address,
            end: end.clone(),
        };
        strangers.all.insert(number, new);
        Arc::new(Guest {
            number,
            places: self.clone(),
            end,
            known: Mutex::default(),
        })
    }
}

impl Guest {
    /// A stranger, as a proxy tells it.
    pub fn comes_from(&self, address: IpAddr) {
        let mut strangers = lock(&self.places.strangers);
        if let Some(mut own) = strangers.all.remove(&self.number) {
            strangers.make_room(Some(address));
            own.address = Some(address);
            strangers.all.insert(self.number, own);
        }
    }

    /// Has shown a valid key. False: there are too many.
    pub fn is_known(&self, key: &str) -> bool {
        let Ok(all) = self.places.known.clone().try_acquire_owned() else {
            return false;
        };
        let Some(own) = self.places.keys.take(key) else {
            return false;
        };
        let stranger = lock(&self.places.strangers).all.remove(&self.number);
        *lock(&self.known) = Some((all, own));
        stranger.is_some()
    }

    /// Until its place is needed for others.
    pub async fn ended(&self) {
        self.end.notified().await;
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        lock(&self.places.strangers).all.remove(&self.number);
    }
}

/// Few at a time, and one for each key.
pub struct Large {
    all: Arc<Semaphore>,
    each: Mutex<HashMap<String, Weak<Semaphore>>>,
}

pub struct LargePlace {
    _own: OwnedSemaphorePermit,
    _all: OwnedSemaphorePermit,
}

impl Default for Large {
    fn default() -> Self {
        Large {
            all: Arc::new(Semaphore::new(LARGE)),
            each: Mutex::default(),
        }
    }
}

impl Large {
    /// None: the others took too long.
    pub async fn take(&self, key: &str) -> Option<LargePlace> {
        let own = {
            let mut each = lock(&self.each);
            each.retain(|_, one| one.strong_count() > 0);
            let there = each.get(key).and_then(Weak::upgrade);
            there.unwrap_or_else(|| {
                let new = Arc::new(Semaphore::new(1));
                each.insert(key.to_string(), Arc::downgrade(&new));
                new
            })
        };
        let both = async {
            Some(LargePlace {
                _own: own.acquire_owned().await.ok()?,
                _all: self.all.clone().acquire_owned().await.ok()?,
            })
        };
        timeout(PATIENCE, both).await.ok()?
    }
}

/// Breaks off when the other side takes nothing any more.
pub struct Line<S> {
    stream: S,
    still: Pin<Box<Sleep>>,
    waits: bool,
}

impl<S> Line<S> {
    pub fn new(stream: S) -> Self {
        Line {
            stream,
            still: Box::pin(tokio::time::sleep(STILL)),
            waits: false,
        }
    }

    fn watch<T>(
        &mut self,
        done: Poll<std::io::Result<T>>,
        cx: &mut Context<'_>,
    ) -> Poll<std::io::Result<T>> {
        if done.is_ready() {
            self.waits = false;
            return done;
        }
        if !self.waits {
            self.waits = true;
            self.still.as_mut().reset(Instant::now() + STILL);
        }
        ready!(self.still.as_mut().poll(cx));
        Poll::Ready(Err(std::io::ErrorKind::TimedOut.into()))
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Line<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Line<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let piece = &buf[..buf.len().min(PIECE)];
        let done = Pin::new(&mut self.stream).poll_write(cx, piece);
        self.watch(done, cx)
    }

    // An answer stays one piece until it is sent, and keeps its place that long. Without these two
    // it would be copied.
    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<std::io::Result<usize>> {
        let mut room = PIECE;
        let fits = |b: &&IoSlice<'_>| {
            let left = room.checked_sub(b.len());
            room = left.unwrap_or(0);
            left.is_some()
        };
        let whole = bufs.iter().take_while(fits).count();
        // Empty ones say nothing: a write of nothing would look like the end.
        if bufs[..whole].iter().all(|b| b.is_empty())
            && let Some(large) = bufs.get(whole)
        {
            return self.poll_write(cx, large);
        }
        let done = Pin::new(&mut self.stream).poll_write_vectored(cx, &bufs[..whole]);
        self.watch(done, cx)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let done = Pin::new(&mut self.stream).poll_flush(cx);
        self.watch(done, cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let done = Pin::new(&mut self.stream).poll_shutdown(cx);
        self.watch(done, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[test]
    fn a_key_has_only_so_many_connections() {
        let keys = Arc::new(Keys::default());
        let mut places: Vec<_> = (0..FROM_ONE).map(|_| keys.take("a").unwrap()).collect();
        assert!(keys.take("a").is_none());
        assert!(keys.take("b").is_some());
        places.pop();
        assert!(keys.take("a").is_some());
        drop(places);
        assert!(lock(&keys.0).is_empty());
    }

    async fn has_ended(guest: &Guest) -> bool {
        let soon = Duration::from_millis(10);
        timeout(soon, guest.ended()).await.is_ok()
    }

    #[tokio::test]
    async fn strangers_make_room_for_others() {
        let places = Arc::new(Places::default());
        let first = places.enter(None);
        let known = places.enter(None);
        assert!(known.is_known("key"));
        let others: Vec<_> = (1..STRANGERS).map(|_| places.enter(None)).collect();
        assert!(!has_ended(&first).await);
        let last = places.enter(None);
        assert!(has_ended(&first).await);
        // It is too late for it now.
        assert!(!first.is_known("key"));
        for stays in [&known, &others[0], &last] {
            assert!(!has_ended(stays).await);
        }
        drop((others, last, first));
        assert!(lock(&places.strangers).all.is_empty());
    }

    /// Whoever has too many already pushes out only their own, also if a proxy tells it later.
    #[tokio::test]
    async fn an_address_makes_room_for_itself() {
        let address = "10.0.0.1".parse().unwrap();
        for behind_proxy in [false, true] {
            let places = Arc::new(Places::default());
            let come = || match behind_proxy {
                false => places.enter(Some(address)),
                true => {
                    let guest = places.enter(None);
                    guest.comes_from(address);
                    guest
                }
            };
            let other = places.enter(Some("10.0.0.2".parse().unwrap()));
            let own: Vec<_> = (0..FROM_ONE).map(|_| come()).collect();
            assert!(!has_ended(&own[0]).await);
            // Somebody with a key in the same house.
            let known = come();
            assert!(has_ended(&own[0]).await && known.is_known("key"));
            let more: Vec<_> = (0..STRANGERS).map(|_| come()).collect();
            assert!(!has_ended(&other).await && !has_ended(&known).await);
            assert!(!has_ended(&more[STRANGERS - 1]).await);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn large_ones_wait_for_each_other() {
        let large = Large::default();
        let first = large.take("a").await.unwrap();
        assert!(large.take("a").await.is_none());
        let (_b, _c) = (large.take("b").await.unwrap(), large.take("c").await);
        assert!(large.take("d").await.is_none());
        drop(first);
        assert!(large.take("d").await.is_some());
        assert!(large.take("a").await.is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn who_takes_nothing_is_given_up() {
        let (near, _far) = tokio::io::duplex(16);
        let mut line = Line::new(near);
        let started = Instant::now();
        let broken = timeout(2 * STILL, line.write_all(&[0; 64])).await;
        let broken = broken.unwrap().unwrap_err();
        assert_eq!(broken.kind(), std::io::ErrorKind::TimedOut);
        assert!(started.elapsed() < STILL + Duration::from_secs(1));

        // Slowly is fine.
        let (near, mut far) = tokio::io::duplex(16);
        let reader = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut buf = [0; 16];
            for _ in 0..4 {
                tokio::time::sleep(STILL / 2).await;
                far.read_exact(&mut buf).await.unwrap();
            }
        });
        Line::new(near).write_all(&[0; 64]).await.unwrap();
        reader.await.unwrap();
    }

    /// Takes all it is given at once, as Windows does, and remembers how much that was.
    #[derive(Default)]
    struct Greedy(Vec<usize>);

    impl AsyncWrite for Greedy {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<std::io::Result<usize>> {
            self.0.push(buf.len());
            Poll::Ready(Ok(buf.len()))
        }

        fn poll_write_vectored(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bufs: &[IoSlice<'_>],
        ) -> Poll<std::io::Result<usize>> {
            let all = bufs.iter().map(|b| b.len()).sum();
            self.0.push(all);
            Poll::Ready(Ok(all))
        }

        fn is_write_vectored(&self) -> bool {
            true
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn the_system_gets_an_answer_in_pieces() {
        let answer = vec![0; 3 * PIECE + 5];
        let mut line = Line::new(Greedy::default());
        line.write_all(&answer).await.unwrap();
        assert_eq!(line.stream.0, [PIECE, PIECE, PIECE, 5]);

        // A head and a body, and one with nothing in front.
        for (head, first) in [(100, 100), (0, PIECE), (PIECE, PIECE)] {
            let mut line = Line::new(Greedy::default());
            let head = vec![0; head];
            let bufs = [IoSlice::new(&head), IoSlice::new(&answer)];
            assert_eq!(line.write_vectored(&bufs).await.unwrap(), first);
        }
        // Small ones stay together.
        let mut line = Line::new(Greedy::default());
        let small = [IoSlice::new(&[0; 7]), IoSlice::new(&[0; 8])];
        assert_eq!(line.write_vectored(&small).await.unwrap(), 15);
        let none = [IoSlice::new(&[]); 2];
        assert_eq!(line.write_vectored(&none).await.unwrap(), 0);
    }
}
