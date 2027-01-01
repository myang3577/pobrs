//! Tests for the icon and the quit rule with a recording icon, so no test shows an icon.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{AnyWindowHandle, TestAppContext, VisualTestContext};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::import::OpenedLinks;
use pob_session::{SessionError, SessionKind, Sessions};

use super::{SETTING_INTERVAL, TrayCommand, TrayIcon, start_with};
use crate::DesktopApp;
use crate::home::builds::import::opened_link::OpenedLinkQueue;
use crate::session::StartupBuild;
use crate::tabs::test_support::{
    init_app, new_fixture, offline, open_app_window, write_both_games,
};
use crate::windows::crash::{self, CrashKind, CrashReport};
use crate::windows::overlay::tests::turn_on;
use crate::windows::test_window::AppWindow;
use crate::windows::{self, ensure_window, is_quitting};

/// What the system does with the icon.
#[derive(Default)]
struct IconState {
    is_shown: Cell<bool>,
    is_refused: Cell<bool>,
    /// The number of menus that the icon got.
    menus: Cell<u32>,
}

struct RecordingIcon(Rc<IconState>);

impl TrayIcon for RecordingIcon {
    fn show(&self) -> bool {
        self.0.is_shown.set(!self.0.is_refused.get());
        self.0.menus.set(self.0.menus.get() + 1);
        self.0.is_shown.get()
    }

    fn hide(&self) {
        self.0.is_shown.set(false);
    }
}

/// The recording icon of an app that runs.
pub(in crate::windows) struct TestTray {
    icon: Rc<IconState>,
    menu: async_channel::Sender<TrayCommand>,
}

impl TestTray {
    pub(in crate::windows) fn start(sessions: &Sessions, cx: &mut TestAppContext) -> Self {
        turn_on(sessions);
        let icon = Rc::new(IconState::default());
        let (menu, commands) = async_channel::unbounded();
        let recording = Box::new(RecordingIcon(icon.clone()));
        cx.update(|cx| start_with(sessions.clone(), recording, commands, cx));
        cx.run_until_parked();
        Self { icon, menu }
    }

    /// Chooses Open pobrs in the menu.
    pub(in crate::windows) fn open(&self, cx: &TestAppContext) {
        self.choose(TrayCommand::Open, cx);
    }

    fn choose(&self, command: TrayCommand, cx: &TestAppContext) {
        assert!(self.menu.send_blocking(command).is_ok());
        cx.run_until_parked();
    }

    fn is_shown(&self) -> bool {
        self.icon.is_shown.get()
    }
}

/// Starts an app with game data and one window.
pub(in crate::windows) fn start_app(
    label: &str,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, Sessions, AppWindow)> {
    start_app_with(label, write_both_games, cx)
}

/// Starts an app with the game data in the folder that `data_dir` gives for its fixture.
pub(in crate::windows) fn start_app_with(
    label: &str,
    data_dir: fn(&DesktopFixture) -> PathBuf,
    cx: &mut TestAppContext,
) -> Option<(DesktopFixture, Sessions, AppWindow)> {
    let fixture = new_fixture(label)?;
    let sessions = init_app(&fixture, data_dir(&fixture), offline(), cx);
    let _ = open_app_window(Game::Poe1, StartupBuild::New, cx);
    Some((fixture, sessions, only_window(cx)?))
}

/// An app with an icon and one window.
struct TestApp {
    fixture: DesktopFixture,
    sessions: Sessions,
    tray: TestTray,
}

impl TestApp {
    fn start(label: &str, cx: &mut TestAppContext) -> Option<(Self, AppWindow)> {
        let (fixture, sessions, window) = start_app(label, cx)?;
        let tray = TestTray::start(&sessions, cx);
        let app = Self {
            fixture,
            sessions,
            tray,
        };
        Some((app, window))
    }

    /// Starts an app and closes its window.
    fn start_without_window(label: &str, cx: &mut TestAppContext) -> Option<Self> {
        let (app, window) = Self::start(label, cx)?;
        close(window.cx);
        assert!(!quits(cx), "the app stays in the tray");
        Some(app)
    }

    /// Turns the overlay on or off, as the settings page does.
    fn set_overlay(&self, enabled: bool) {
        let mut settings = self.sessions.overlay();
        settings.set_enabled(enabled);
        assert!(self.sessions.set_overlay(settings).is_ok());
    }
}

/// Closes `window`, which has no unsaved changes, as its close button does.
pub(in crate::windows) fn close(window: &mut VisualTestContext) {
    assert!(window.simulate_close(), "a clean window closes");
    window.update(|window, _| window.remove_window());
    // The test platform keeps a closed window as the active one.
    window.deactivate_window();
}

