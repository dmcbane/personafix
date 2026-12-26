//! How often somebody may ask. Kept in memory only.

use std::collections::HashMap;
use std::hash::Hash;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// More are only remembered while their time runs.
const MANY: usize = 10_000;

/// Counts for each `K` within a stretch of time.
pub struct Counter<K> {
    most: u32,
    within: Duration,
    all: Mutex<HashMap<K, (Instant, u32)>>,
}

impl<K: Hash + Eq> Counter<K> {
    pub fn new(most: u32, within: Duration) -> Self {
        Counter {
            most,
            within,
            all: Mutex::default(),
        }
    }

    /// Whether there may be another.
    pub fn open(&self, who: &K) -> bool {
        let all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        let counted = all
            .get(who)
            .filter(|(since, _)| since.elapsed() < self.within);
        counted.is_none_or(|(_, n)| *n < self.most)
    }

    /// Counts one, and says whether it was still allowed.
    pub fn count(&self, who: K) -> bool {
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        if all.len() >= MANY {
            all.retain(|_, (since, _)| since.elapsed() < self.within);
            // Somebody has very many addresses. Nobody new gets in until they are forgotten.
            if all.len() >= MANY && !all.contains_key(&who) {
                return false;
            }
        }
        let (since, n) = all.entry(who).or_insert((Instant::now(), 0));
        if since.elapsed() >= self.within {
            (*since, *n) = (Instant::now(), 0);
        }
        *n = n.saturating_add(1);
        *n <= self.most
    }
}

/// Everybody has a whole network of IPv6 addresses.
pub fn neighborhood(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => {
            let network = u128::from(v6) >> 64 << 64;
            IpAddr::V6(Ipv6Addr::from(network))
        }
        v4 => v4,
    }
}

pub struct Limits {
    /// Requests of an address, and of a key.
    pub addresses: Counter<IpAddr>,
    pub keys: Counter<String>,
    /// Wrong keys and codes of an address.
    pub wrong: Counter<IpAddr>,
}

impl Default for Limits {
    fn default() -> Self {
        let minute = Duration::from_secs(60);
        Limits {
            addresses: Counter::new(300, minute),
            keys: Counter::new(120, minute),
            wrong: Counter::new(20, 10 * minute),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_too_often_is_refused_for_a_while() {
        let counter = Counter::new(2, Duration::from_millis(300));
        assert!(counter.count("a") && counter.open(&"a") && counter.count("a"));
        assert!(!counter.open(&"a") && !counter.count("a"));
        assert!(counter.count("b"));
        std::thread::sleep(Duration::from_millis(350));
        assert!(counter.open(&"a") && counter.count("a"));
    }

    #[test]
    fn it_does_not_grow_without_end() {
        let counter = Counter::new(2, Duration::from_secs(60));
        for i in 0..MANY {
            assert!(counter.count(i));
        }
        assert!(!counter.count(MANY) && counter.count(1));
    }

    #[test]
    fn a_network_counts_as_one() {
        let of = |text: &str| neighborhood(text.parse().unwrap()).to_string();
        assert_eq!(of("2001:db8:1:2:3::4"), "2001:db8:1:2::");
        assert_eq!(of("::ffff:10.0.0.1"), "10.0.0.1");
    }
}
