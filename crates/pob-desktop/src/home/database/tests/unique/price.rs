//! The price of a unique item on poe.ninja, below its name.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui::{TestAppContext, VisualTestContext};
use pob_fixtures::DesktopFixture;
use pob_session::import::TransferError;
use pob_session::poe_ninja::prices::{NinjaAnswer, PoeNinjaPrices, PoeNinjaSource};
use pob_trade::{SystemClock, TradeAnswer, TradeError, TradeRequest, TradeTransport};

use super::{PageTest, open_page};
use crate::atlas::tests::{click, settle};
use crate::dialogs::trade::ninja::NinjaPrices;
use crate::dialogs::trade::site::TradeSite;

/// The trade site with one league.
struct OneLeague;

impl TradeTransport for OneLeague {
    fn send(&self, _: &TradeRequest) -> Result<TradeAnswer, TradeError> {
        Ok(TradeAnswer {
            status: 200,
            headers: Vec::new(),
            body: r#"{"result": [{"id": "Covens", "realm": "pc"}]}"#.to_owned(),
        })
    }
}

/// poe.ninja with the price of one belt.
#[derive(Default)]
struct OneBelt {
    requests: AtomicUsize,
}

impl PoeNinjaSource for OneBelt {
    fn get(&self, url: &str, _: Option<&str>) -> Result<NinjaAnswer, TransferError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let body = if url.ends_with("leagues") {
            r#"[{"id": "Covens", "name": "Covens"}]"#
        } else {
            r#"{"lines": [{"name": "Headhunter", "baseType": "Leather Belt",
                "sparkLine": {"totalChange": -13, "data": [0, -13]}, "chaosValue": 12500,
                "divineValue": 62, "detailsId": "headhunter-leather-belt"}]}"#
        };
        Ok(NinjaAnswer {
            status: 200,
            etag: None,
            body: body.to_owned(),
        })
    }
}

/// Opens the list of the unique items with the prices of `ninja`.
fn open_uniques<'a>(
    label: &str,
    ninja: &Arc<OneBelt>,
    cx: &'a mut TestAppContext,
) -> Option<(PageTest<'a>, DesktopFixture)> {
    let folder = DesktopFixture::new(label).ok()?;
    let prices = PoeNinjaPrices::new(ninja.clone(), Arc::new(SystemClock), folder.root());
    let test = open_page(label, cx)?;
    // In place of the sites without the network.
    test.cx.update(|_, cx| {
        TradeSite::install(Arc::new(OneLeague), cx);
        NinjaPrices::install(Arc::new(prices), cx);
    });
    click(test.cx, "database-category-Uniques");
    Some((test, folder))
}

/// Waits until the page asked for the price of the open entry.
fn wait_for_price(cx: &mut VisualTestContext) {
    settle(cx);
    cx.executor().advance_clock(Duration::from_millis(200));
    settle(cx);
}

#[gpui::test]
fn a_unique_item_shows_its_price_with_a_link(cx: &mut TestAppContext) {
    let ninja = Arc::new(OneBelt::default());
    let Some((mut test, _folder)) = open_uniques("database_price", &ninja, cx) else {
        return;
    };
    test.search("headh");
    wait_for_price(test.cx);
    let bottom = |selector, cx: &mut VisualTestContext| {
        cx.debug_bounds(selector).map(|bounds| bounds.bottom())
    };
    assert_eq!(
        bottom("database-price", test.cx),
        bottom("database-card", test.cx),
        "the price is below the item"
    );
    click(test.cx, "database-price");
    let page = "https://poe.ninja/poe1/economy/covens/unique-accessories/headhunter-leather-belt";
    assert_eq!(test.cx.opened_url().as_deref(), Some(page));

    // An item without a price has no row, and the prices of its type are already there.
    let requests = ninja.requests.load(Ordering::SeqCst);
    test.search("twin buckle");
    wait_for_price(test.cx);
    assert!(test.cx.debug_bounds("database-price").is_none());
    assert_eq!(ninja.requests.load(Ordering::SeqCst), requests);
}

#[gpui::test]
fn only_a_unique_item_asks_for_a_price(cx: &mut TestAppContext) {
    let ninja = Arc::new(OneBelt::default());
    let Some((mut test, _folder)) = open_uniques("database_no_price", &ninja, cx) else {
        return;
    };
    let before = ninja.requests.load(Ordering::SeqCst);
    click(test.cx, "database-category-Bases");
    test.search("leather");
    wait_for_price(test.cx);
    assert!(test.cx.debug_bounds("database-price").is_none());
    assert_eq!(ninja.requests.load(Ordering::SeqCst), before);
}
