//! The states of a check and a download in automatic and manual mode.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use super::super::staging::UpdatePaths;
use super::super::{
    CheckTrigger, ManualInstallReason, Platform, UpdateError, UpdateStatus, Updater, UpdaterSetup,
};
use super::super::{MANIFEST_URL, SIGNATURE_URL};
use super::{MACOS_URL, Served, TestApp, TestResult, WINDOWS_URL, names, version, write_bundle};

fn ready() -> UpdateStatus {
    UpdateStatus::ReadyToRestart {
        version: version("0.3.0"),
        notes_url: "https://github.com/myang3577/pobrs/releases/tag/v0.3.0".to_owned(),
    }
}

#[test]
fn automatic_mode_downloads_a_newer_release_and_stages_it() -> TestResult {
    let app = TestApp::new("updater_auto", Platform::MacosAarch64)?;
    let updater = app.updater()?;
    assert_eq!(updater.status(), UpdateStatus::Idle);

    assert_eq!(updater.check(CheckTrigger::Automatic, || true), ready());
    assert_eq!(updater.status(), ready());
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, MACOS_URL]
    );
    let staged = app.staging_dir().join("0.3.0");
    assert_eq!(names(&staged), ["pobrs.app", "staged.json"]);
    assert!(
        app.launcher.commands().is_empty(),
        "nothing installs before a restart"
    );

    assert_eq!(updater.check(CheckTrigger::Automatic, || true), ready());
    assert_eq!(
        app.transport.requests().len(),
        3,
        "a ready update does not check again"
    );
    Ok(())
}

#[test]
fn manual_mode_stops_at_available_until_the_user_downloads() -> TestResult {
    let app = TestApp::new("updater_manual", Platform::WindowsX86_64)?;
    let updater = app.updater()?;
    let available = UpdateStatus::Available {
        version: version("0.3.0"),
        notes_url: "https://github.com/myang3577/pobrs/releases/tag/v0.3.0".to_owned(),
    };
    assert_eq!(updater.check(CheckTrigger::User, || false), available);
    assert_eq!(app.transport.requests(), [MANIFEST_URL, SIGNATURE_URL]);
    assert!(!app.staging_dir().exists(), "nothing downloads");

    assert_eq!(updater.download(), ready());
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]
    );
    assert_eq!(
        updater.download(),
        ready(),
        "a second download does nothing"
    );
    assert_eq!(app.transport.requests().len(), 3);
    Ok(())
}

#[test]
fn a_user_check_in_automatic_mode_downloads_at_once() -> TestResult {
    let app = TestApp::new("updater_user_auto", Platform::WindowsX86_64)?;
    assert_eq!(app.updater()?.check(CheckTrigger::User, || true), ready());
    Ok(())
}

#[test]
fn turning_auto_download_off_during_a_check_stops_at_available() -> TestResult {
    let app = TestApp::new("updater_auto_off_in_flight", Platform::WindowsX86_64)?;
    let delayed = app.transport.delay(MANIFEST_URL);
    let auto = Arc::new(AtomicBool::new(true));
    let updater = app.updater()?;
    let worker = updater.clone();
    let flag = Arc::clone(&auto);
    let handle = thread::spawn(move || {
        worker.check(CheckTrigger::Automatic, || flag.load(Ordering::SeqCst))
    });

    delayed.wait_until_requested();
    assert_eq!(updater.status(), UpdateStatus::Checking);
    auto.store(false, Ordering::SeqCst);
    delayed.release();

    let status = handle.join().map_err(|_| "checker thread panicked")?;
    assert!(
        matches!(status, UpdateStatus::Available { .. }),
        "{status:?}"
    );
    assert_eq!(app.transport.requests(), [MANIFEST_URL, SIGNATURE_URL]);
    assert!(
        !app.transport
            .requests()
            .iter()
            .any(|url| url == WINDOWS_URL),
        "payload URL must not be requested after auto_update turns off"
    );
    Ok(())
}

