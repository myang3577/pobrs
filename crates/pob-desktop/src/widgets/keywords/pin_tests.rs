//! Alt+click on a keyword or on its open popup pins the popup where it is. A pinned popup stays
//! open after Alt is released, a drag moves it inside the window, its links open popups with Alt,
//! and its close button or Alt+Escape closes it.

use gpui::{Bounds, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use super::pin;
use super::test_support::{ALT, bounds, char_point, hold_alt, hover_with_alt, release_alt, settle};
use super::tests::{ONE_AT, TEXT_SIZE, hover_text, open, popups};

/// The keywords of the pinned popups of the window, the last on top.
fn pinned(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        pin::pinned(window, cx)
            .into_iter()
            .map(|popup| popup.id)
            .collect()
    })
}

/// Presses and releases the left button at `at` with Alt held.
fn alt_click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(at, MouseButton::Left, ALT);
    cx.simulate_mouse_up(at, MouseButton::Left, ALT);
    settle(cx);
}

/// Presses and releases the left button at `at`.
fn click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, gpui::Modifiers::default());
    cx.simulate_mouse_up(at, MouseButton::Left, gpui::Modifiers::default());
    settle(cx);
}

/// Pins the popup of `one` in the window text with Alt+click, and returns where its popup was.
fn pin_one(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    hold_alt(cx);
    hover_text(ONE_AT, cx);
    let popup = bounds("keyword-popup-0", cx);
    alt_click(char_point("keyword-text", ONE_AT, px(TEXT_SIZE), cx), cx);
    popup
}

/// Drags the pinned popup at the top from its middle by `by`.
fn drag_pin(by: Point<Pixels>, cx: &mut VisualTestContext) {
    let from = bounds("keyword-pin-0", cx).center();
    let none = gpui::Modifiers::default();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    settle(cx);
    cx.simulate_mouse_move(from + by, MouseButton::Left, none);
    settle(cx);
    cx.simulate_mouse_up(from + by, MouseButton::Left, none);
    settle(cx);
}

#[gpui::test]
fn alt_click_on_a_keyword_pins_its_popup_where_it_was(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    let popup = pin_one(cx);
    assert_eq!(pinned(cx), ["One"]);
    assert!(
        popups(cx).is_empty(),
        "the pinned popup replaces the open one"
    );
    assert_eq!(bounds("keyword-pin-0", cx).origin, popup.origin);

    release_alt(cx);
    assert!(
        cx.debug_bounds("keyword-pin-0").is_some(),
        "the pinned popup stays after Alt is released"
    );
}

#[gpui::test]
fn alt_click_on_an_open_popup_pins_it(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hold_alt(cx);
    hover_text(ONE_AT, cx);
    let title = bounds("keyword-popup-0", cx).origin + point(px(12.), px(10.));
    hover_with_alt(title, cx);
    alt_click(title, cx);
    assert_eq!(pinned(cx), ["One"]);
    assert!(
        popups(cx).is_empty(),
        "the pinned popup replaces the open one"
    );
}

#[gpui::test]
fn dragging_a_pinned_popup_moves_it_inside_the_window(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);
    let before = bounds("keyword-pin-0", cx).origin;
    drag_pin(point(px(40.), px(30.)), cx);
    assert_eq!(
        bounds("keyword-pin-0", cx).origin,
        before + point(px(40.), px(30.))
    );

    drag_pin(point(px(-2000.), px(-2000.)), cx);
    assert_eq!(
        bounds("keyword-pin-0", cx).origin,
        point(px(4.), px(4.)),
        "a drag keeps the popup inside the window"
    );
}

#[gpui::test]
fn the_links_of_a_pinned_popup_open_and_pin_popups_with_alt(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);
    hold_alt(cx);
    let size = cx.update(|_, cx| rubigo::Theme::get(cx).text.small);
    let link = char_point("keyword-pin-0-description", 0, size, cx);
    hover_with_alt(link, cx);
    assert_eq!(popups(cx), ["Two"]);

    alt_click(link, cx);
    assert_eq!(pinned(cx), ["One", "Two"]);
    assert!(
        popups(cx).is_empty(),
        "the pinned popup replaces the open one"
    );
}

#[gpui::test]
fn the_close_button_or_alt_escape_closes_pinned_popups(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);
    click(bounds("keyword-pin-0-close", cx).center(), cx);
    assert!(
        pinned(cx).is_empty(),
        "the close button closes the pinned popup"
    );
    assert!(cx.debug_bounds("keyword-pin-0").is_none());

    pin_one(cx);
    cx.simulate_keystrokes("alt-escape");
    settle(cx);
    assert!(pinned(cx).is_empty(), "Alt+Escape closes the pinned popups");
}
