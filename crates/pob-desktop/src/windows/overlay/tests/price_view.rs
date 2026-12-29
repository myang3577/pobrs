//! Tests for the layout and the parts of the price check.

use std::sync::atomic::Ordering;

use gpui::{KeyUpEvent, Keystroke, Pixels, TestAppContext, VisualTestContext, px, size};

use super::price::{
    BELT, EFFECT, RING, TestSite, check_price, check_price_of, check_price_on, click, open_build,
};
use super::{GAME_LEFT, TestOverlay};

/// The width of the popup.
const WIDTH: Pixels = px(400.);

/// A map with a long mod.
const MAP: &str = "Item Class: Maps\r\nRarity: Rare\r\nVortex Pit\r\nMap (Tier 16)\r\n--------\r\n\
    Map Tier: 16\r\nItem Quantity: +92% (augmented)\r\nItem Rarity: +51% (augmented)\r\n\
    --------\r\nItem Level: 84\r\n--------\r\n\
    Players have 60% less Recovery Rate of Life and Energy Shield\r\n\
    Monsters deal 100% extra Physical Damage as Fire\r\n";

/// Asserts that the space on the left side of `first` is the space on the right side of `last`.
fn assert_same_sides(first: &'static str, last: &'static str, popup: &mut VisualTestContext) {
    let mut bounds = |id| {
        let bounds = popup.debug_bounds(id);
        bounds.unwrap_or_else(|| unreachable!("{id}"))
    };
    let left = bounds(first).left();
    let right = WIDTH - bounds(last).right();
    assert!(left > px(10.), "{first} {left}");
    assert!(
        (left - right).abs() < px(0.5),
        "{first} {left} {last} {right}"
    );
}

/// Presses and releases `key`. GPUI clicks a focused element on the release.
fn press_key(key: &'static str, popup: &mut VisualTestContext) {
    popup.simulate_keystrokes(key);
    let keystroke = Keystroke::parse(key).unwrap_or_else(|_| unreachable!("{key}"));
    popup.simulate_event(KeyUpEvent { keystroke });
}

fn place(overlay: &TestOverlay) -> Option<gpui::Bounds<f64>> {
    overlay.input.window_place.get()
}

#[gpui::test]
fn each_price_check_has_the_height_of_the_game(cx: &mut TestAppContext) {
    let (overlay, _site, popup) = check_price("price_height", Vec::new(), cx);
    let full = place(&overlay);
    assert!(
        full.is_some_and(|place| place.top().abs() < 0.1
            && (place.size.height - 900.0).abs() < 0.1
            && place.left() > GAME_LEFT),
        "{full:?}"
    );
    popup.simulate_resize(size(WIDTH, px(200.)));
    popup.run_until_parked();
    assert_eq!(place(&overlay), full);
}

#[gpui::test]
fn the_trade_site_is_between_the_filters_and_the_listings(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("price_order", Vec::new(), cx);
    let mut bounds = |id| {
        let bounds = popup.debug_bounds(id);
        bounds.unwrap_or_else(|| unreachable!("{id}"))
    };
    let trade = bounds("price-trade-site");
    assert!(bounds("price-filter-0").bottom() <= trade.top());
    assert!(trade.bottom() <= bounds("price-listing-0").top());
}

#[gpui::test]
fn each_row_has_the_same_space_on_both_sides(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price_of(MAP, "price_sides", Vec::new(), cx);
    for (first, last) in [
        ("price-header", "price-header"),
        ("price-filter-1", "price-max-1"),
        ("price-filter-4", "price-max-4"),
        ("price-listing-0", "price-listing-0"),
        ("price-listing-1", "price-listing-1"),
    ] {
        assert_same_sides(first, last, &mut popup);
    }
}

#[gpui::test]
fn the_parts_keep_their_size_in_a_low_game_window(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("price_low", cx);
    overlay.input.game_height.set(200.0);
    let (_site, mut popup) = check_price_on(TestSite::default(), BELT, &overlay, cx);
    let listing = popup.debug_bounds("price-listing-1");
    assert!(
        listing.is_some_and(|listing| listing.top() > px(200.)),
        "the parts scroll"
    );
    let row = popup.debug_bounds("price-ninja");
    assert!(row.is_some_and(|row| row.size.height >= px(44.)), "{row:?}");
    assert_same_sides("price-filter-0", "price-max-0", &mut popup);
}

#[gpui::test]
fn in_your_build_opens_with_the_mouse_and_the_keyboard(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("price_build_part", Vec::new(), cx);
    open_build(&overlay, cx);
    assert!(popup.debug_bounds(EFFECT).is_none(), "it opens closed");
    click("price-build-title", &mut popup);
    assert_same_sides(EFFECT, EFFECT, &mut popup);
    press_key("enter", &mut popup);
    assert!(popup.debug_bounds(EFFECT).is_none());
    press_key("space", &mut popup);
    assert!(popup.debug_bounds(EFFECT).is_some());
}

#[gpui::test]
fn an_item_that_the_data_does_not_have_gets_a_message_and_a_search(cx: &mut TestAppContext) {
    let new = BELT.replace("Headhunter", "Belt of Tomorrow");
    let (_overlay, site, mut popup) = check_price_of(&new, "price_new_item", Vec::new(), cx);
    assert!(popup.debug_bounds("price-new-item").is_some());
    assert_eq!(site.searches().len(), 1);
    assert!(popup.debug_bounds("price-listing-0").is_some());
    popup.simulate_keystrokes("escape");

    let (_overlay, _site, mut popup) = check_price_of(BELT, "price_known_item", Vec::new(), cx);
    assert!(popup.debug_bounds("price-new-item").is_none());
}

#[gpui::test]
fn a_listing_shows_the_item_level_between_the_price_and_the_age(cx: &mut TestAppContext) {
    let (_overlay, _, mut popup) = check_price("listing_columns", Vec::new(), cx);
    let mut bounds = |id: &'static str| {
        let bounds = popup.debug_bounds(id);
        bounds.unwrap_or_else(|| unreachable!("{id}"))
    };
    let row = bounds("price-listing-0");
    let first = bounds("price-listing-0-Item level");
    let second = bounds("price-listing-1-Item level");
    assert!(row.left() < first.left() && first.right() < row.right());
    assert_eq!(first.right(), second.right(), "one column");
}

#[gpui::test]
fn the_same_listings_of_a_seller_are_one_row_with_their_number(cx: &mut TestAppContext) {
    let site = TestSite::default();
    site.has_a_copy.store(true, Ordering::SeqCst);
    let overlay = TestOverlay::start("listing_copies", cx);
    let (_site, mut popup) = check_price_on(site, RING, &overlay, cx);
    let mut bounds = |id| popup.debug_bounds(id);
    let row = bounds("price-listing-0").unwrap_or_else(|| unreachable!("a row"));
    let badge = bounds("price-listing-0-count").unwrap_or_else(|| unreachable!("a badge"));
    let level = bounds("price-listing-0-Item level").unwrap_or_else(|| unreachable!("a level"));
    assert!(badge.right() <= level.left());
    assert!(row.top() <= badge.top() && badge.bottom() <= row.bottom());
    assert!(bounds("price-listing-1").is_some());
    assert!(bounds("price-listing-1-count").is_none());
    assert!(bounds("price-listing-2").is_none());
}
