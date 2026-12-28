//! Tests for the price check with the shipped game data and a trade site that answers from the
//! test, so no test sends a request.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, TestAppContext,
    VisualTestContext, point, px,
};
use pob_core::Game;
use pob_fixtures::workspace_data_dir;
use pob_session::{BuildSession, ChangeSource, SessionId, SessionKind};
use pob_trade::{TradeAnswer, TradeClock, TradeError, TradeRequest, TradeTransport};
use serde_json::{Value, json};

use super::{TestOverlay, wait, wait_for_the_copy};
use crate::dialogs::trade::site::TradeSite;
use crate::windows::overlay::FOCUS_INTERVAL;

const RING: &str = "Item Class: Rings\r\nRarity: Rare\r\nGale Loop\r\nRuby Ring\r\n--------\r\n\
    Item Level: 84\r\n--------\r\n+30% to Fire Resistance (implicit)\r\n--------\r\n\
    +70 to maximum Life\r\n+40% to Cold Resistance\r\nTurns the wearer into a chicken\r\n";

pub(super) const BELT: &str = "Item Class: Belts\r\nRarity: Unique\r\nHeadhunter\r\nLeather Belt\r\n--------\r\n\
    Item Level: 84\r\n--------\r\n+58 to maximum Life\r\n";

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
pub(super) struct TestSite {
    answers: Mutex<Vec<TradeAnswer>>,
    requests: Mutex<Vec<TradeRequest>>,
    /// The next request to the exchange fails.
    no_exchange: AtomicBool,
    /// Whether the site refuses the list of the leagues.
    has_no_leagues: AtomicBool,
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
    pub(super) fn searches(&self) -> Vec<Value> {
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
            if self.has_no_leagues.load(Ordering::SeqCst) {
                return Ok(answer(503, &json!({})));
            }
            let leagues = json!([{ "id": "Standard", "realm": "pc" },
                { "id": "Covens", "realm": "pc" }]);
            return Ok(answer(200, &json!({ "result": leagues })));
        }
        if request.url.contains("currency-exchange") {
            if self.no_exchange.swap(false, Ordering::SeqCst) {
                return Err(TradeError::Request("no connection".to_owned()));
            }
            let (divine, chaos) = (
                "Metadata/Items/Currency/CurrencyModValues",
                "Metadata/Items/Currency/CurrencyRerollRare",
            );
            let market = json!({ "league": "Covens", "market_pair": [divine, chaos],
                "volume_traded": { divine: 10, chaos: 2036 } });
            return Ok(answer(200, &json!({ "markets": [market] })));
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

/// Opens the price check of `item` in `PoE` 1. The site gives `answers` first.
pub(super) fn check_price_of(
    item: &str,
    label: &str,
    answers: Vec<TradeAnswer>,
    cx: &mut TestAppContext,
) -> (TestOverlay, Arc<TestSite>, VisualTestContext) {
    let site = TestSite {
        answers: Mutex::new(answers),
        ..TestSite::default()
    };
    let overlay = TestOverlay::start(label, cx);
    let (site, popup) = check_price_on(site, item, &overlay, cx);
    (overlay, site, popup)
}

pub(super) fn check_price_on(
    site: TestSite,
    item: &str,
    overlay: &TestOverlay,
    cx: &mut TestAppContext,
) -> (Arc<TestSite>, VisualTestContext) {
    overlay.sessions.load_game_data(&Ok(workspace_data_dir()));
    let site = Arc::new(site);
    let transport: Arc<dyn TradeTransport> = site.clone();
    cx.update(|cx| cx.set_global(TradeSite::new(transport, Arc::new(WaitClock::default()))));
    overlay.focus(Some(Game::Poe1), cx);
    press(item, overlay, cx);
    (site, open_popup(cx))
}

fn open_popup(cx: &TestAppContext) -> VisualTestContext {
    let window = cx.windows().into_iter().next();
    let window = window.unwrap_or_else(|| unreachable!("the popup"));
    VisualTestContext::from_window(window, cx)
}

/// Opens the price check of [`RING`].
pub(super) fn check_price(
    label: &str,
    answers: Vec<TradeAnswer>,
    cx: &mut TestAppContext,
) -> (TestOverlay, Arc<TestSite>, VisualTestContext) {
    check_price_of(RING, label, answers, cx)
}

/// Presses the price check key with the cursor on `item`.
fn press(item: &str, overlay: &TestOverlay, cx: &mut TestAppContext) {
    overlay.press("Ctrl+D", cx);
    overlay.input.copy(item);
    wait_for_the_copy(cx);
    cx.run_until_parked();
}

pub(super) fn click(id: &'static str, popup: &mut VisualTestContext) {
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
    press(RING, &overlay, cx);
    assert_eq!(site.searches().len(), 1);
}

#[gpui::test]
fn a_change_waits_for_a_search_by_the_user(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_change", Vec::new(), cx);
    assert!(
        popup.debug_bounds("price-search").is_none(),
        "nothing changed"
    );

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

/// Currency named `name` in a stack of 3.
fn currency(name: &str) -> String {
    format!(
        "Item Class: Stackable Currency\r\nRarity: Currency\r\n{name}\r\n--------\r\n\
         Stack Size: 3/20\r\n--------\r\n"
    )
}

#[gpui::test]
fn currency_has_the_price_of_the_exchange_and_no_search(cx: &mut TestAppContext) {
    let orbs = currency("Divine Orb");
    let (_overlay, site, mut popup) = check_price_of(&orbs, "price_orb", Vec::new(), cx);
    assert_eq!(site.searches(), [] as [Value; 0]);
    for part in ["price-exchange-1", "price-exchange-3"] {
        assert!(popup.debug_bounds(part).is_some(), "{part}");
    }
}

#[gpui::test]
fn a_failed_exchange_can_be_asked_again_and_starts_no_search(cx: &mut TestAppContext) {
    let orbs = currency("Divine Orb");
    let (overlay, site, _popup) = check_price_of(&orbs, "price_orb_failed", Vec::new(), cx);
    // A new client does not have the prices of the first check.
    let transport: Arc<dyn TradeTransport> = site.clone();
    site.no_exchange.store(true, Ordering::SeqCst);
    cx.update(|cx| cx.set_global(TradeSite::new(transport, Arc::new(WaitClock::default()))));
    press(&orbs, &overlay, cx);
    let mut popup = open_popup(cx);
    assert!(popup.debug_bounds("price-exchange-1").is_none());
    click("price-retry", &mut popup);
    assert!(popup.debug_bounds("price-exchange-1").is_some());
    assert_eq!(site.searches(), [] as [Value; 0]);
}

#[gpui::test]
fn try_again_also_loads_the_leagues_again(cx: &mut TestAppContext) {
    let site = TestSite::default();
    site.has_no_leagues.store(true, Ordering::SeqCst);
    let overlay = TestOverlay::start("price_orb_leagues", cx);
    let orbs = currency("Divine Orb");
    let (site, mut popup) = check_price_on(site, &orbs, &overlay, cx);
    site.has_no_leagues.store(false, Ordering::SeqCst);
    click("price-retry", &mut popup);
    assert!(popup.debug_bounds("price-exchange-1").is_some());
}

#[gpui::test]
fn an_item_that_the_exchange_does_not_have_gets_a_search(cx: &mut TestAppContext) {
    let shards = currency("Mirror Shard");
    let (_overlay, site, mut popup) = check_price_of(&shards, "price_shard", Vec::new(), cx);
    assert_eq!(site.searches().len(), 1);
    assert!(popup.debug_bounds("price-exchange-1").is_none());
    assert!(popup.debug_bounds("price-listing-0").is_some());
}

#[gpui::test]
fn a_unique_item_has_the_price_of_poe_ninja_with_a_link(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price_of(BELT, "price_ninja", Vec::new(), cx);
    assert_eq!(site.searches().len(), 1);
    click("price-ninja", &mut popup);
    let page = "https://poe.ninja/poe1/economy/covens/unique-accessories/headhunter-leather-belt";
    assert_eq!(cx.opened_url().as_deref(), Some(page));
}

/// A Ranger with the item `ring` in each ring slot.
fn build_with_rings(ring: &str) -> String {
    format!(
        "<PathOfBuilding><Build level=\"90\" className=\"Ranger\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"3_30\" classId=\"2\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">{ring}</Item><ItemSet id=\"1\">\
         <Slot name=\"Ring 1\" itemId=\"1\"/><Slot name=\"Ring 2\" itemId=\"1\"/></ItemSet></Items>\
         </PathOfBuilding>"
    )
}

fn import(session: &BuildSession, build: &str) {
    let imported = session.import_build(build);
    assert!(imported.is_ok(), "{imported:?}");
    session.notify_change(ChangeSource::User);
}

/// The change that [`RING`] makes in the build of [`open_build`].
pub(super) const EFFECT: &str = "price-build: Equip in Ring 1 (replacing Old Loop)";

/// Opens a `PoE` 1 build with a ring in each ring slot in a window.
pub(super) fn open_build(overlay: &TestOverlay, cx: &TestAppContext) -> SessionId {
    let (id, session) = overlay.sessions.open(SessionKind::Window, Game::Poe1);
    overlay.sessions.set_window_focused(id);
    let loop_text = "Rarity: RARE\nOld Loop\nIron Ring\n+10 to maximum Life";
    import(&session, &build_with_rings(loop_text));
    cx.run_until_parked();
    id
}

#[gpui::test]
fn a_price_check_shows_the_effect_on_the_open_build(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_build", Vec::new(), cx);
    assert!(popup.debug_bounds(EFFECT).is_none(), "no build is open");

    let id = open_build(&overlay, cx);
    assert!(popup.debug_bounds(EFFECT).is_none(), "the part is closed");
    click("price-build-title", &mut popup);
    assert!(popup.debug_bounds(EFFECT).is_some(), "the build changed");

    let (other, session) = overlay.sessions.open(SessionKind::Window, Game::Poe2);
    overlay.sessions.set_window_focused(other);
    session.notify_change(ChangeSource::User);
    cx.run_until_parked();
    assert!(
        popup.debug_bounds(EFFECT).is_some(),
        "the last window has no build of the game"
    );

    assert!(overlay.sessions.close(&id));
    cx.run_until_parked();
    assert!(popup.debug_bounds(EFFECT).is_none(), "the build closed");
}

#[gpui::test]
fn an_arrow_key_in_a_field_changes_the_search(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_arrow", Vec::new(), cx);
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("up");
    click("price-search", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 2);
    assert_ne!(stats(&searches[0]), stats(&searches[1]));
}

#[gpui::test]
fn a_field_without_a_number_stops_the_search(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_invalid", Vec::new(), cx);
    click("price-min-0", &mut popup);
    popup.simulate_input("o");
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 1);
}

#[gpui::test]
fn search_again_loads_the_leagues_again(cx: &mut TestAppContext) {
    let site = TestSite::default();
    site.has_no_leagues.store(true, Ordering::SeqCst);
    let overlay = TestOverlay::start("price_leagues", cx);
    let (site, mut popup) = check_price_on(site, RING, &overlay, cx);
    assert_eq!(site.searches().len(), 0);
    site.has_no_leagues.store(false, Ordering::SeqCst);
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 1);
    assert!(popup.debug_bounds("price-listing-0").is_some());
}

#[gpui::test]
fn a_league_that_ended_is_not_searched(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("price_ended_league", cx);
    let mut settings = overlay.sessions.overlay();
    settings.set_league(Game::Poe1, Some("Keepers".to_owned()));
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    let (site, _popup) = check_price_on(TestSite::default(), RING, &overlay, cx);
    let requests = site.requests.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(
        requests
            .iter()
            .any(|request| request.url.contains("search/Covens"))
    );
}

/// Clicks the checkbox of the first filter within one frame, so that a field loses the focus only
/// after the click.
fn switch_filter(popup: &mut VisualTestContext) {
    let filter = popup.debug_bounds("price-filter-0");
    let filter = filter.unwrap_or_else(|| unreachable!("the filter"));
    let at = filter.origin + point(px(8.), filter.size.height / 2.);
    let button = MouseButton::Left;
    popup.update(|window, cx| {
        let down = MouseDownEvent {
            button,
            position: at,
            click_count: 1,
            ..MouseDownEvent::default()
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            button,
            position: at,
            click_count: 1,
            ..MouseUpEvent::default()
        };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
        window.draw(cx).clear(cx);
    });
    popup.run_until_parked();
}

#[gpui::test]
fn a_filter_stays_off_after_an_edit(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_off", Vec::new(), cx);
    // Only an active window tells a field that it lost the focus.
    popup.update(|window, _| window.activate_window());
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("50");
    switch_filter(&mut popup);
    click("price-search", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 2);
    let changed = stats(&searches[1]);
    assert!(!changed.contains("50"), "{changed}");
}

#[gpui::test]
fn a_filter_that_is_off_needs_no_number(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_invalid_off", Vec::new(), cx);
    click("price-min-0", &mut popup);
    popup.simulate_input("o");
    switch_filter(&mut popup);
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 2);
}

