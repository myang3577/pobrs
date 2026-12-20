//! Automatic and manual mode: the launch check, cleanup ordering, downloads, toasts, and the
//! setting.

use std::fs;

use gpui::TestAppContext;
use pob_session::Sessions;
use pob_session::assets::AssetStore;
use semver::Version;

use super::super::text;
use super::{TestResult, UpdateApp, WINDOWS_URL, has_updates, is_ready, update_status};
use crate::actions::{CheckForUpdates, DownloadUpdate, ToggleAutomaticUpdates};
use crate::install::updater::UpdateStatus;
use crate::windows::updates;

const MANIFEST_URL: &str =
    "https://github.com/myang3577/pobrs/releases/latest/download/latest.json";
const SIGNATURE_URL: &str =
    "https://github.com/myang3577/pobrs/releases/latest/download/latest.json.minisig";

fn release() -> Version {
    Version::new(0, 3, 0)
}

#[gpui::test]
fn automatic_mode_cleans_up_and_downloads_at_launch_with_one_toast(cx: &mut TestAppContext) {
    let result = check_automatic_mode(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_automatic_mode(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) = UpdateApp::start(
        "updates_automatic",
        true,
        |release, _| {
            // Stale staging folder from an older version must be removed before the check runs.
            let _ = fs::create_dir_all(release.staging_dir().join("0.1.0"));
            release.updater()
        },
        cx,
    )?;
    assert!(has_updates(cx));

    cx.run_until_parked();
    assert!(
        !app.release.staging_dir().join("0.1.0").exists(),
        "startup cleanup removes old staging folders before the check"
    );
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]);
    assert!(is_ready(cx));
    assert_eq!(window.toasts(), [text::ready_toast(&release())]);
    assert!(
        app.installs().is_empty(),
        "nothing installs before a restart"
    );

    // Repeating a check when ready does not hit the network or show a second toast.
    window.cx.dispatch_action(CheckForUpdates);
    window.cx.run_until_parked();
    assert_eq!(app.requests().len(), 3);
    assert_eq!(window.toasts().len(), 1, "the toast shows once");
    Ok(())
}

#[cfg(unix)]
#[gpui::test]
fn a_cleanup_failure_does_not_stop_the_launch_check(cx: &mut TestAppContext) {
    let result = check_cleanup_failure(cx);
    assert!(result.is_ok(), "{result:?}");
}

#[cfg(unix)]
fn check_cleanup_failure(cx: &mut TestAppContext) -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let (app, _window) = UpdateApp::start(
        "updates_cleanup_fail",
        true,
        |release, _| {
            let stuck = release.staging_dir().join("0.1.0");
            let _ = fs::create_dir_all(&stuck);
            let _ = fs::write(stuck.join("locked"), b"x");
            let _ = fs::set_permissions(&stuck, fs::Permissions::from_mode(0o555));
            release.updater()
        },
        cx,
    )?;
    cx.run_until_parked();
    let stuck = app.release.staging_dir().join("0.1.0");
    let _ = fs::set_permissions(&stuck, fs::Permissions::from_mode(0o755));

    assert!(
        is_ready(cx),
        "launch check succeeds even when startup cleanup fails"
    );
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]);
    Ok(())
}

#[gpui::test]
fn manual_mode_stops_at_available_and_rejects_stale_downloads(cx: &mut TestAppContext) {
    let result = check_manual_mode(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_manual_mode(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) =
        UpdateApp::start("updates_manual", false, |release, _| release.updater(), cx)?;
    cx.run_until_parked();
    assert!(app.requests().is_empty(), "manual mode uses no network");
    assert_eq!(update_status(cx), Some(UpdateStatus::Idle));

    window.cx.dispatch_action(CheckForUpdates);
    window.cx.run_until_parked();
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL]);
    assert!(matches!(
        update_status(cx),
        Some(UpdateStatus::Available { .. })
    ));
    assert_eq!(window.toasts(), [text::available_toast(&release())]);

    window.cx.dispatch_action(DownloadUpdate);
    window.cx.run_until_parked();
    assert_eq!(app.requests().len(), 3);
    assert!(is_ready(cx));
    assert_eq!(
        window.toasts(),
        [text::ready_toast(&release())],
        "stale Update available toast is removed and Update ready shows once"
    );

    // A stale Download click after ReadyToRestart must not show a second Update ready toast.
    window.cx.dispatch_action(DownloadUpdate);
    window.cx.run_until_parked();
    assert_eq!(window.toasts(), [text::ready_toast(&release())]);
    Ok(())
}

