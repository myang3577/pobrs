//! Tests for the notice that the overlay is on.

use gpui::{TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_session::settings::overlay::OverlayAction;

use super::{TestOverlay, turn_on, wait};
use crate::windows::overlay::FOCUS_INTERVAL;
use crate::windows::overlay::card::NOTICE_TIME;

/// Whether a card is open.
fn is_shown(cx: &TestAppContext) -> bool {
    !cx.windows().is_empty()
}

/// Gives the keyboard to the game `process`, and waits until its notice is gone. Returns whether
/// the game showed one.
fn start_game(overlay: &TestOverlay, process: u32, cx: &mut TestAppContext) -> bool {
    overlay.input.process.set(Some(process));
    overlay.focus(Some(Game::Poe2), cx);
    let shown = is_shown(cx);
    wait(NOTICE_TIME, cx);
    assert!(!is_shown(cx));
    shown
}

#[gpui::test]
fn each_start_of_a_game_tells_one_time_that_the_overlay_is_on(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_live", cx);
    assert!(start_game(&overlay, 1, cx));
    overlay.focus(None, cx);
    assert!(!start_game(&overlay, 1, cx), "the same game");
    assert!(start_game(&overlay, 2, cx), "the game started again");
    assert!(!start_game(&overlay, 1, cx));

    let mut settings = overlay.sessions.overlay();
    settings.set_enabled(false);
    assert!(overlay.sessions.set_overlay(settings).is_ok());
    wait(FOCUS_INTERVAL, cx);
    assert!(!is_shown(cx));
    turn_on(&overlay.sessions);
    assert!(start_game(&overlay, 2, cx), "the overlay went on again");
}

#[gpui::test]
fn the_live_notice_takes_no_key_and_no_keyboard(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_live_keys", cx);
    overlay.input.process.set(Some(1));
    overlay.focus(Some(Game::Poe2), cx);
    assert!(!overlay.keys().contains(&"Esc".to_owned()));
    let Some(window) = cx.windows().first().copied() else {
        unreachable!("the notice");
    };
    let mut notice = VisualTestContext::from_window(window, cx);
    assert!(!notice.update(|window, _| window.is_window_active()));
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [super::CHAT_COMMAND]);
    assert_eq!(overlay.input.mouse_passes.borrow().len(), 1);
    assert!(!overlay.input.watches_clicks.get());
}

#[gpui::test]
fn the_live_notice_shows_only_at_its_last_place(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_live_place", cx);
    overlay.input.process.set(Some(1));
    overlay.focus(Some(Game::Poe2), cx);
    let place = overlay.input.window_place.get();
    assert_eq!(*overlay.input.shown_at.borrow(), [place]);
    let low = overlay.input.game_height.get() / 4.0;
    assert!(
        place.is_some_and(|place| place.size.height < low),
        "the window has the height of the notice: {place:?}"
    );
}

#[gpui::test]
fn a_game_that_loses_the_keyboard_shows_the_notice_again(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_live_left", cx);
    overlay.input.process.set(Some(1));
    overlay.focus(Some(Game::Poe2), cx);
    overlay.focus(None, cx);
    wait(FOCUS_INTERVAL, cx);
    assert!(!is_shown(cx));
    assert!(start_game(&overlay, 1, cx));
    assert!(!start_game(&overlay, 1, cx));
}

#[gpui::test]
fn the_live_notice_shows_only_the_keys_that_work(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_live_refused", cx);
    let price = overlay.sessions.overlay().key(OverlayAction::CheckPrice);
    overlay.input.refused_keys.borrow_mut().push(price);
    overlay.input.process.set(Some(1));
    overlay.focus(Some(Game::Poe2), cx);
    let Some(window) = cx.windows().first().copied() else {
        unreachable!("the notice");
    };
    let mut notice = VisualTestContext::from_window(window, cx);
    assert!(notice.debug_bounds("live-key: Ctrl+D").is_none());
    assert!(notice.debug_bounds("live-key: Shift+Space").is_some());
}