#[gpui::test]
fn the_popup_closes_when_the_overlay_goes_off(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_overlay_off", Vec::new(), cx);
    click("price-min-0", &mut popup);
    let mut settings = overlay.sessions.overlay();
    settings.set_enabled(false);
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(cx.windows().len(), 0);
}

#[gpui::test]
fn poe_ninja_does_not_load_while_the_league_is_not_known(cx: &mut TestAppContext) {
    let site = TestSite::default();
    site.has_no_leagues.store(true, Ordering::SeqCst);
    let overlay = TestOverlay::start("price_ninja_leagues", cx);
    let (site, mut popup) = check_price_on(site, BELT, &overlay, cx);
    assert!(popup.debug_bounds("price-ninja-loading").is_none());
    site.has_no_leagues.store(false, Ordering::SeqCst);
    click("price-search", &mut popup);
    // Only a price has a link.
    click("price-ninja", &mut popup);
    assert!(cx.opened_url().is_some());
}

#[gpui::test]
fn a_stat_has_a_highest_value(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_max", Vec::new(), cx);
    click("price-max-0", &mut popup);
    popup.simulate_input("77");
    click("price-search", &mut popup);
    let searches = site.searches();
    let changed = stats(&searches[1]);
    assert!(changed.contains("\"max\":77"), "{changed}");
}

#[gpui::test]
fn a_click_on_a_fact_turns_its_filter_off(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price_of(BELT, "price_fact", Vec::new(), cx);
    let corrupted = |search: &Value| search["query"]["filters"]["misc_filters"].to_string();
    let first = corrupted(&site.searches()[0]);
    assert!(first.contains("corrupted"), "{first}");
    click("price-filter-1", &mut popup);
    click("price-search", &mut popup);
    let second = corrupted(&site.searches()[1]);
    assert!(!second.contains("corrupted"), "{second}");
}

#[gpui::test]
fn the_trade_button_opens_the_search(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("price_trade_site", Vec::new(), cx);
    click("price-trade-site", &mut popup);
    let page = cx.opened_url().unwrap_or_default();
    assert!(page.contains("/trade/search/Covens"), "{page}");
}
