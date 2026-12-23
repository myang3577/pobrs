//! Searches on several threads that share the rate limits of one client.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::*;
use crate::test_support::{FakeClock, Waits, answer, watch};

/// The window of the limit of the site, in seconds.
const WINDOW: i64 = 10;
/// Searches of each window after the margin of one request (`4:10:60` from the site).
const REDUCED_LIMIT: usize = 3;
const THREADS: usize = 8;
const ROUNDS: usize = 20;

thread_local! {
    /// The time that this thread read last.
    static LAST_READ: Cell<i64> = const { Cell::new(0) };
}

/// The clock that all threads share. It moves while other threads wait, also between the time that
/// the client counts for a request and the start of the request. So it keeps the time that each
/// thread read last, which is the time that the client counts.
#[derive(Default)]
struct SharedClock(FakeClock);

impl TradeClock for SharedClock {
    fn now(&self) -> i64 {
        let now = self.0.now();
        LAST_READ.set(now);
        now
    }

    fn sleep(&self, duration: Duration) {
        self.0.sleep(duration);
    }
}

/// A site that keeps each request open for a moment, so that other threads try to send then.
#[derive(Default)]
struct SlowSite {
    clock: Arc<SharedClock>,
    times: Mutex<Vec<i64>>,
    answered: AtomicBool,
    sent_before_first_answer: AtomicUsize,
}

impl SlowSite {
    fn times(&self) -> Vec<i64> {
        self.times
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl TradeTransport for SlowSite {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        self.times
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(LAST_READ.get());
        if !self.answered.load(Ordering::SeqCst) {
            self.sent_before_first_answer.fetch_add(1, Ordering::SeqCst);
        }
        thread::sleep(Duration::from_millis(2));
        let now = self.clock.now();
        let count = self
            .times()
            .iter()
            .filter(|&&time| time >= now - WINDOW)
            .count();
        self.answered.store(true, Ordering::SeqCst);
        let state = format!("{count}:{WINDOW}:0");
        Ok(answer(
            200,
            &json!({ "id": "a", "total": 1, "result": ["item1"] }),
            &[
                ("X-Rate-Limit-Policy", "trade-search-request-limit"),
                ("X-Rate-Limit-Rules", "Ip"),
                ("X-Rate-Limit-Ip", "4:10:60"),
                ("X-Rate-Limit-Ip-State", &state),
            ],
        ))
    }
}

#[test]
fn concurrent_searches_keep_to_the_rate_limits() {
    for _ in 0..ROUNDS {
        let site = Arc::new(SlowSite::default());
        let client = TradeClient::new(
            Game::Poe1,
            Arc::clone(&site) as Arc<dyn TradeTransport>,
            Arc::clone(&site.clock) as Arc<dyn TradeClock>,
        );
        let start = Barrier::new(THREADS);
        let results: Vec<_> = thread::scope(|scope| {
            let searches: Vec<_> = (0..THREADS)
                .map(|_| {
                    scope.spawn(|| {
                        let waits = Waits::new();
                        start.wait();
                        client.search(Realm::Pc, "Standard", &json!({}), watch!(waits))
                    })
                })
                .collect();
            searches
                .into_iter()
                .map(thread::ScopedJoinHandle::join)
                .collect()
        });
        assert!(results.iter().all(|result| matches!(result, Ok(Ok(_)))));
        assert_eq!(site.sent_before_first_answer.load(Ordering::SeqCst), 1);
        let times = site.times();
        assert_eq!(times.len(), THREADS);
        for &time in &times {
            let in_window = times
                .iter()
                .filter(|&&other| (time - WINDOW..=time).contains(&other))
                .count();
            assert!(
                in_window <= REDUCED_LIMIT,
                "{in_window} requests in a window: {times:?}"
            );
        }
    }
}