#[test]
fn the_latest_version_is_up_to_date_and_download_does_nothing() -> TestResult {
    let app = TestApp::new("updater_up_to_date", Platform::MacosAarch64)?;
    let updater = app.updater_of("0.3.0")?;
    assert_eq!(
        updater.check(CheckTrigger::User, || true),
        UpdateStatus::Idle
    );
    assert_eq!(updater.download(), UpdateStatus::Idle);
    assert_eq!(app.transport.requests(), [MANIFEST_URL, SIGNATURE_URL]);
    assert!(matches!(updater.install(), Err(UpdateError::NothingStaged)));
    Ok(())
}

#[test]
fn a_failed_check_records_who_started_it() -> TestResult {
    let app = TestApp::new("updater_offline", Platform::MacosAarch64)?;
    app.transport.serve(MANIFEST_URL, Served::Offline);
    let updater = app.updater()?;
    let status = updater.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, user_initiated: false } if message.contains("offline")),
        "{status:?}"
    );
    let status = updater.check(CheckTrigger::User, || false);
    assert!(matches!(
        status,
        UpdateStatus::Error {
            user_initiated: true,
            ..
        }
    ));

    app.transport
        .serve(MANIFEST_URL, Served::Body(b"{}".to_vec()));
    let status = updater.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, .. } if message.contains("signature")),
        "an unsigned manifest is refused: {status:?}"
    );
    assert!(!app.staging_dir().exists());
    Ok(())
}

#[test]
fn a_staged_update_is_found_again_after_a_restart_without_a_download() -> TestResult {
    let app = TestApp::new("updater_restart", Platform::MacosAarch64)?;
    assert_eq!(
        app.updater()?.check(CheckTrigger::Automatic, || true),
        ready()
    );

    let relaunched = app.updater()?;
    assert_eq!(relaunched.check(CheckTrigger::User, || false), ready());
    let payload_requests = app
        .transport
        .requests()
        .iter()
        .filter(|url| *url == MACOS_URL)
        .count();
    assert_eq!(payload_requests, 1);

    // A staging folder without its marker is a partial run and downloads again.
    fs::remove_file(app.staging_dir().join("0.3.0/staged.json"))?;
    assert_eq!(
        app.updater()?.check(CheckTrigger::Automatic, || true),
        ready()
    );
    assert_eq!(
        app.transport
            .requests()
            .iter()
            .filter(|url| *url == MACOS_URL)
            .count(),
        2
    );
    Ok(())
}

#[test]
fn a_running_update_holds_the_lock_against_another() -> TestResult {
    let app = TestApp::new("updater_lock", Platform::WindowsX86_64)?;
    let first = app.updater()?;
    let second = app.updater()?;
    assert!(matches!(
        first.check(CheckTrigger::User, || false),
        UpdateStatus::Available { .. }
    ));

    let lock = UpdatePaths::new(app.app_data_dir()).lock()?;
    let status = second.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, .. } if message.contains("update is already in progress")),
        "{status:?}"
    );
    assert!(matches!(first.remove_old_files(), Err(UpdateError::Busy)));
    drop(lock);
    assert_eq!(first.download(), ready());
    Ok(())
}

#[test]
fn a_translocated_or_read_only_app_needs_a_manual_install() -> TestResult {
    let app = TestApp::new("updater_translocated", Platform::MacosAarch64)?;
    let translocated = app.fixture.root().join("AppTranslocation/ABC/d/pobrs.app");
    write_bundle(&translocated, b"0.2.0")?;
    let updater = Updater::new(UpdaterSetup {
        current_exe: translocated.join("Contents/MacOS/pobrs"),
        ..app.setup()
    })?;
    let status = updater.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(
            &status,
            UpdateStatus::ManualInstallRequired {
                reason: ManualInstallReason::Translocated,
                ..
            }
        ),
        "{status:?}"
    );
    assert!(!app.staging_dir().exists(), "nothing downloads");
    Ok(())
}

#[test]
fn the_app_updater_refuses_to_run_in_a_development_build() {
    let result = Updater::for_this_app(std::env::temp_dir());
    assert!(
        matches!(result, Err(UpdateError::NotPackaged)),
        "{result:?}"
    );
}
