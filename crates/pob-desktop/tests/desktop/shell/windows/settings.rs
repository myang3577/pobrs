//! The zoom and the place of the window, which the settings keep for the next launch.

use std::time::Duration;

use gpui::{TestAppContext, VisualTestContext, px, size};
use pob_core::Game;
use pob_desktop::StartupBuild;
use pob_session::Sessions;

use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_both_games};

/// Opens a window with a new build. `None` fails the test in [`new_fixture`].
fn open_window<'a>(
    label: &str,
    cx: &'a mut TestAppContext,
) -> Option<(Sessions, &'a mut VisualTestContext)> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    let sessions = init_app(&fixture, data_dir, offline(), cx);
    let (_, _, cx) = open_app_window(Game::Poe1, StartupBuild::New, cx);
    Some((sessions, cx))
}

#[gpui::test]
fn the_zoom_keys_step_and_keep_the_size(cx: &mut TestAppContext) {
    let Some((sessions, cx)) = open_window("app_zoom", cx) else {
        return;
    };
    let mut press = |key: &str| {
        cx.simulate_keystrokes(&format!("secondary-{key}"));
        sessions.zoom_percent()
    };
    assert_eq!([press("="), press("+"), press("-")], [110, 125, 110]);
    assert_eq!(press("0"), 100);

    let written = sessions.set_zoom_percent(5);
    assert!(written.is_ok(), "{written:?}");
    assert_eq!(
        press("="),
        80,
        "a number outside the steps counts as the smallest"
    );
}

#[gpui::test]
fn the_settings_keep_the_size_after_the_last_resize(cx: &mut TestAppContext) {
    let Some((sessions, cx)) = open_window("app_window_place", cx) else {
        return;
    };
    let saved_width = || sessions.window_place().map(|place| place.width);
    for width in [1100., 1200.] {
        cx.simulate_resize(size(px(width), px(800.)));
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
    }
    assert_ne!(saved_width(), Some(1100), "a drag does not write each size");
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(saved_width(), Some(1200));
}
