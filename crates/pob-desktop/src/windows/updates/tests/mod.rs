//! Tests of the updates in the windows. The updater has the in-memory transport and the recording
//! launcher of the updater tests, so no test uses the network or installs anything.

#[path = "../../../../tests/desktop/support/windows.rs"]
mod app_window;
mod flow;
mod menu;
mod restart;

use std::time::Duration;

use gpui::{SharedString, TestAppContext};
use pob_core::Game;
use pob_fixtures::DesktopFixture;
use pob_session::Sessions;
use rubigo::Toasts;

use super::{AppUpdates, status};
use crate::install::updater::tests::TestApp;
use crate::install::updater::{Platform, UpdateError, UpdateStatus, Updater};
use crate::session::StartupBuild;
use crate::tabs::test_support::{init_app, new_fixture, offline, write_both_games};
use crate::windows::{self, open_window};
use crate::{DesktopApp, windows::updates};
use app_window::AppWindow;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The URL of the Windows installer of the release fixture.
const WINDOWS_URL: &str =
    "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_x64-setup.exe";

/// The app with its updates, before a window opens. `release` serves the release fixture of
/// version 0.3.0 to the updater of version 0.2.0.
struct UpdateApp {
    /// The user folder and the game data.
    fixture: DesktopFixture,
    sessions: Sessions,
    release: TestApp,
}

impl UpdateApp {
    /// Sets up the app with automatic updates `automatic`, and starts the updates with the updater
    /// that `updater` makes of the release fixture.
    fn start(
        label: &str,
        automatic: bool,
        updater: impl FnOnce(&mut TestApp) -> Result<Updater, UpdateError>,
        cx: &mut TestAppContext,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let fixture = new_fixture(label).ok_or("the fixture")?;
        let data_dir = write_both_games(&fixture);
        let sessions = init_app(&fixture, data_dir, offline(), cx);
        sessions.set_auto_update(automatic)?;
        let mut release = TestApp::new(&format!("{label}_release"), Platform::WindowsX86_64)?;
        let updater = updater(&mut release)?;
        cx.update(|cx| updates::start(updater, cx));
        Ok(Self {
            fixture,
            sessions,
            release,
        })
    }

    /// The addresses that the updater requested.
    fn requests(&self) -> Vec<String> {
        self.release.transport.requests()
    }

    /// The commands that an install started.
    fn installs(&self) -> Vec<Vec<String>> {
        self.release.launcher.commands()
    }
}

/// Opens a window with a new `PoE` 1 build and makes it the active window.
fn open_app_window(cx: &mut TestAppContext) -> Result<AppWindow, Box<dyn std::error::Error>> {
    let opening = cx.update(|cx| open_window(Game::Poe1, StartupBuild::New, cx));
    let handle = cx
        .foreground_executor()
        .block_test(opening)
        .map_err(|err| err.to_string())?;
    let window = AppWindow::of(handle.into(), cx).ok_or("the window of the app")?;
    window.cx.update(|window, _| window.activate_window());
    window.cx.run_until_parked();
    Ok(window)
}

impl AppWindow {
    fn toasts(&mut self) -> Vec<SharedString> {
        let id = self.handle().window_id();
        self.cx.update(|_, cx| Toasts::messages(id, cx))
    }

    /// Answers the unsaved-changes prompt with Don't Save.
    fn discard(&mut self) {
        self.app
            .update_in(self.cx, DesktopApp::discard_pending_guard);
        self.cx.run_until_parked();
    }

    /// Answers the unsaved-changes prompt with Cancel.
    fn cancel(&mut self) {
        self.app.update(self.cx, DesktopApp::cancel_pending_guard);
        self.cx.run_until_parked();
    }
}

/// Lets the time `duration` pass and runs the work that it starts.
fn wait(duration: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
}

/// Lets the 10 seconds before the first automatic check pass.
fn wait_for_first_check(cx: &mut TestAppContext) {
    wait(super::FIRST_CHECK_DELAY, cx);
}

fn update_status(cx: &mut TestAppContext) -> Option<UpdateStatus> {
    cx.update(|cx| status(cx))
}

fn is_quitting(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| windows::is_quitting(cx))
}

fn is_ready(cx: &mut TestAppContext) -> bool {
    matches!(update_status(cx), Some(UpdateStatus::ReadyToRestart { .. }))
}

fn has_updates(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| cx.has_global::<AppUpdates>())
}
