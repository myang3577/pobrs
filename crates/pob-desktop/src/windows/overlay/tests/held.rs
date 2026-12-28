//! Tests for the key that the user holds: the game must not see it, and it acts one time.

use std::time::Duration;

use gpui::{TestAppContext, VisualTestContext};
use pob_core::Game;

use super::{CHAT_COMMAND, TestOverlay, overlay_key, wait};

/// The time after which the recording input repeats a key that the user holds.
pub(super) const DELAY: Duration = Duration::from_secs(20);

/// The time between two later repeats.
pub(super) const INTERVAL: Duration = Duration::from_millis(50);

#[gpui::test]
fn each_key_is_released_in_the_game_at_once(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_release", cx);
    overlay.focus(Some(Game::Poe1), cx);
    for key in ["Ctrl+D", "Ctrl+Alt+W", "F5"] {
        // The overlay still does the work of the first key when the user presses the others.
        overlay.press(key, cx);
        assert_eq!(overlay.input.released.take(), [overlay_key(key)]);
    }
    // The game lost the keyboard after the last look at the focus.
    overlay.input.game.set(None);
    overlay.press("F5", cx);
    assert_eq!(overlay.input.released.take(), []);
}

#[gpui::test]
fn a_key_that_the_user_holds_acts_one_time(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_held", cx);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
    for time in [DELAY, INTERVAL, INTERVAL] {
        wait(time, cx);
        overlay.press("F5", cx);
        assert_eq!(overlay.sent(), [[]; 0]);
    }
    assert_eq!(overlay.input.released.take().len(), 4);
    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND], "another key acts at once");
}

#[gpui::test]
fn each_press_of_the_user_acts(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_pressed_again", cx);
    overlay.focus(Some(Game::Poe1), cx);
    for _ in 0..4 {
        overlay.press("F5", cx);
        assert_eq!(overlay.sent(), [CHAT_COMMAND]);
        wait(DELAY / 2, cx);
    }
}

#[gpui::test]
fn the_page_ignores_the_held_key_and_releases_the_key_that_closes_it(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_held_page", cx);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("Shift+Space", cx);
    let Some(window) = cx.windows().first().copied() else {
        unreachable!("the page");
    };
    let mut page = VisualTestContext::from_window(window, cx);
    page.update(|window, _| window.activate_window());
    page.run_until_parked();
    overlay.input.released.take();
    wait(DELAY, cx);
    page.simulate_keystrokes("shift-space");
    assert_eq!(cx.windows().len(), 1);
    assert_eq!(overlay.input.released.take(), []);
    wait(DELAY, cx);
    page.simulate_keystrokes("shift-space");
    assert_eq!(cx.windows().len(), 0);
    assert_eq!(overlay.input.released.take(), [overlay_key("Shift+Space")]);
}
