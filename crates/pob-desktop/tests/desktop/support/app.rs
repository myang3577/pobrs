//! Shell setup shared by the `pob-desktop` interaction tests.

use std::path::PathBuf;

use gpui::{Bounds, Entity, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::{DesktopApp, SessionController, StartupBuild, actions, windows};
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;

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

/// Sets up the app as [`init_app`] does and opens its first window.
pub(crate) fn open_shell<'a>(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    cx: &'a mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &'a mut VisualTestContext,
) {
    let _ = init_app(fixture, data_dir, cx);
    open_app_window(Game::Poe1, StartupBuild::LastBuild, cx)
}

/// Sets up the app as `main` does, with the sessions of `fixture` and the game data in
/// `data_dir`. Returns the sessions of the app.
pub(crate) fn init_app(
    fixture: &DesktopFixture,
    data_dir: PathBuf,
    cx: &mut TestAppContext,
) -> Sessions {
    assert!(cx.update(rubigo::init).is_ok());
    cx.update(actions::bind_keys);
    let sessions = Sessions::new(fixture.root(), pob_session::assets::AssetStore::default());
    let app_sessions = sessions.clone();
    let location = pob_session::settings::LocationFile::new(fixture.root());
    cx.update(|cx| windows::init(app_sessions, Ok(data_dir), location, cx));
    sessions
}

/// Opens a window of the app that [`open_shell`] set up, as New Window does.
pub(crate) fn open_app_window(
    game: Game,
    startup: StartupBuild,
    cx: &mut TestAppContext,
) -> (
    Entity<DesktopApp>,
    Entity<SessionController>,
    &mut VisualTestContext,
) {
    let opening = cx.update(|cx| windows::open_window(game, startup, cx));
    let window = cx.foreground_executor().block_test(opening);
    assert!(
        window.is_ok(),
        "open the window: {:?}",
        window.as_ref().err()
    );
    let window = window.unwrap_or_else(|_| unreachable!("the window opened"));
    let visual = VisualTestContext::from_window(window.into(), cx).into_mut();
    let app = window
        .root(visual)
        .unwrap_or_else(|_| unreachable!("the window is open"));
    let session = app.read_with(visual, |app, _| app.session().clone());
    // The size of a test window that `add_window_view` opens, which the layout tests expect.
    let maximized = visual.update(|_, cx| Bounds::maximized(None, cx));
    visual.simulate_resize(maximized.size);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    (app, session, visual)
}
