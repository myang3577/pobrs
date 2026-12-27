//! The fetch of the leagues: a failed fetch starts again when a dialog opens after a back-off.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::time::Duration;

use gpui::TestAppContext;
use pob_trade::{Realm, TradeAnswer, TradeClock, TradeError, TradeRequest, TradeTransport};
use serde_json::json;

use super::{LEAGUES_AGE, LEAGUES_RETRY, TradeSite};

/// A clock that moves only when the test moves it.
#[derive(Debug, Default)]
struct TestClock(AtomicI64);

impl TradeClock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn sleep(&self, duration: Duration) {
        let seconds = i64::try_from(duration.as_secs()).unwrap_or(i64::MAX);
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

/// A trade site that refuses requests until it is up, and then lists one challenge league.
#[derive(Debug, Default)]
struct LeagueSite {
    up: AtomicBool,
    requests: AtomicUsize,
}

impl TradeTransport for LeagueSite {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if !self.up.load(Ordering::SeqCst) {
            return Err(TradeError::Request("the site is down".to_owned()));
        }
        let leagues = json!({ "result": [
            { "id": "Standard", "realm": "pc" },
            { "id": "Keepers", "realm": "pc" },
        ] });
        Ok(TradeAnswer {
            status: 200,
            headers: Vec::new(),
            body: leagues.to_string(),
        })
    }
}

#[gpui::test]
fn a_failed_league_fetch_starts_again_after_the_back_off(cx: &mut TestAppContext) {
    let site = Arc::new(LeagueSite::default());
    let clock = Arc::new(TestClock::default());
    let (transport, time): (Arc<dyn TradeTransport>, Arc<dyn TradeClock>) =
        (site.clone(), clock.clone());
    cx.update(|cx| cx.set_global(TradeSite::new(transport, time)));
    let leagues = |cx: &mut TestAppContext| cx.update(|cx| TradeSite::leagues(Realm::Pc, cx));
    let retry = |cx: &mut TestAppContext| {
        cx.update(|cx| TradeSite::refresh_leagues(Realm::Pc, cx));
        cx.run_until_parked();
    };

    assert!(leagues(cx).loading);
    cx.run_until_parked();
    assert!(leagues(cx).error.is_some());
    let failed = site.requests.load(Ordering::SeqCst);
    assert!(failed > 0);

    // The site is up again, but a dialog that opens at once does not ask it.
    site.up.store(true, Ordering::SeqCst);
    retry(cx);
    assert_eq!(site.requests.load(Ordering::SeqCst), failed);

    clock.0.fetch_add(LEAGUES_RETRY, Ordering::SeqCst);
    retry(cx);
    let choices = leagues(cx);
    assert_eq!(choices.error, None);
    assert!(choices.leagues.iter().any(|league| league == "Keepers"));

    // An old list loads again. It stays when the site is down, and the next dialog tries again.
    let loaded = site.requests.load(Ordering::SeqCst);
    retry(cx);
    assert_eq!(site.requests.load(Ordering::SeqCst), loaded);
    site.up.store(false, Ordering::SeqCst);
    clock.0.fetch_add(LEAGUES_AGE, Ordering::SeqCst);
    retry(cx);
    assert_eq!(leagues(cx), choices);
    let refused = site.requests.load(Ordering::SeqCst);
    assert!(refused > loaded);
    clock.0.fetch_add(LEAGUES_RETRY, Ordering::SeqCst);
    retry(cx);
    assert!(site.requests.load(Ordering::SeqCst) > refused);
}
