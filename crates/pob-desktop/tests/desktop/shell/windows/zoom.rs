//! The keys and the setting of the zoom of the app.

use gpui::TestAppContext;
use pob_core::Game;
use pob_desktop::StartupBuild;

use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_both_games};

#[gpui::test]
fn the_zoom_keys_step_and_keep_the_size(cx: &mut TestAppContext) {
    let Some(fixture) = new_fixture("app_zoom") else {
        return;
    };
    let data_dir = write_both_games(&fixture);
    let sessions = init_app(&fixture, data_dir, offline(), cx);
    let (_, _, cx) = open_app_window(Game::Poe1, StartupBuild::New, cx);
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
