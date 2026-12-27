//! Tests for the price check with the shipped game data and a trade site that answers from the
//! test, so no test sends a request.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_fixtures::workspace_data_dir;
use pob_trade::{TradeAnswer, TradeClock, TradeError, TradeRequest, TradeTransport};
use serde_json::{Value, json};

use super::{TestOverlay, wait_for_the_copy};
use crate::dialogs::trade::site::TradeSite;

const RING: &str = "Item Class: Rings\r\nRarity: Rare\r\nGale Loop\r\nRuby Ring\r\n--------\r\n\
    Item Level: 84\r\n--------\r\n+30% to Fire Resistance (implicit)\r\n--------\r\n\
    +70 to maximum Life\r\n+40% to Cold Resistance\r\nTurns the wearer into a chicken\r\n";

/// A clock that moves only when a request waits.
#[derive(Default)]
struct WaitClock(AtomicI64);

impl TradeClock for WaitClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst) / 1000
    }

    fn sleep(&self, duration: Duration) {
        let time = i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        self.0.fetch_add(time, Ordering::SeqCst);
    }
}

/// A trade site with one league. It answers each search with the next of `answers`, and then with
/// two listings.
#[derive(Default)]
struct TestSite {
    answers: Mutex<Vec<TradeAnswer>>,
    requests: Mutex<Vec<TradeRequest>>,
}

fn answer(status: u16, body: &Value) -> TradeAnswer {
    TradeAnswer {
        status,
        headers: Vec::new(),
        body: body.to_string(),
    }
}

impl TestSite {
    /// The queries of the searches.
    fn searches(&self) -> Vec<Value> {
        let requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        let bodies = requests.iter().filter_map(|request| request.body.as_ref());
        bodies
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect()
    }
}

impl TradeTransport for TestSite {
    fn send(&self, request: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        requests.push(request.clone());
        if request.url.contains("data/leagues") {
            let leagues = json!([{ "id": "Standard", "realm": "pc" },
                { "id": "Covens", "realm": "pc" }]);
            return Ok(answer(200, &json!({ "result": leagues })));
        }
        if request.url.contains("/fetch/") {
            let listing = |id: &str, amount: u32| {
                json!({
                    "id": id,
                    "listing": {
                        "indexed": "2026-12-08T22:31:05Z",
                        "account": { "name": "seller" },
                        "price": { "type": "~b/o", "amount": amount, "currency": "chaos" },
                    },
                    "item": { "rarity": "Rare", "name": "Gale Loop", "typeLine": "Ruby Ring" },
                })
            };
            let listings = [listing("a", 12), listing("b", 15)];
            return Ok(answer(200, &json!({ "result": listings })));
        }
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        if answers.is_empty() {
            let found = json!({ "id": "search", "total": 48, "result": ["a", "b"] });
            return Ok(answer(200, &found));
        }
        Ok(answers.remove(0))
    }
}

/// Opens the price check of [`RING`] in `PoE` 1. The site gives `answers` first.
fn check_price(
    label: &str,
    answers: Vec<TradeAnswer>,
    cx: &mut TestAppContext,
) -> (TestOverlay, Arc<TestSite>, VisualTestContext) {
    let overlay = TestOverlay::start(label, cx);
    overlay.sessions.load_game_data(&Ok(workspace_data_dir()));
    let site = Arc::new(TestSite {
        answers: Mutex::new(answers),
        requests: Mutex::default(),
    });
    let transport: Arc<dyn TradeTransport> = site.clone();
    cx.update(|cx| cx.set_global(TradeSite::new(transport, Arc::new(WaitClock::default()))));
    overlay.focus(Some(Game::Poe1), cx);
    press(&overlay, cx);
    let window = cx.windows().into_iter().next();
    let window = window.unwrap_or_else(|| unreachable!("the popup"));
    let popup = VisualTestContext::from_window(window, cx);
    (overlay, site, popup)
}

/// Presses the price check key with the cursor on [`RING`].
fn press(overlay: &TestOverlay, cx: &mut TestAppContext) {
    overlay.press("Ctrl+D", cx);
    overlay.input.copy(RING);
    wait_for_the_copy(cx);
    cx.run_until_parked();
}

fn click(id: &'static str, popup: &mut VisualTestContext) {
    let bounds = popup.debug_bounds(id);
    let bounds = bounds.unwrap_or_else(|| unreachable!("{id}"));
    popup.simulate_click(bounds.center(), Modifiers::default());
}

/// The trade stats and their lowest values in a search.
fn stats(search: &Value) -> String {
    search["query"]["stats"].to_string()
}

#[gpui::test]
fn a_price_check_searches_at_once_in_the_current_league(cx: &mut TestAppContext) {
    let (overlay, site, mut popup) = check_price("price_search", Vec::new(), cx);
    let searches = site.searches();
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0]["query"]["status"]["option"], "securable");
    assert!(
        stats(&searches[0]).contains("63"),
        "{}",
        stats(&searches[0])
    );
    let requests = site.requests.lock().map(|requests| requests.clone());
    let urls: Vec<String> = requests
        .unwrap_or_default()
        .into_iter()
        .map(|request| request.url)
        .collect();
    assert!(
        urls.iter().any(|url| url.contains("search/Covens")),
        "{urls:?}"
    );
    for part in ["price-listing-0", "price-listing-1", "price-unknown"] {
        assert!(popup.debug_bounds(part).is_some(), "{part}");
    }
    assert_eq!(overlay.sent().len(), 1, "one key press copies one item");

    // The same item gets the answer from before.
    press(&overlay, cx);
    assert_eq!(site.searches().len(), 1);
}

#[gpui::test]
fn a_change_waits_for_search_again(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_change", Vec::new(), cx);
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 1, "nothing changed");

    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("50");
    assert_eq!(site.searches().len(), 1, "an edit sends nothing");
    click("price-search", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 2);
    assert!(
        stats(&searches[1]).contains("50"),
        "{}",
        stats(&searches[1])
    );
}

#[gpui::test]
fn escape_closes_the_popup_also_from_a_field(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("price_escape", Vec::new(), cx);
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("escape");
    assert_eq!(cx.windows().len(), 0);
}

#[gpui::test]
fn a_blocked_search_can_run_again(cx: &mut TestAppContext) {
    let blocked = vec![answer(403, &json!({}))];
    let (_overlay, site, mut popup) = check_price("price_blocked", blocked, cx);
    assert!(popup.debug_bounds("price-listing-0").is_none());
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 2);
    assert!(popup.debug_bounds("price-listing-0").is_some());
}

#[gpui::test]
fn a_search_continues_after_the_wait_for_the_rate_limit(cx: &mut TestAppContext) {
    let mut limited = answer(429, &json!({}));
    limited.headers = vec![("retry-after".to_owned(), "42".to_owned())];
    let (_overlay, site, mut popup) = check_price("price_limit", vec![limited], cx);
    assert_eq!(site.searches().len(), 2);
    assert!(popup.debug_bounds("price-listing-0").is_some());
}

#[gpui::test]
fn the_popup_grows_in_a_window_that_is_too_small(cx: &mut TestAppContext) {
    let (overlay, _site, popup) = check_price("price_grows", Vec::new(), cx);
    let height = || {
        overlay
            .input
            .window_place
            .get()
            .map(|place| place.size.height)
    };
    let before = height();
    assert!(before.is_some_and(|height| height > 300.0), "{before:?}");
    popup.simulate_resize(size(px(400.), px(200.)));
    popup.run_until_parked();
    assert_eq!(height(), before);
}
