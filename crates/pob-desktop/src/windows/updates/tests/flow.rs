//! Automatic and manual mode: the checks, the downloads, the toasts, and the setting.

use gpui::TestAppContext;
use pob_session::Sessions;
use pob_session::assets::AssetStore;
use semver::Version;

use super::super::{CHECK_INTERVAL, text};
use super::{
    TestResult, UpdateApp, WINDOWS_URL, has_updates, is_ready, open_app_window, update_status,
    wait, wait_for_first_check,
};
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
fn automatic_mode_downloads_after_the_launch_delay_and_shows_one_toast(cx: &mut TestAppContext) {
    let result = check_automatic_mode(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_automatic_mode(cx: &mut TestAppContext) -> TestResult {
    let app = UpdateApp::start("updates_automatic", true, |release| release.updater(), cx)?;
    let mut window = open_app_window(cx)?;
    assert!(has_updates(cx));

    wait(super::super::FIRST_CHECK_DELAY / 2, cx);
    assert!(app.requests().is_empty(), "no check during the startup");

    wait_for_first_check(cx);
    assert_eq!(app.requests(), [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]);
    assert!(is_ready(cx));
    assert_eq!(window.toasts(), [text::ready_toast(&release())]);
    assert!(
        app.installs().is_empty(),
        "nothing installs before a restart"
    );

    wait(CHECK_INTERVAL, cx);
    assert_eq!(
        app.requests().len(),
        3,
        "a ready update does not check again"
    );
    assert_eq!(window.toasts().len(), 1, "the toast shows once");
    Ok(())
}

#[gpui::test]
fn manual_mode_stops_at_available_and_uses_the_network_only_on_request(cx: &mut TestAppContext) {
    let result = check_manual_mode(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_manual_mode(cx: &mut TestAppContext) -> TestResult {
    let app = UpdateApp::start("updates_manual", false, |release| release.updater(), cx)?;
    let mut window = open_app_window(cx)?;
    wait_for_first_check(cx);
    wait(CHECK_INTERVAL, cx);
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
        window.toasts().last().map(ToString::to_string),
        Some(text::ready_toast(&release()))
    );
    Ok(())
}

#[gpui::test]
fn a_check_of_the_user_without_a_newer_release_says_up_to_date(cx: &mut TestAppContext) {
    let result = check_up_to_date(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_up_to_date(cx: &mut TestAppContext) -> TestResult {
    let _app = UpdateApp::start(
        "updates_up_to_date",
        true,
        |release| release.updater_of("0.3.0"),
        cx,
    )?;
    let mut window = open_app_window(cx)?;
    wait_for_first_check(cx);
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
    let app = UpdateApp::start("updates_offline", true, |release| release.updater(), cx)?;
    app.release.transport.go_offline();
    let mut window = open_app_window(cx)?;
    wait_for_first_check(cx);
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
fn the_automatic_updates_item_writes_the_setting(cx: &mut TestAppContext) {
    let result = check_setting(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_setting(cx: &mut TestAppContext) -> TestResult {
    let app = UpdateApp::start("updates_setting", true, |release| release.updater(), cx)?;
    let window = open_app_window(cx)?;
    let saved = || Sessions::new(app.fixture.root(), AssetStore::default()).auto_update();

    window.cx.dispatch_action(ToggleAutomaticUpdates);
    window.cx.run_until_parked();
    assert!(!app.sessions.auto_update());
    assert!(!saved(), "the settings file has the change");
    assert!(!cx.update(|cx| updates::is_automatic(cx)));

    wait_for_first_check(cx);
    assert!(app.requests().is_empty(), "automatic updates are off");

    window.cx.dispatch_action(ToggleAutomaticUpdates);
    window.cx.run_until_parked();
    assert!(saved());
    Ok(())
}
