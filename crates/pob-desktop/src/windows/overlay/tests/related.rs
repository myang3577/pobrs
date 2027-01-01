//! Tests for the related items beside a price check.

use std::sync::Arc;
use std::time::Duration;

use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, point, px};
use pob_core::Game;
use serde_json::{Value, json};

use super::price::{
    BELT, TestSite, answer, check_price, check_price_in, check_price_of, click, currency,
    open_popup, press,
};
use super::{GAME_LEFT, TestOverlay, wait};

/// The width of a price check, without and with related items.
const WIDTH: f64 = 400.0;
const FULL_WIDTH: f64 = 700.0;

fn bounds(id: &'static str, popup: &mut VisualTestContext) -> Bounds<Pixels> {
    let bounds = popup.debug_bounds(id);
    bounds.unwrap_or_else(|| unreachable!("{id}"))
}

fn width(overlay: &TestOverlay) -> f64 {
    let place = overlay.input.window_place.get();
    place.map_or(0.0, |place| place.size.width)
}

#[gpui::test]
fn an_item_of_a_group_shows_the_group_with_prices(cx: &mut TestAppContext) {
    let orbs = currency("Orb of Chance");
    let (overlay, site, mut popup) = check_price_of(&orbs, "related_orb", Vec::new(), cx);
    assert!((width(&overlay) - FULL_WIDTH).abs() < 0.1);
    for part in [
        "price-header",
        "related: Orb of Chance",
        "related-price: Orb of Chance",
        "related: Headhunter",
        "related-price: Headhunter",
    ] {
        assert!(popup.debug_bounds(part).is_some(), "{part}");
    }
    assert!(
        popup.debug_bounds("related-price: The Squire").is_none(),
        "poe.ninja has no price of it"
    );
    assert!(
        bounds("related: Orb of Chance", &mut popup).bottom()
            <= bounds("related: Headhunter", &mut popup).top()
    );
    assert!(
        bounds("related: Headhunter", &mut popup).bottom()
            <= bounds("related: Mageblood", &mut popup).top(),
        "the most expensive drop is first"
    );
    assert_eq!(site.searches(), [] as [Value; 0]);
}

#[gpui::test]
fn an_item_without_a_group_has_no_related_items(cx: &mut TestAppContext) {
    let (overlay, _site, mut popup) = check_price("related_none", Vec::new(), cx);
    assert!(popup.debug_bounds("related-items").is_none());
    assert!((width(&overlay) - WIDTH).abs() < 0.1);
    popup.simulate_keystrokes("escape");

    let (_overlay, _site, mut popup) = check_price_of(BELT, "related_drop", Vec::new(), cx);
    assert!(
        popup.debug_bounds("related-items").is_none(),
        "a drop opens no group"
    );
}

#[gpui::test]
fn the_price_stays_next_to_the_item_on_both_sides(cx: &mut TestAppContext) {
    let orbs = currency("Orb of Chance");
    for (label, cursor, is_on_left) in [
        ("related_stash", 100.0, false),
        ("related_inventory", 1500.0, true),
    ] {
        let overlay = TestOverlay::start(label, cx);
        overlay.input.cursor.set(point(GAME_LEFT + cursor, 450.0));
        let site = TestSite::default();
        let (_site, mut popup) = check_price_in(Game::Poe1, site, &orbs, &overlay, cx);
        let price = bounds("price-header", &mut popup);
        let related = bounds("related-items", &mut popup);
        assert!(
            (related.size.width - px(300.)).abs() < px(2.),
            "{related:?}"
        );
        assert_eq!(related.right() <= price.left(), is_on_left, "{label}");
        assert_eq!(price.right() <= related.left(), !is_on_left, "{label}");
        popup.simulate_keystrokes("escape");
    }
}

/// Opens the price check of a key of the Arbiter of Ash.
fn check_key(
    label: &str,
    site: TestSite,
    cx: &mut TestAppContext,
) -> (TestOverlay, Arc<TestSite>, VisualTestContext) {
    let overlay = TestOverlay::start(label, cx);
    let key = currency("Ancient Crisis Fragment");
    let (site, popup) = check_price_in(Game::Poe2, site, &key, &overlay, cx);
    (overlay, site, popup)
}

#[gpui::test]
fn an_unidentified_drop_has_its_own_price(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_key("related_hidden", TestSite::default(), cx);
    let searches = site.searches();
    let level_of = |name: &str| {
        let mut queries = searches.iter().map(|search| &search["query"]);
        let query = queries.find(|query| query["name"] == name);
        query.map(|query| query["filters"]["type_filters"]["filters"]["ilvl"]["min"].clone())
    };
    assert_eq!(searches.len(), 2);
    assert_eq!(level_of("Prism of Belief"), Some(json!(84)));
    assert_eq!(level_of("Morior Invictus"), Some(Value::Null));
    let drop = bounds("related: Prism of Belief", &mut popup);
    let price = bounds("related-unidentified-price: Prism of Belief", &mut popup);
    assert!(drop.top() < price.top() && price.bottom() <= drop.bottom());
    let other = "related-unidentified-price: Morior Invictus";
    assert!(popup.debug_bounds(other).is_some());
    let first = bounds("related: Arbiter's Ignition", &mut popup);
    assert!(drop.bottom() <= first.top());
    let without = "related-unidentified-price: Arbiter's Ignition";
    assert!(popup.debug_bounds(without).is_none());
}

#[gpui::test]
fn the_price_of_an_unidentified_drop_stays_for_half_an_hour(cx: &mut TestAppContext) {
    let (overlay, site, mut popup) = check_key("related_age", TestSite::default(), cx);
    popup.simulate_keystrokes("escape");
    for (minutes, searches) in [(29, 2), (2, 4)] {
        wait(Duration::from_mins(minutes), cx);
        press(&currency("Ancient Crisis Fragment"), &overlay, cx);
        assert_eq!(site.searches().len(), searches, "{minutes} more minutes");
        let mut popup = open_popup(cx);
        let price = "related-unidentified-price: Morior Invictus";
        assert!(popup.debug_bounds(price).is_some());
        popup.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn a_refused_search_leaves_the_other_prices(cx: &mut TestAppContext) {
    let refused = || answer(403, &Value::Null);
    let site = TestSite::with_answers(vec![refused(), refused()]);
    let (_overlay, _site, mut popup) = check_key("related_refused", site, cx);
    let price = "related-unidentified-price: Prism of Belief";
    assert!(popup.debug_bounds(price).is_none());
    assert!(popup.debug_bounds("related: Prism of Belief").is_some());
}

#[gpui::test]
fn the_related_items_open_after_the_choice_of_a_unique_item(cx: &mut TestAppContext) {
    let robe = "Item Class: Body Armours\r\nRarity: Unique\r\nSimple Robe\r\n--------\r\n\
        Item Level: 84\r\n--------\r\nUnidentified\r\n";
    let (overlay, _site, mut popup) = check_price_of(robe, "related_choice", Vec::new(), cx);
    assert!((width(&overlay) - WIDTH).abs() < 0.1);
    // The first one is Skin of the Lords, which opens no group.
    click("price-unique-1", &mut popup);
    popup.run_until_parked();
    assert!(popup.debug_bounds("related-items").is_some());
    assert!((width(&overlay) - FULL_WIDTH).abs() < 0.1);
}
