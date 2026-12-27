//! Updates while the app runs in the tray without a window.

use gpui::TestAppContext;

use super::super::text;
use super::{AppWindow, TestResult, UpdateApp, is_quitting, is_ready, update_status};
use crate::install::updater::{UpdateError, UpdateStatus};
use crate::windows::overlay::tray::tests::{TestTray, close};
use crate::windows::updates;

/// An app in the tray whose launch check, if any, ended while no window was open.
fn start_in_tray(
    label: &str,
    automatic: bool,
    install_fails: bool,
    cx: &mut TestAppContext,
) -> Result<(UpdateApp, TestTray), Box<dyn std::error::Error>> {
    let (app, window) = UpdateApp::start(
        label,
        automatic,
        |release, _| -> Result<_, UpdateError> {
            release.launcher.fail = install_fails;
            release.updater()
        },
        cx,
    )?;
    let tray = TestTray::start(&app.sessions, cx);
    close(window.cx);
    assert!(!is_quitting(cx));
    assert_eq!(cx.windows().len(), 0);
    Ok((app, tray))
}

fn only_window(cx: &TestAppContext) -> Result<AppWindow, Box<dyn std::error::Error>> {
    let windows = cx.windows();
    assert_eq!(windows.len(), 1);
    let window = windows
        .first()
        .and_then(|window| AppWindow::of(*window, cx));
    Ok(window.ok_or("the window of the app")?)
}

#[gpui::test]
fn open_checks_only_with_automatic_updates_on(cx: &mut TestAppContext) {
    let result = check_open(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_open(cx: &mut TestAppContext) -> TestResult {
    let (app, tray) = start_in_tray("tray_check", false, false, cx)?;
    tray.open(cx);
    assert!(app.requests().is_empty(), "no request with the setting off");

    app.sessions.set_auto_update(true)?;
    tray.open(cx);
    assert!(is_ready(cx), "the check downloads the release");
    assert!(app.installs().is_empty(), "only a restart installs");
    let toasts = only_window(cx)?.toasts();
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    Ok(())
}

#[gpui::test]
fn an_update_that_was_ready_without_a_window_shows_in_the_next_one(cx: &mut TestAppContext) {
    let result = check_ready_without_window(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_ready_without_window(cx: &mut TestAppContext) -> TestResult {
    let (app, tray) = start_in_tray("tray_ready", false, false, cx)?;
    app.sessions.set_auto_update(true)?;
    cx.update(updates::check_automatically);
    cx.run_until_parked();
    assert!(is_ready(cx));
    assert!(
        cx.windows().is_empty(),
        "an automatic check opens no window"
    );

    tray.open(cx);
    let toasts = only_window(cx)?.toasts();
    assert_eq!(toasts, [text::ready_toast(&semver::Version::new(0, 3, 0))]);
    Ok(())
}

#[gpui::test]
fn restart_to_update_works_without_a_window(cx: &mut TestAppContext) {
    let result = check_restart(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_restart(cx: &mut TestAppContext) -> TestResult {
    let (app, _tray) = start_in_tray("tray_restart", true, false, cx)?;
    assert!(is_ready(cx));
    cx.update(updates::restart_to_update);
    cx.run_until_parked();
    assert_eq!(app.installs().len(), 1);
    assert!(is_quitting(cx));
    Ok(())
}

#[gpui::test]
fn a_failed_install_without_a_window_opens_one_with_the_error(cx: &mut TestAppContext) {
    let result = check_failed_restart(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_failed_restart(cx: &mut TestAppContext) -> TestResult {
    let (_app, _tray) = start_in_tray("tray_restart_fails", true, true, cx)?;
    cx.update(updates::restart_to_update);
    cx.run_until_parked();
    assert!(!is_quitting(cx));
    let toasts = only_window(cx)?.toasts();
    assert!(
        toasts
            .iter()
            .any(|toast| toast.starts_with(&text::failure_toast(""))),
        "{toasts:?}"
    );
    Ok(())
}

#[gpui::test]
fn a_check_and_a_download_of_the_user_show_their_result_without_a_window(cx: &mut TestAppContext) {
    let result = check_user_results(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_user_results(cx: &mut TestAppContext) -> TestResult {
    let version = semver::Version::new(0, 3, 0);
    let (_app, tray) = start_in_tray("tray_user_results", false, false, cx)?;
    tray.open(cx);
    let window = only_window(cx)?;
    // The user closes the window while the check runs.
    cx.update(updates::check_now);
    close(window.cx);
    let mut window = only_window(cx)?;
    assert_eq!(window.toasts(), [text::available_toast(&version)]);
    assert!(matches!(
        update_status(cx),
        Some(UpdateStatus::Available { .. })
    ));

    close(window.cx);
    cx.update(updates::download);
    cx.run_until_parked();
    assert!(is_ready(cx));
    assert_eq!(only_window(cx)?.toasts(), [text::ready_toast(&version)]);
    Ok(())
}

#[gpui::test]
fn a_failed_save_of_the_setting_without_a_window_opens_one_with_the_error(cx: &mut TestAppContext) {
    let result = check_failed_setting(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_failed_setting(cx: &mut TestAppContext) -> TestResult {
    let (app, _tray) = start_in_tray("tray_setting_fails", true, false, cx)?;
    let file = app.fixture.root().join("settings.json");
    // The settings file exists only after a change of a setting.
    let _ = std::fs::remove_file(&file);
    std::fs::create_dir(&file)?;
    cx.update(|cx| updates::set_automatic(false, cx));
    cx.run_until_parked();
    let toasts = only_window(cx)?.toasts();
    assert!(
        toasts
            .iter()
            .any(|toast| toast.starts_with(&text::setting_failure_toast(""))),
        "{toasts:?}"
    );
    Ok(())
}