/// The window of the app, which must be the only one.
fn only_window(cx: &TestAppContext) -> Option<AppWindow> {
    let windows = cx.windows();
    assert_eq!(windows.len(), 1, "one window is open");
    AppWindow::of(*windows.first()?, cx)
}

fn active_window(cx: &mut TestAppContext) -> Option<AnyWindowHandle> {
    cx.update(|cx| cx.active_window())
}

fn quits(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| is_quitting(cx))
}

/// Waits until the icon follows a change of the setting.
fn wait_for_setting(cx: &TestAppContext) {
    cx.executor().advance_clock(SETTING_INTERVAL);
    cx.run_until_parked();
}

/// Starts pobrs again with `links`, which goes to the app that runs.
fn launch_again(links: &[&str], cx: &TestAppContext) {
    let links = links.iter().copied().map(str::to_owned).collect();
    let (listener, launches) = async_channel::unbounded();
    let sent = listener.send_blocking(links);
    assert!(sent.is_ok(), "the app serves the launch");
    cx.update(|cx| windows::serve_launches(launches, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_icon_shows_while_the_overlay_is_on(cx: &mut TestAppContext) {
    let Some((app, _window)) = TestApp::start("tray_icon", cx) else {
        return;
    };
    assert!(app.tray.is_shown(), "the overlay is on by default");
    app.set_overlay(false);
    wait_for_setting(cx);
    assert!(!app.tray.is_shown());
    assert_eq!(cx.windows().len(), 1, "the open window is enough");
    app.set_overlay(true);
    wait_for_setting(cx);
    assert!(app.tray.is_shown());
}

#[gpui::test]
fn the_app_runs_on_without_a_window_while_the_overlay_is_on(cx: &mut TestAppContext) {
    let Some((app, window)) = TestApp::start("tray_last_window", cx) else {
        return;
    };
    let (agent, _) = app.sessions.open(SessionKind::Windowless, Game::Poe1);
    close(window.cx);
    assert!(!quits(cx));
    assert!(app.tray.is_shown());
    let open: Vec<_> = app.sessions.list().iter().map(|entry| entry.id).collect();
    assert_eq!(open, [agent], "an agent keeps its session");
}

#[gpui::test]
fn the_last_window_quits_the_app_right_after_the_overlay_goes_off(cx: &mut TestAppContext) {
    let Some((app, window)) = TestApp::start("tray_overlay_off", cx) else {
        return;
    };
    app.set_overlay(false);
    close(window.cx);
    assert!(quits(cx));
    assert_eq!(cx.windows().len(), 0);
}

#[gpui::test]
fn the_last_window_quits_the_app_when_the_system_refuses_the_icon(cx: &mut TestAppContext) {
    let Some((app, window)) = TestApp::start("tray_refused", cx) else {
        return;
    };
    app.set_overlay(false);
    wait_for_setting(cx);
    app.tray.icon.is_refused.set(true);
    app.set_overlay(true);
    close(window.cx);
    assert!(quits(cx), "without an icon, the user cannot reach the app");
}

#[gpui::test]
fn overlay_in_the_menu_turns_it_off_and_opens_a_window(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_turn_off", cx) else {
        return;
    };
    app.tray.choose(TrayCommand::OverlayOff, cx);
    assert!(!app.sessions.overlay().enabled());
    assert!(!app.tray.is_shown());
    let Some(window) = only_window(cx) else {
        return;
    };
    close(window.cx);
    assert!(quits(cx));
}

#[gpui::test]
fn a_failed_save_keeps_the_overlay_on_and_shows_the_error(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_save_fails", cx) else {
        return;
    };
    let file = app.fixture.root().join("settings.json");
    let _ = std::fs::remove_file(&file);
    assert!(
        std::fs::create_dir(&file).is_ok(),
        "block the settings file"
    );
    app.tray.choose(TrayCommand::OverlayOff, cx);
    assert!(app.sessions.overlay().enabled());
    assert!(app.tray.is_shown());
    assert_eq!(app.tray.icon.menus.get(), 2, "the check mark is back");
    let Some(mut window) = only_window(cx) else {
        return;
    };
    assert_eq!(window.toasts().len(), 1);
}

#[gpui::test]
fn a_window_opens_when_the_overlay_goes_off_in_another_way(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_off_elsewhere", cx) else {
        return;
    };
    app.set_overlay(false);
    wait_for_setting(cx);
    assert!(!app.tray.is_shown());
    assert!(only_window(cx).is_some());
}

#[gpui::test]
fn open_shows_the_window_that_the_user_used_last(cx: &mut TestAppContext) {
    let Some((app, first)) = TestApp::start("tray_last_used", cx) else {
        return;
    };
    let _ = open_app_window(Game::Poe1, StartupBuild::New, cx);
    let windows = cx.windows();
    let second = windows
        .into_iter()
        .filter_map(|window| AppWindow::of(window, cx))
        .find(|window| window.app != first.app);
    assert!(second.is_some());
    for mut window in second.into_iter().chain([first]) {
        window.cx.update(|window, _| window.activate_window());
        window.cx.deactivate_window();
        assert_eq!(active_window(cx), None);
        app.tray.open(cx);
        assert_eq!(active_window(cx), Some(window.handle()));
    }
    assert_eq!(cx.windows().len(), 2);
}

