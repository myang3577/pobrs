//! Tests for the key that the user holds: the game must not see it, and it acts one time.

use std::time::Duration;

use gpui::{TestAppContext, VisualTestContext};
use pob_core::Game;

use super::{CHAT_COMMAND, TestOverlay, overlay_key, wait};
use crate::windows::overlay::FOCUS_INTERVAL;

const REPEAT: Duration = Duration::from_millis(500);

#[gpui::test]
fn each_key_is_released_in_the_game_at_once(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_release", cx);
    overlay.focus(Some(Game::Poe1), cx);
    for key in ["Ctrl+D", "Alt+W", "F5"] {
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
    overlay.input.repeat_time.set(REPEAT);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("F5", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
    let late = Duration::from_millis(499);
    for time in [late, Duration::from_millis(30), late] {
        wait(time, cx);
        overlay.press("F5", cx);
        assert_eq!(overlay.sent(), [[]; 0]);
    }
    assert_eq!(overlay.input.released.take().len(), 4);
    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND], "another key acts at once");
    wait(REPEAT, cx);
    overlay.press("F9", cx);
    assert_eq!(overlay.sent(), [CHAT_COMMAND]);
}

#[gpui::test]
fn the_key_that_opened_the_page_does_not_close_it_while_the_user_holds_it(cx: &mut TestAppContext) {
    let overlay = TestOverlay::start("overlay_held_page", cx);
    overlay.input.repeat_time.set(REPEAT);
    overlay.focus(Some(Game::Poe1), cx);
    overlay.press("Shift+Space", cx);
    let Some(window) = cx.windows().first().copied() else {
        unreachable!("the page");
    };
    let mut page = VisualTestContext::from_window(window, cx);
    page.update(|window, _| window.activate_window());
    page.run_until_parked();
    wait(FOCUS_INTERVAL, cx);
    page.simulate_keystrokes("shift-space");
    assert_eq!(cx.windows().len(), 1);
    wait(REPEAT, cx);
    page.simulate_keystrokes("shift-space");
    assert_eq!(cx.windows().len(), 0);
}
