//! The toast of a running download: only a download that the user follows shows one, and the
//! result takes its place.

use std::thread;

use gpui::{Modifiers, Task, TestAppContext};
use semver::Version;

use super::super::{AppUpdates, finish_step, sync, text};
use super::{TestResult, UpdateApp, WINDOWS_URL, is_ready};
use crate::actions::CheckForUpdates;
use crate::install::updater::{CheckTrigger, UpdateStatus};
use crate::windows::test_window::AppWindow;

fn release() -> Version {
    Version::new(0, 3, 0)
}

fn downloading(downloaded: u64) -> UpdateStatus {
    UpdateStatus::Downloading {
        version: release(),
        downloaded,
        total: 80_000_000,
    }
}

/// Clicks Dismiss on the first toast of the launch.
fn dismiss_first_toast(window: &mut AppWindow) {
    window.cx.run_until_parked();
    if let Some(button) = window.cx.debug_bounds("toast-dismiss-1") {
        window.cx.simulate_click(button.center(), Modifiers::none());
    }
}

#[test]
fn the_progress_toast_shows_the_bytes_and_then_the_last_steps() {
    assert_eq!(
        text::progress_toast(&downloading(20_000_000)),
        Some((
            "Downloading update\npobrs v0.3.0: 20 of 80 MB".to_owned(),
            25
        ))
    );
    assert_eq!(
        text::progress_toast(&downloading(80_000_000)),
        Some((
            "Downloading update\nGetting pobrs v0.3.0 ready…".to_owned(),
            100
        ))
    );
    assert_eq!(text::progress_toast(&UpdateStatus::Checking), None);
}

#[gpui::test]
fn a_check_of_the_user_during_a_background_download_shows_its_progress(cx: &mut TestAppContext) {
    let result = check_followed_download(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_followed_download(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) = UpdateApp::start(
        "updates_progress",
        false,
        |release, _| release.updater(),
        cx,
    )?;
    cx.run_until_parked();

    // The test executor has one thread, so the download that waits for its response runs on
    // another one, in place of the background step of the app.
    let response = app.release.transport.delay(WINDOWS_URL);
    let updater = cx.update(|cx| {
        let updates = cx.global_mut::<AppUpdates>();
        updates.progress = Some(Task::ready(()));
        updates.updater.clone()
    });
    let download = thread::spawn(move || updater.check(CheckTrigger::Automatic, || true));
    response.wait_until_requested();

    cx.update(sync);
    assert!(
        window.toasts().is_empty(),
        "a background download shows no toast"
    );

    window.cx.dispatch_action(CheckForUpdates);
    let toasts = window.toasts();
    assert_eq!(toasts.len(), 1);
    assert!(
        toasts
            .iter()
            .all(|toast| toast.starts_with("Downloading update\n")),
        "{toasts:?}"
    );

    window.cx.dispatch_action(CheckForUpdates);
    assert_eq!(window.toasts().len(), 1, "one toast shows the progress");

    response.release();
    let status = download.join().map_err(|_| "the download")?;
    cx.update(|cx| finish_step(Some(status), cx));
    assert!(is_ready(cx));
    assert_eq!(
        window.toasts(),
        [text::ready_toast(&release())],
        "Update ready takes the place of the progress"
    );
    Ok(())
}

#[gpui::test]
fn a_hidden_progress_toast_shows_again_only_after_a_check_of_the_user(cx: &mut TestAppContext) {
    let result = check_hidden_progress(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_hidden_progress(cx: &mut TestAppContext) -> TestResult {
    let (_app, mut window) = UpdateApp::start(
        "updates_progress_hidden",
        false,
        |release, _| release.updater(),
        cx,
    )?;
    cx.run_until_parked();
    let show = |downloaded, cx: &mut TestAppContext| {
        cx.update(|cx| {
            let updates = cx.global_mut::<AppUpdates>();
            updates.progress = Some(Task::ready(()));
            updates.followed = true;
            updates.status = downloading(downloaded);
            super::super::show_progress(cx);
        });
    };
    show(20_000_000, cx);
    show(40_000_000, cx);
    assert_eq!(
        window.toasts(),
        ["Downloading update\npobrs v0.3.0: 40 of 80 MB"]
    );

    dismiss_first_toast(&mut window);
    show(60_000_000, cx);
    assert!(window.toasts().is_empty(), "a hidden toast stays hidden");

    window.cx.dispatch_action(CheckForUpdates);
    assert_eq!(
        window.toasts(),
        ["Downloading update\npobrs v0.3.0: 60 of 80 MB"]
    );
    Ok(())
}

#[gpui::test]
fn a_check_of_the_user_shows_update_ready_again(cx: &mut TestAppContext) {
    let result = check_ready_again(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_ready_again(cx: &mut TestAppContext) -> TestResult {
    let (_app, mut window) = UpdateApp::start(
        "updates_ready_again",
        true,
        |release, _| release.updater(),
        cx,
    )?;
    cx.run_until_parked();
    assert_eq!(window.toasts(), [text::ready_toast(&release())]);

    dismiss_first_toast(&mut window);
    window.cx.dispatch_action(CheckForUpdates);
    window.cx.run_until_parked();
    assert_eq!(window.toasts(), [text::ready_toast(&release())]);
    Ok(())
}
