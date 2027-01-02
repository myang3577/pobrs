//! The filters of the price popup, and the search that they change.

use std::sync::atomic::Ordering;

use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, TestAppContext,
    VisualTestContext, point, px,
};
use pob_core::Game;
use serde_json::{Value, json};

use super::TestOverlay;
use super::price::{
    BELT, RING, TestSite, answer, check_price, check_price_in, check_price_of, check_price_on,
    click, stats,
};

/// Clicks the checkbox of the first filter within one frame, so that a field loses the focus only
/// after the click.
fn switch_filter(popup: &mut VisualTestContext) {
    click_in_one_frame("price-filter-0", popup);
    popup.run_until_parked();
}

/// Clicks the left part of `id`, and does not wait for the work that the click starts.
fn click_in_one_frame(id: &'static str, popup: &mut VisualTestContext) {
    let bounds = popup.debug_bounds(id);
    let bounds = bounds.unwrap_or_else(|| unreachable!("{id}"));
    let at = bounds.origin + point(px(8.), bounds.size.height / 2.);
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
fn the_first_arrow_key_in_an_empty_field_copies_the_other_value(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_arrow_max", Vec::new(), cx);
    popup.update(|window, _| window.activate_window());
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("100");
    click("price-max-0", &mut popup);
    popup.simulate_keystrokes("down");
    click("price-search", &mut popup);
    let changed = stats(&site.searches()[1]);
    assert!(changed.contains("\"min\":100,\"max\":100"), "{changed}");
}

#[gpui::test]
fn a_fact_without_a_value_is_off(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("price_empty_fact", Vec::new(), cx);
    popup.update(|window, _| window.activate_window());
    let is_on = |popup: &mut VisualTestContext| popup.debug_bounds("price-fact-on-3").is_some();
    click("price-min-3", &mut popup);
    popup.simulate_input("8");
    assert!(is_on(&mut popup), "a new item level");
    popup.simulate_keystrokes("cmd-a ctrl-a backspace");
    click("price-filter-3", &mut popup);
    assert!(!is_on(&mut popup), "a click after the value is gone");
    click("price-min-3", &mut popup);
    popup.simulate_input("8");
    popup.simulate_keystrokes("backspace");
    assert!(!is_on(&mut popup), "a digit that is gone again");
    popup.simulate_input("80");
    click("price-min-0", &mut popup);
    click("price-filter-3", &mut popup);
    assert!(!is_on(&mut popup), "off by the user");
    click("price-min-3", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a backspace");
    assert!(!is_on(&mut popup), "a value that the user deletes");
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
fn a_wrong_value_before_the_leagues_load_does_not_end_the_search(cx: &mut TestAppContext) {
    let site = TestSite::default();
    site.has_no_leagues.store(true, Ordering::SeqCst);
    let overlay = TestOverlay::start("price_invalid_leagues", cx);
    let (site, mut popup) = check_price_on(site, RING, &overlay, cx);
    site.has_no_leagues.store(false, Ordering::SeqCst);
    click("price-min-0", &mut popup);
    popup.simulate_input("o");
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 0);
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("50");
    click("price-search", &mut popup);
    assert_eq!(site.searches().len(), 1);
}

/// Clicks the slider of the first filter at `part` of its width.
fn slide_to(part: f32, popup: &mut VisualTestContext) {
    let track = popup.debug_bounds("price-slider-track-0");
    let track = track.unwrap_or_else(|| unreachable!("the slider"));
    let at = track.origin + point(track.size.width * part, track.size.height / 2.);
    popup.simulate_click(at, Modifiers::default());
}

#[gpui::test]
fn a_slider_changes_the_minimum_and_waits_for_a_search(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_slider", Vec::new(), cx);
    slide_to(0., &mut popup);
    assert_eq!(site.searches().len(), 1, "a slider sends nothing");
    click("price-search", &mut popup);
    let changed = stats(&site.searches()[1]);
    assert!(changed.contains("\"min\":35"), "{changed}");
}

#[gpui::test]
fn a_slider_starts_from_the_value_of_the_field(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_slider_field", Vec::new(), cx);
    popup.update(|window, _| window.activate_window());
    slide_to(0., &mut popup);
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("50");
    popup.simulate_keystrokes("enter");
    slide_to(0.99, &mut popup);
    popup.simulate_keystrokes("left");
    click("price-search", &mut popup);
    let changed = stats(&site.searches()[1]);
    assert!(changed.contains("\"min\":69"), "{changed}");
}

#[gpui::test]
fn a_slider_follows_a_value_that_the_checkbox_reads(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_slider_read", Vec::new(), cx);
    popup.update(|window, _| window.activate_window());
    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("cmd-a ctrl-a");
    popup.simulate_input("50");
    switch_filter(&mut popup);
    slide_to(0.99, &mut popup);
    // Without another change, the search is the first one, which the popup still has.
    click("price-filter-1", &mut popup);
    click("price-search", &mut popup);
    let changed = stats(&site.searches()[1]);
    assert!(changed.contains("\"min\":70"), "{changed}");
}

#[gpui::test]
fn a_slider_turns_its_filter_on(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_slider_on", Vec::new(), cx);
    switch_filter(&mut popup);
    slide_to(0.5, &mut popup);
    click("price-search", &mut popup);
    let changed = stats(&site.searches()[1]);
    assert!(changed.contains("pseudo_total_life"), "{changed}");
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
fn a_fact_has_the_icon_of_its_orb(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price("price_icon", Vec::new(), cx);
    assert!(
        popup.debug_bounds("price-fact-icon-4").is_some(),
        "Vaal Orb"
    );
    let level = popup.debug_bounds("price-fact-icon-3");
    assert!(level.is_none(), "an item level has no icon");
}

#[gpui::test]
fn the_text_for_no_result_stays_until_the_next_search(cx: &mut TestAppContext) {
    let answers = vec![answer(200, &json!({ "id": "q", "total": 0, "result": [] }))];
    let (_overlay, _site, mut popup) = check_price("price_nothing", answers, cx);
    assert!(popup.debug_bounds("Nothing matches").is_some());
    click("price-filter-0", &mut popup);
    click("price-filter-1", &mut popup);
    assert!(popup.debug_bounds("Nothing matches").is_some());
}

#[gpui::test]
fn the_base_of_an_item_has_its_own_search(cx: &mut TestAppContext) {
    let (_overlay, site, mut popup) = check_price("price_base", Vec::new(), cx);
    let kind = |search: &Value| search["query"]["type"].clone();
    assert_eq!(kind(&site.searches()[0]), Value::Null);

    click("price-min-0", &mut popup);
    popup.simulate_keystrokes("secondary-a");
    popup.simulate_input("50");
    click("price-search", &mut popup);
    click("price-search-base", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 3, "the base is searched at once");
    assert_eq!(kind(&searches[2]), "Ruby Ring");
    assert!(popup.debug_bounds("price-listing-0").is_some());

    // The stats keep the edit, and their search has its answer from before.
    click("price-search-stats", &mut popup);
    assert_eq!(site.searches().len(), 3);
    assert!(popup.debug_bounds("price-listing-0").is_some());
    click("price-filter-3", &mut popup);
    click("price-search", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 4);
    let edited = stats(&searches[3]);
    assert!(edited.contains("\"min\":50"), "{edited}");
}

#[gpui::test]
fn the_base_of_a_tablet_has_its_own_search(cx: &mut TestAppContext) {
    let tablet = "Item Class: Tablet\r\nRarity: Magic\r\nBreeding Delirium Tablet\r\n\
        --------\r\nItem Level: 80\r\n--------\r\n{ Implicit Modifier }\r\n\
        Adds a Mirror of Delirium to a Map\r\n10 uses remaining\r\n--------\r\n\
        { Prefix Modifier \"Breeding\" }\r\n7(4-10)% increased Pack Size in Map";
    let overlay = TestOverlay::start("price_tablet", cx);
    let site = TestSite::with_answers(Vec::new());
    let (site, mut popup) = check_price_in(Game::Poe2, site, tablet, &overlay, cx);
    let searched_stats = |search: &Value| search["query"]["stats"][0]["filters"].clone();
    let count = |search: &Value| searched_stats(search).as_array().map(Vec::len);
    assert_eq!(count(&site.searches()[0]), Some(2));

    click("price-search-base", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 2);
    assert_eq!(count(&searches[1]), Some(1), "only the uses");

    // Without the uses. Without the pack size, the search would be the one of the base.
    click("price-search-stats", &mut popup);
    click("price-filter-0", &mut popup);
    click("price-search", &mut popup);
    let searches = site.searches();
    assert_eq!(searches.len(), 3, "the stats show again");
    assert_eq!(count(&searches[2]), Some(1), "only the pack size");
    assert_ne!(searched_stats(&searches[2]), searched_stats(&searches[1]));
}

#[gpui::test]
fn a_unique_item_has_one_search(cx: &mut TestAppContext) {
    let (_overlay, _site, mut popup) = check_price_of(BELT, "price_no_base", Vec::new(), cx);
    assert!(popup.debug_bounds("price-search-base").is_none());
}

#[gpui::test]
fn the_answer_of_the_search_before_does_not_replace_the_listings(cx: &mut TestAppContext) {
    let found = json!({ "id": "stats", "total": 48, "result": ["a", "b"] });
    let nothing = json!({ "id": "base", "total": 0, "result": [] });
    let answers = vec![answer(200, &found), answer(200, &nothing)];
    let (_overlay, _site, mut popup) = check_price("price_base_late", answers, cx);
    click_in_one_frame("price-search-base", &mut popup);
    click_in_one_frame("price-search-stats", &mut popup);
    popup.run_until_parked();
    assert!(popup.debug_bounds("price-listing-0").is_some());
}
