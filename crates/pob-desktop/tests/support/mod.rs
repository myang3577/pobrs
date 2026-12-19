//! Shell setup shared by the `pob-desktop` interaction tests.

use std::path::PathBuf;

use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::{DesktopApp, SessionController, actions, register_quit_handler};
use pob_fixtures::DesktopFixture;
use pob_session::{SessionKind, Sessions};

/// Creates the fixture `label`. A failure fails the test: callers return early on `None` only
/// because the lints forbid `expect`.
pub(crate) fn new_fixture(label: &str) -> Option<DesktopFixture> {
    let fixture = DesktopFixture::new(label);
    assert!(
        fixture.is_ok(),
        "create the {label} fixture: {:?}",
        fixture.as_ref().err()
    );
    fixture.ok()
}

pub(crate) fn write_both_games(fixture: &DesktopFixture) -> PathBuf {
    let dir = fixture.root().join("data");
    let poe1 = fixture.write_game_data(Game::Poe1, "data");
    assert!(poe1.is_ok(), "write poe1 fixture data");
    let poe2 = fixture.write_game_data(Game::Poe2, "data");
    assert!(poe2.is_ok(), "write poe2 fixture data");
    dir
}

pub(crate) fn open_shell<'a>(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
) {
    assert!(cx.update(rubigo::init).is_ok());
    cx.update(actions::bind_keys);
    cx.update(register_quit_handler);
    let sessions = Sessions::new(
        fixture.root().join("builds"),
        fixture.root().join("settings.json"),
    );
    let (_, session) = sessions.open(SessionKind::Window);
    let session = cx.new(|cx| SessionController::new(sessions, session, Ok(data_dir), cx));
    let session_for_window = session.clone();
    let (app, visual) =
        cx.add_window_view(move |window, cx| DesktopApp::new(session_for_window, window, cx));
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    (app, session, visual)
}
