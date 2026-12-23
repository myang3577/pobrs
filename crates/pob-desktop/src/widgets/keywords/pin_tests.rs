//! Alt+click on a keyword or on its open popup pins the popup where it is. A pinned popup stays
//! open after Alt is released, a drag moves it inside the window, its links open popups with Alt,
//! and its close button, a tap of Alt, or Alt+Escape closes it. A tap of Alt on a keyword pins its
//! popup too. A press on a popup is not a press
//! outside of the popover under it.

use gpui::{Bounds, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use super::test_support::{
    ALT, NOT_A_TAP, bounds, char_point, hold_alt, hover_with_alt, release_alt, settle,
};
use super::tests::{AND_AT, ONE_AT, TEXT_SIZE, hover_text, open, popups};
use super::{TooltipLock, pin};

/// The keywords of the pinned popups of the window, the last on top.
fn pinned(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| {
        pin::pinned(window, cx)
            .into_iter()
            .map(|popup| popup.id)
            .collect()
    })
}

/// Moves the pointer to `at` without Alt.
fn hover(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_move(at, None, gpui::Modifiers::default());
    settle(cx);
}

/// Presses and releases Alt.
fn tap_alt(cx: &mut VisualTestContext) {
    hold_alt(cx);
    release_alt(cx);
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

#[gpui::test]
fn a_tap_of_alt_closes_all_pinned_popups(cx: &mut TestAppContext) {
    let Some((view, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    let link = pinned_link(cx);
    hover_with_alt(link, cx);
    alt_click(link, cx);
    release_alt(cx);
    assert_eq!(
        pinned(cx),
        ["One", "Two"],
        "the hold that pinned the popups is not a tap"
    );
    hold_alt(cx);
    release_alt(cx);
    assert!(pinned(cx).is_empty(), "a tap closes the pinned popups");
    assert!(
        !cx.update(|window, cx| super::state::is_inspecting(window, cx)),
        "the tap ends the inspection"
    );

    pin_one(cx);
    release_alt(cx);
    hover(pinned_link(cx), cx);
    tap_alt(cx);
    assert_eq!(
        pinned(cx),
        ["One", "Two"],
        "a tap with the pointer on a link pins its popup too"
    );
    hover_text(AND_AT, cx);
    tap_alt(cx);
    assert!(pinned(cx).is_empty(), "a tap on no keyword closes them all");

    pin_one(cx);
    release_alt(cx);
    view.update_in(cx, |view, window, cx| view.focus_input(window, cx));
    settle(cx);
    hold_alt(cx);
    release_alt(cx);
    assert!(
        pinned(cx).is_empty(),
        "a tap closes them while a text input has the focus"
    );
}

#[gpui::test]
fn a_tap_of_alt_on_a_keyword_pins_its_popup_and_a_second_tap_closes_it(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hover(char_point("keyword-text", ONE_AT, px(TEXT_SIZE), cx), cx);
    tap_alt(cx);
    assert_eq!(pinned(cx), ["One"]);
    assert!(popups(cx).is_empty(), "the pinned popup is the only one");

    let before = bounds("keyword-pin-0", cx).origin;
    cx.simulate_mouse_move(
        before + point(px(-1.), px(-1.)),
        MouseButton::Left,
        gpui::Modifiers::default(),
    );
    settle(cx);
    assert_eq!(
        bounds("keyword-pin-0", cx).origin,
        before,
        "a tap starts no drag"
    );

    hover(char_point("keyword-text", ONE_AT, px(TEXT_SIZE), cx), cx);
    tap_alt(cx);
    assert!(pinned(cx).is_empty(), "a second tap closes it");
}

#[gpui::test]
fn a_tap_after_a_key_press_still_pins_the_keyword_under_the_pointer(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    hover(char_point("keyword-text", ONE_AT, px(TEXT_SIZE), cx), cx);
    cx.simulate_keystrokes("x");
    tap_alt(cx);
    assert_eq!(pinned(cx), ["One"]);
}

#[gpui::test]
fn a_tap_on_a_tooltip_that_still_loads_keeps_the_pinned_popups(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);
    hover_text(AND_AT, cx);
    let mut loading = TooltipLock::<()>::default();
    hold_alt(cx);
    cx.update(|window, cx| assert!(loading.sync(window, cx, || Some(())).locked));
    release_alt(cx);
    assert_eq!(pinned(cx), ["One"]);
}

#[gpui::test]
fn a_hold_of_alt_that_is_not_a_tap_keeps_pinned_popups(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);

    hold_alt(cx);
    cx.executor().advance_clock(NOT_A_TAP);
    release_alt(cx);
    assert_eq!(pinned(cx), ["One"], "a long hold");

    hold_alt(cx);
    cx.deactivate_window();
    cx.update(|window, _| window.activate_window());
    settle(cx);
    release_alt(cx);
    assert_eq!(pinned(cx), ["One"], "a hold with a switch of the window");

    hold_alt(cx);
    alt_click(point(px(300.), px(300.)), cx);
    release_alt(cx);
    assert_eq!(pinned(cx), ["One"], "a hold with a click");

    hold_alt(cx);
    cx.simulate_keystrokes("alt-x");
    release_alt(cx);
    assert_eq!(pinned(cx), ["One"], "a hold with a key");
}

/// The point on the first link of the pinned popup at the top.
fn pinned_link(cx: &mut VisualTestContext) -> Point<Pixels> {
    let size = cx.update(|_, cx| rubigo::Theme::get(cx).text.small);
    char_point("keyword-pin-0-description", 0, size, cx)
}

#[gpui::test]
fn alt_opens_the_pinned_link_under_the_pointer_on_the_next_move(cx: &mut TestAppContext) {
    let Some((_, cx)) = open(cx) else {
        return;
    };
    pin_one(cx);
    release_alt(cx);
    let link = pinned_link(cx);
    cx.simulate_mouse_move(link, None, gpui::Modifiers::default());
    settle(cx);
    hold_alt(cx);
    hover_with_alt(link + point(px(1.), px(0.)), cx);
    assert_eq!(
        popups(cx),
        ["Two"],
        "the pointer was on the link before Alt"
    );

    cx.executor().advance_clock(NOT_A_TAP);
    release_alt(cx);
    hold_alt(cx);
    hover_with_alt(link + point(px(2.), px(0.)), cx);
    assert_eq!(
        popups(cx),
        ["Two"],
        "Alt was released and held again on the link"
    );
}

#[gpui::test]
fn presses_on_popups_are_not_presses_outside_of_a_popover(cx: &mut TestAppContext) {
    let Some((view, cx)) = open(cx) else {
        return;
    };
    let outside =
        |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.outside_presses.get());
    pin_one(cx);
    let after_pin = outside(cx);

    hover_text(AND_AT, cx);
    hover_text(ONE_AT, cx);
    let open_popup = bounds("keyword-popup-0", cx).origin + point(px(12.), px(10.));
    hover_with_alt(open_popup, cx);
    alt_click(open_popup, cx);
    assert_eq!(
        pinned(cx),
        ["One"],
        "the open popup of One pins over the pinned one"
    );
    let link = pinned_link(cx);
    hover_with_alt(link, cx);
    alt_click(link, cx);
    assert_eq!(pinned(cx), ["One", "Two"]);
    release_alt(cx);
    drag_pin(point(px(30.), px(20.)), cx);
    click(bounds("keyword-pin-1-close", cx).center(), cx);
    assert_eq!(pinned(cx), ["Two"], "the close button of One closes it");
    assert_eq!(
        outside(cx),
        after_pin,
        "no press on a popup counts as outside"
    );
}
