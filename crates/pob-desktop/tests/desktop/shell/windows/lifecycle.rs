//! Many windows in one process: New Window, a later launch, closing a window, and a quit that
//! asks each window with unsaved changes.

use gpui::{AnyWindowHandle, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_desktop::actions::{NewWindow, Quit};
use pob_desktop::{DesktopApp, SessionController, StartupBuild, windows};
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;

use crate::support::app::{init_app, new_fixture, offline, open_app_window, write_both_games};

/// One open window of the app.
struct AppWindow {
    app: Entity<DesktopApp>,
    session: Entity<SessionController>,
    cx: &'static mut VisualTestContext,
}

impl AppWindow {
    fn of(window: AnyWindowHandle, cx: &TestAppContext) -> Option<Self> {
        let cx = VisualTestContext::from_window(window, cx).into_mut();
        let app = window.downcast::<DesktopApp>()?.root(cx).ok()?;
        let session = app.read_with(cx, |app, _| app.session().clone());
        Some(Self { app, session, cx })
    }

    fn handle(&mut self) -> AnyWindowHandle {
        self.cx.update(|window, _| window.window_handle())
    }

    /// The game, level, and dirty flag of the build.
    fn build(&mut self) -> Option<(Game, u32, bool)> {
        self.session.read_with(self.cx, |session, _| {
            session
                .build()
                .map(|build| (build.game, build.level, session.is_dirty()))
        })
    }

    fn make_dirty(&mut self, notes: &str) {
        let notes = notes.to_owned();
        self.session.update(self.cx, |session, cx| {
            session.run_edit(move |session| session.update_notes(notes), cx);
        });
        self.cx.run_until_parked();
    }

    fn prompt_open(&mut self) -> bool {
        self.app
            .read_with(self.cx, |app, _| app.is_unsaved_prompt_open())
    }
}

/// The app with game data and its first window, with the fixture that holds the data.
fn open_first(
    label: &str,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, Sessions, AppWindow)> {
    let fixture = new_fixture(label)?;
    let data_dir = write_both_games(&fixture);
    let sessions = init_app(&fixture, data_dir, offline(), cx);
    let (_, _, visual) = open_app_window(Game::Poe1, StartupBuild::LastBuild, cx);
    let handle = visual.update(|window, _| window.window_handle());
    let first = AppWindow::of(handle, cx)?;
    Some((fixture, sessions, first))
}

/// The window that opened after `first`, once its startup work ends.
fn second_window(first: &mut AppWindow, cx: &mut TestAppContext) -> Option<AppWindow> {
    cx.run_until_parked();
    let known = first.handle();
    let window = newest_window(&[known], cx);
    assert!(window.is_some(), "a second window opens");
    let window = window?;
    window.cx.run_until_parked();
    Some(window)
}

/// The app with its first window and a second window that New Window opened.
fn open_two(
    label: &str,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, Sessions, AppWindow, AppWindow)> {
    let (fixture, sessions, mut first) = open_first(label, cx)?;
    first.cx.dispatch_action(NewWindow);
    let second = second_window(&mut first, cx)?;
    Some((fixture, sessions, first, second))
}

fn is_quitting(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| windows::is_quitting(cx))
}

/// The window that opened after the windows in `known`.
fn newest_window(known: &[AnyWindowHandle], cx: &TestAppContext) -> Option<AppWindow> {
    let window = cx
        .windows()
        .into_iter()
        .find(|window| !known.contains(window))?;
    AppWindow::of(window, cx)
}

fn session_ids(sessions: &Sessions) -> Vec<String> {
    sessions
        .list()
        .iter()
        .map(|entry| entry.id.to_string())
        .collect()
}

#[gpui::test]
fn new_window_opens_a_new_build_of_the_active_game_in_its_own_session(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, mut first)) = open_first("new_window", cx) else {
        return;
    };
    first
        .session
        .update(first.cx, |session, cx| session.switch_game(Game::Poe2, cx));
    first.cx.run_until_parked();
    first.make_dirty("First window notes");

    first.cx.dispatch_action(NewWindow);
    let Some(mut second) = second_window(&mut first, cx) else {
        return;
    };
    assert_eq!(second.build(), Some((Game::Poe2, 1, false)));
    assert_eq!(
        first.build().map(|(game, _, dirty)| (game, dirty)),
        Some((Game::Poe2, true))
    );
    assert_eq!(session_ids(&sessions), ["w1", "w2"]);

    second.make_dirty("Second window notes");
    let notes = |window: &mut AppWindow| {
        window.session.read_with(window.cx, |session, _| {
            session.build().map(|build| build.notes.clone())
        })
    };
    assert_eq!(notes(&mut first).as_deref(), Some("First window notes"));
    assert_eq!(notes(&mut second).as_deref(), Some("Second window notes"));
}

#[gpui::test]
fn a_later_launch_without_links_opens_a_window(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, mut first)) = open_first("later_launch", cx) else {
        return;
    };
    let (launch, launches) = async_channel::unbounded();
    cx.update(|cx| windows::serve_launches(launches, cx));
    assert!(launch.send_blocking(Vec::new()).is_ok());
    let Some(mut second) = second_window(&mut first, cx) else {
        return;
    };
    let entries = sessions.list();
    let opened = entries
        .iter()
        .map(|entry| (entry.id.to_string(), entry.game));
    assert_eq!(
        opened.collect::<Vec<_>>(),
        [("w1".to_owned(), Game::Poe1), ("w2".to_owned(), Game::Poe1)]
    );
    assert_eq!(second.build(), Some((Game::Poe1, 1, false)));
}

