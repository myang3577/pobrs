//! Tests for the card over the game.

use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use pob_core::Game;

use super::{CHAT_COMMAND, GAME_LEFT, TestOverlay, close_by_the_system, wait, wait_for_the_copy};
use crate::windows::overlay::FOCUS_INTERVAL;
use crate::windows::overlay::card::NOTICE_TIME;

/// The number of windows. No test opens a window of the app.
fn cards(cx: &TestAppContext) -> usize {
    cx.windows().len()
}

/// The window of the open card.
fn card(cx: &mut TestAppContext) -> Option<VisualTestContext> {
    let window = cx.windows().into_iter().next()?;
    Some(VisualTestContext::from_window(window, cx))
}

/// An overlay in a game that has not the permission to send keys, with its card open.
fn open_card(label: &str, cx: &mut TestAppContext) -> (TestOverlay, VisualTestContext) {
    let overlay = TestOverlay::start(label, cx);
    overlay.input.permitted.set(false);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("F5", cx);
    let card = card(cx).unwrap_or_else(|| unreachable!("the card"));
    (overlay, card)
}

/// Moves the mouse over the card. The place on the screen changes with `cursor`.
fn move_in_card(overlay: &TestOverlay, cursor: f64, card: &mut VisualTestContext) {
    overlay.input.cursor.set(point(GAME_LEFT + cursor, 450.0));
    card.simulate_mouse_move(point(px(20.), px(20.)), None, Modifiers::default());
}

#[gpui::test]
fn a_key_on_no_item_shows_a_notice_that_goes_away(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_notice", cx);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("Ctrl+Alt+W", cx);
    wait_for_the_copy(cx);
    wait(FOCUS_INTERVAL, cx);
    let mut notice = card(cx).unwrap_or_else(|| unreachable!("the notice"));
    assert!(!overlay.keys().contains(&"Esc".to_owned()));
    move_in_card(&overlay, 350.0, &mut notice);
    assert!(!notice.update(|window, _| window.is_window_active()));
    wait(NOTICE_TIME, cx);
    assert!(card(cx).is_none());
    assert_eq!(overlay.input.focused_again.get(), 0);
}

#[gpui::test]
fn a_press_without_the_permission_shows_a_card_and_sends_nothing(cx: &mut TestAppContext) {
    let (overlay, mut card) = open_card("overlay_permission", cx);
    assert_eq!(overlay.sent(), [[]; 0]);
    assert_eq!(overlay.input.asked.get(), 0, "not before the user agrees");
    let button = card.debug_bounds("overlay-open-settings");
    let button = button.unwrap_or_else(|| unreachable!("the button"));
    card.simulate_click(button.center(), Modifiers::default());
    assert_eq!(overlay.input.asked.get(), 1);
    assert_eq!(cards(cx), 0);

    overlay.input.permitted.set(true);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
}

#[gpui::test]
fn the_card_has_the_size_of_its_content_beside_the_cursor(cx: &mut TestAppContext) {
    let (overlay, _card) = open_card("overlay_card_size", cx);
    let place = overlay.input.window_place.get();
    let place = place.unwrap_or_else(|| unreachable!("the place"));
    assert!((place.left() - GAME_LEFT - 324.0).abs() < 0.1);
    assert!((f64::midpoint(place.top(), place.bottom()) - 450.0).abs() < 1.0);
    assert!(place.size.width <= 400.0);
    assert!((60.0..300.0).contains(&place.size.height), "{place:?}");
}

#[gpui::test]
fn the_card_takes_the_keyboard_only_after_the_mouse_moves_into_it(cx: &mut TestAppContext) {
    let (overlay, mut card) = open_card("overlay_card_focus", cx);
    assert!(overlay.keys().contains(&"Esc".to_owned()));
    move_in_card(&overlay, 300.0, &mut card);
    assert!(!card.update(|window, _| window.is_window_active()));
    move_in_card(&overlay, 350.0, &mut card);
    assert!(card.update(|window, _| window.is_window_active()));

    // macOS still names the game.
    overlay.input.permitted.set(true);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [[]; 0]);
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(overlay.keys(), [""; 0]);

    card.simulate_keystrokes("escape");
    assert_eq!(cards(cx), 0);
    assert_eq!(overlay.input.focused_again.get(), 1);
    wait(FOCUS_INTERVAL, cx);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
}

#[gpui::test]
fn a_close_by_the_system_gives_the_keyboard_back_to_the_game(cx: &mut TestAppContext) {
    let (overlay, mut card) = open_card("overlay_card_system_close", cx);
    move_in_card(&overlay, 350.0, &mut card);
    close_by_the_system(&mut card);
    assert_eq!(cards(cx), 0);
    overlay.assert_game_has_keyboard(cx);
}

#[gpui::test]
fn a_close_by_the_system_leaves_the_keyboard_where_it_is(cx: &mut TestAppContext) {
    let (overlay, mut card) = open_card("overlay_card_system_close_unfocused", cx);
    close_by_the_system(&mut card);
    assert_eq!(cards(cx), 0);
    assert_eq!(overlay.input.focused_again.get(), 0);
    assert!(!overlay.keys().contains(&"Esc".to_owned()));
}

#[gpui::test]
fn escape_in_the_game_closes_the_card(cx: &mut TestAppContext) {
    let (overlay, _card) = open_card("overlay_card_escape", cx);
    overlay.event_escape(cx);
    assert_eq!(cards(cx), 0);
    assert_eq!(overlay.input.focused_again.get(), 0, "the game kept it");
    assert!(!overlay.keys().contains(&"Esc".to_owned()));
}

#[gpui::test]
fn a_click_outside_the_card_closes_it(cx: &mut TestAppContext) {
    let (overlay, _card) = open_card("overlay_card_click", cx);
    overlay.click(350.0, 450.0, cx);
    assert_eq!(cards(cx), 1);
    overlay.click(1500.0, 450.0, cx);
    assert_eq!(cards(cx), 0);
    assert!(!overlay.input.watches_clicks.get());
}

#[gpui::test]
fn the_card_closes_when_another_app_has_the_keyboard(cx: &mut TestAppContext) {
    let (overlay, _card) = open_card("overlay_card_left", cx);
    overlay.focus(None, cx);
    assert_eq!(
        cx.windows().len(),
        1,
        "the keyboard can be between two windows"
    );
    wait(FOCUS_INTERVAL, cx);
    assert_eq!(cards(cx), 0);
}

#[gpui::test]
fn a_notice_does_not_open_over_another_app(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_notice_left", cx);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("Ctrl+Alt+W", cx);
    overlay.input.game.set(None);
    wait_for_the_copy(cx);
    assert_eq!(cards(cx), 0);
}

#[gpui::test]
fn a_new_card_replaces_the_open_card(cx: &mut TestAppContext) {
    let (overlay, _card) = open_card("overlay_card_replaced", cx);
    overlay.press("F5", cx);
    overlay.press("Ctrl+Alt+W", cx);
    assert_eq!(cards(cx), 1);
}