#[gpui::test]
fn turning_automatic_updates_off_during_a_check_stops_at_available(cx: &mut TestAppContext) {
    let result = check_auto_off_during_check(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_auto_off_during_check(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) = UpdateApp::start(
        "updates_auto_off_in_flight",
        true,
        |release, sessions| {
            let sessions = sessions.clone();
            release.transport.on_request(MANIFEST_URL, move || {
                let _ = sessions.set_auto_update(false);
            });
            release.updater()
        },
        cx,
    )?;
    cx.run_until_parked();
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL]);
    assert!(
        !app.requests().iter().any(|url| url == WINDOWS_URL),
        "payload URL must not be requested once automatic updates turn off"
    );
    assert!(matches!(
        update_status(cx),
        Some(UpdateStatus::Available { .. })
    ));
    assert!(
        window.toasts().is_empty(),
        "an automatic check that stops at Available shows no toast"
    );
    Ok(())
}

#[gpui::test]
fn a_check_of_the_user_without_a_newer_release_says_up_to_date(cx: &mut TestAppContext) {
    let result = check_up_to_date(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_up_to_date(cx: &mut TestAppContext) -> TestResult {
    let (_app, mut window) = UpdateApp::start(
        "updates_up_to_date",
        true,
        |release, _| release.updater_of("0.3.0"),
        cx,
    )?;
    cx.run_until_parked();
    assert!(
        window.toasts().is_empty(),
        "an automatic check says nothing"
    );

    window.cx.dispatch_action(CheckForUpdates);
    window.cx.run_until_parked();
    assert_eq!(window.toasts(), [text::up_to_date_toast(&release())]);
    assert!(cx.update(|cx| updates::has_checked(cx)));
    Ok(())
}

#[gpui::test]
fn only_a_failed_check_of_the_user_shows_its_error(cx: &mut TestAppContext) {
    let result = check_failures(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_failures(cx: &mut TestAppContext) -> TestResult {
    let (_app, mut window) = UpdateApp::start(
        "updates_offline",
        true,
        |release, _| {
            release.transport.go_offline();
            release.updater()
        },
        cx,
    )?;
    cx.run_until_parked();
    assert!(matches!(
        update_status(cx),
        Some(UpdateStatus::Error {
            user_initiated: false,
            ..
        })
    ));
    assert!(window.toasts().is_empty(), "a background failure is silent");

    window.cx.dispatch_action(CheckForUpdates);
    window.cx.run_until_parked();
    let toasts = window.toasts();
    assert_eq!(toasts.len(), 1);
    assert!(
        toasts
            .iter()
            .all(|toast| toast.starts_with("Update failed\n")),
        "{toasts:?}"
    );
    Ok(())
}

#[gpui::test]
fn turning_automatic_updates_on_persists_and_starts_a_check_at_once(cx: &mut TestAppContext) {
    let result = check_setting(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_setting(cx: &mut TestAppContext) -> TestResult {
    let (app, window) =
        UpdateApp::start("updates_setting", false, |release, _| release.updater(), cx)?;
    let saved = || Sessions::new(app.fixture.root(), AssetStore::default()).auto_update();
    cx.run_until_parked();
    assert!(app.requests().is_empty(), "automatic updates are off");

    window.cx.dispatch_action(ToggleAutomaticUpdates);
    window.cx.run_until_parked();
    assert!(app.sessions.auto_update());
    assert!(saved(), "the settings file has the change");
    assert!(cx.update(|cx| updates::is_automatic(cx)));
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]);
    assert!(
        is_ready(cx),
        "turning automatic updates on downloads at once"
    );

    window.cx.dispatch_action(ToggleAutomaticUpdates);
    window.cx.run_until_parked();
    assert!(!saved());
    Ok(())
}