#[gpui::test]
fn closing_a_window_closes_only_its_session(cx: &mut TestAppContext) {
    let Some((_fixture, sessions, mut first, second)) = open_two("close_window", cx) else {
        return;
    };
    assert_eq!(session_ids(&sessions), ["w1", "w2"]);

    // The test keeps the entities of the closed window, as a task of the app might.
    assert!(second.cx.simulate_close(), "a clean window closes");
    second.cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(session_ids(&sessions), ["w1"]);
    assert_eq!(cx.windows(), [first.handle()]);
    first.make_dirty("Still open");
    assert_eq!(first.build().map(|(_, _, dirty)| dirty), Some(true));
}

#[gpui::test]
fn quit_asks_each_dirty_window_in_turn_and_a_clean_window_does_not_quit_early(
    cx: &mut TestAppContext,
) {
    let Some((_fixture, _, mut first, mut second)) = open_two("quit_windows", cx) else {
        return;
    };

    // The clean first window agrees, and the dirty second window asks.
    second.make_dirty("Unsaved");
    first.cx.dispatch_action(Quit);
    cx.run_until_parked();
    assert!(!first.prompt_open());
    assert!(second.prompt_open());
    assert!(!is_quitting(cx), "the clean window does not quit early");

    // A second Quit while the prompt shows does not ask again.
    first.cx.dispatch_action(Quit);
    cx.run_until_parked();
    assert!(second.prompt_open());

    // Cancel stops the quit, and the next Quit asks again.
    second
        .app
        .update(second.cx, DesktopApp::cancel_pending_guard);
    cx.run_until_parked();
    assert!(!second.prompt_open());
    assert!(!is_quitting(cx));

    // With two dirty windows, the second asks after the first agrees. A Cancel there keeps the
    // first window's changes guarded.
    first.make_dirty("Unsaved too");
    first.cx.dispatch_action(Quit);
    cx.run_until_parked();
    assert!(first.prompt_open());
    assert!(!second.prompt_open(), "one prompt at a time");
    first
        .app
        .update_in(first.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(second.prompt_open());
    assert!(!is_quitting(cx));
    second
        .app
        .update(second.cx, DesktopApp::cancel_pending_guard);
    cx.run_until_parked();
    assert!(!is_quitting(cx));
    assert!(!first.cx.simulate_close(), "the first window still asks");
    assert!(first.prompt_open());
    first.app.update(first.cx, DesktopApp::cancel_pending_guard);

    // When every window agrees, the app quits.
    first.cx.dispatch_action(Quit);
    cx.run_until_parked();
    first
        .app
        .update_in(first.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    second
        .app
        .update_in(second.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(is_quitting(cx));
}

#[gpui::test]
fn quit_asks_again_for_a_window_that_changed_after_the_check(cx: &mut TestAppContext) {
    let Some((_fixture, _, mut first, mut second)) = open_two("quit_recheck", cx) else {
        return;
    };
    let (launch, launches) = async_channel::unbounded();
    cx.update(|cx| windows::serve_launches(launches, cx));

    second.make_dirty("Unsaved");
    first.cx.dispatch_action(Quit);
    cx.run_until_parked();
    assert!(!first.prompt_open(), "the clean first window agrees");
    assert!(second.prompt_open());

    // The first window changes while the second window asks.
    first.make_dirty("Edited during the quit");
    second
        .app
        .update_in(second.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(!is_quitting(cx), "the new edits are not lost");
    assert!(first.prompt_open());

    // The second window changes after its Don't Save, so its answer no longer applies.
    second.make_dirty("Edited after Don't Save");
    first
        .app
        .update_in(first.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(!is_quitting(cx));
    assert!(second.prompt_open());

    second
        .app
        .update_in(second.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(is_quitting(cx), "each window agreed to the build it has");
    assert!(
        launch.send_blocking(Vec::new()).is_err(),
        "a later launch is refused once the app quits"
    );
}

#[gpui::test]
fn new_window_key_starts_a_new_build_inside_builds_home(cx: &mut TestAppContext) {
    let Some((_fixture, _, mut first)) = open_first("new_window_key", cx) else {
        return;
    };
    // Outside Builds home, the key opens a window.
    first.cx.simulate_keystrokes("secondary-n");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);
    first.make_dirty("Unsaved");

    // Builds home takes the key from its header and from its text fields: its New build asks
    // about the unsaved changes, and no window opens.
    for target in ["builds-home-back", "builds-search"] {
        first.app.update_in(first.cx, |app, window, cx| {
            app.open_builds_home(None, window, cx);
        });
        first.cx.run_until_parked();
        let bounds = first.cx.debug_bounds(target);
        assert!(bounds.is_some(), "{target} shows");
        let Some(bounds) = bounds else {
            return;
        };
        // A mouse down focuses the control without a click, which would leave the home page.
        first
            .cx
            .simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
        first.cx.simulate_keystrokes("secondary-n");
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 2, "{target}: no window opens");
        assert!(
            !first
                .app
                .read_with(first.cx, |app, _| app.is_builds_home_open()),
            "{target}: Builds home closes for the new build"
        );
        assert!(first.prompt_open(), "{target}: the new build asks first");
        first.app.update(first.cx, DesktopApp::cancel_pending_guard);
    }
}