#[gpui::test]
fn open_opens_one_window_when_none_is_open(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_open", cx) else {
        return;
    };
    // The user chooses the item again before the window is open.
    assert!(app.tray.menu.send_blocking(TrayCommand::Open).is_ok());
    app.tray.open(cx);
    assert!(only_window(cx).is_some());
}

#[gpui::test]
fn a_later_launch_and_the_dock_icon_open_one_window(cx: &mut TestAppContext) {
    let Some(_app) = TestApp::start_without_window("tray_launch", cx) else {
        return;
    };
    launch_again(&[], cx);
    let Some(mut window) = only_window(cx) else {
        return;
    };
    assert_eq!(active_window(cx), Some(window.handle()));
    cx.update(ensure_window);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1, "a window is open already");

    close(window.cx);
    cx.update(ensure_window);
    cx.run_until_parked();
    assert!(only_window(cx).is_some());
}

#[gpui::test]
fn a_later_launch_opens_another_window_in_front(cx: &mut TestAppContext) {
    let Some((_app, mut window)) = TestApp::start("tray_launch_front", cx) else {
        return;
    };
    window.cx.deactivate_window();
    launch_again(&[], cx);
    assert_eq!(cx.windows().len(), 2);
    let active = active_window(cx);
    assert!(active.is_some_and(|active| active != window.handle()));
}

#[gpui::test]
fn a_build_link_opens_a_window_that_takes_it(cx: &mut TestAppContext) {
    let Some(_app) = TestApp::start_without_window("tray_link", cx) else {
        return;
    };
    let links = OpenedLinks::default();
    cx.update(|cx| {
        cx.set_global(OpenedLinkQueue {
            links: links.clone(),
            download: Arc::new(|_, _| Err(SessionError::NotBuildLink)),
        });
    });
    launch_again(&["pob://poeninja/overview/code?type=exp"], cx);
    let Some(mut window) = only_window(cx) else {
        return;
    };
    assert_eq!(active_window(cx), Some(window.handle()));
    assert!(links.take().is_empty(), "the window took the link");
}

#[gpui::test]
fn a_crash_without_a_window_shows_in_the_next_window(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_crash", cx) else {
        return;
    };
    let report = CrashReport {
        kind: CrashKind::Task,
        message: "a task stopped".to_owned(),
        log: String::new(),
        log_file: None,
    };
    cx.update(|cx| crash::show(report.clone(), cx));
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 0, "a crash opens no window");
    app.tray.open(cx);
    let Some(window) = only_window(cx) else {
        return;
    };
    let shown = window
        .app
        .read_with(window.cx, |app, _| app.crash().cloned());
    assert_eq!(shown, Some(report));
}

#[gpui::test]
fn quit_in_the_menu_quits_without_a_window(cx: &mut TestAppContext) {
    let Some(app) = TestApp::start_without_window("tray_quit", cx) else {
        return;
    };
    app.tray.choose(TrayCommand::Quit, cx);
    assert!(quits(cx));
    app.set_overlay(false);
    wait_for_setting(cx);
    assert_eq!(cx.windows().len(), 0, "no window opens during a quit");
}

#[gpui::test]
fn quit_and_a_close_ask_about_unsaved_changes(cx: &mut TestAppContext) {
    let Some((app, mut window)) = TestApp::start("tray_unsaved", cx) else {
        return;
    };
    window.make_dirty("Unsaved");
    assert!(!window.cx.simulate_close(), "a close asks first");
    assert!(window.prompt_open());
    window
        .app
        .update(window.cx, DesktopApp::cancel_pending_guard);

    app.tray.choose(TrayCommand::Quit, cx);
    assert!(window.prompt_open());
    assert!(!quits(cx));
    window
        .app
        .update_in(window.cx, DesktopApp::discard_pending_guard);
    cx.run_until_parked();
    assert!(quits(cx));
}

#[gpui::test]
fn quit_brings_a_window_that_already_asks_to_the_front(cx: &mut TestAppContext) {
    let Some((app, mut window)) = TestApp::start("tray_quit_while_asking", cx) else {
        return;
    };
    window.make_dirty("Unsaved");
    assert!(!window.cx.simulate_close(), "a close asks first");
    window.cx.deactivate_window();

    app.tray.choose(TrayCommand::Quit, cx);
    assert!(!quits(cx));
    assert!(window.prompt_open());
    assert_eq!(active_window(cx), Some(window.handle()));
}
