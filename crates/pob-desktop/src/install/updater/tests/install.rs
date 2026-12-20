//! The install: the macOS bundle swap with rollback, the Windows installer, and the removal of
//! old files at the next launch.

use std::fs;

use super::super::macos::{
    app_bundle, installable_bundle, relaunch_command, replace_bundle, swap_bundle,
};
use super::super::{CheckTrigger, ManualInstallReason, Platform, UpdateError, UpdateStatus};
use super::{
    RecordingLauncher, TestApp, TestResult, WINDOWS_ASSET, WINDOWS_PAYLOAD, names, write_bundle,
};

fn staged_app(
    label: &str,
    platform: Platform,
) -> Result<(TestApp, super::super::Updater), Box<dyn std::error::Error>> {
    let app = TestApp::new(label, platform)?;
    let updater = app.updater()?;
    assert!(matches!(
        updater.check(CheckTrigger::Automatic, || true),
        UpdateStatus::ReadyToRestart { .. }
    ));
    Ok((app, updater))
}

#[test]
fn macos_swaps_the_bundle_and_opens_it_after_this_process_exits() -> TestResult {
    let (app, updater) = staged_app("updater_install_macos", Platform::MacosAarch64)?;
    updater.install()?;

    let bundle = app.bundle();
    assert_eq!(
        fs::read_to_string(bundle.join("Contents/MacOS/pobrs"))?,
        "#!/bin/sh\necho pobrs 0.3.0\n",
        "the new executable is in place"
    );
    assert_eq!(
        fs::read(
            app.fixture
                .root()
                .join("Applications/pobrs.app.old/Contents/MacOS/pobrs")
        )?,
        b"0.2.0",
        "the old bundle stays until the next launch"
    );
    let pid = std::process::id().to_string();
    let [command] = app
        .launcher
        .commands()
        .try_into()
        .map_err(|_| "one command")?;
    assert_eq!(command[..3], ["/bin/sh", "-c", command[2].as_str()]);
    assert!(command[2].contains("kill -0"), "{}", command[2]);
    assert_eq!(
        command[3..],
        ["sh", pid.as_str(), &bundle.to_string_lossy()]
    );

    let next_launch = app.updater_of("0.3.0")?;
    next_launch.remove_old_files()?;
    assert_eq!(
        names(&app.fixture.root().join("Applications")),
        ["pobrs.app"]
    );
    assert_eq!(names(&app.staging_dir()), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_failed_swap_puts_the_old_bundle_back() -> TestResult {
    let app = TestApp::new("updater_rollback", Platform::MacosAarch64)?;
    let bundle = app.bundle();
    let missing = app.fixture.root().join("missing.app");
    let unchanged = || -> TestResult {
        assert_eq!(fs::read(bundle.join("Contents/MacOS/pobrs"))?, b"0.2.0");
        assert_eq!(
            names(&app.fixture.root().join("Applications")),
            ["pobrs.app"]
        );
        Ok(())
    };
    assert!(replace_bundle(&missing, &bundle).is_err());
    unchanged()?;
    assert!(swap_bundle(&missing, &bundle).is_err());
    unchanged()
}

#[test]
fn an_install_that_cannot_start_the_relaunch_reports_it() -> TestResult {
    let mut app = TestApp::new("updater_relaunch_fails", Platform::MacosAarch64)?;
    app.launcher = RecordingLauncher {
        fail: true,
        ..RecordingLauncher::default()
    };
    let updater = app.updater()?;
    assert!(matches!(
        updater.check(CheckTrigger::Automatic, || true),
        UpdateStatus::ReadyToRestart { .. }
    ));
    assert!(matches!(updater.install(), Err(UpdateError::Relaunch(_))));
    assert!(matches!(
        updater.status(),
        UpdateStatus::Error {
            user_initiated: true,
            ..
        }
    ));
    Ok(())
}

#[test]
fn a_failed_install_keeps_the_staged_update_for_another_try() -> TestResult {
    let app = TestApp::new("updater_install_fails", Platform::MacosAarch64)?;
    let updater = app.updater()?;
    assert!(matches!(
        updater.check(CheckTrigger::Automatic, || true),
        UpdateStatus::ReadyToRestart { .. }
    ));
    // Without the installed bundle, the first rename of the swap fails.
    fs::remove_dir_all(app.bundle())?;
    assert!(matches!(updater.install(), Err(UpdateError::Io { .. })));
    assert!(matches!(
        updater.status(),
        UpdateStatus::Error {
            user_initiated: true,
            ..
        }
    ));
    assert_eq!(app.launcher.commands(), Vec::<Vec<String>>::new());
    assert_eq!(
        names(&app.fixture.root().join("Applications")),
        Vec::<String>::new()
    );

    write_bundle(&app.bundle(), b"0.2.0")?;
    assert!(matches!(
        updater.check(CheckTrigger::Automatic, || true),
        UpdateStatus::ReadyToRestart { .. }
    ));
    assert_eq!(
        app.transport.requests().len(),
        5,
        "the staged bundle installs without a download"
    );
    updater.install()?;
    assert_eq!(app.launcher.commands().len(), 1);
    Ok(())
}

#[test]
fn the_bundle_location_decides_if_pobrs_can_replace_itself() -> TestResult {
    let app = TestApp::new("updater_location", Platform::MacosAarch64)?;
    let exe = app.exe();
    assert_eq!(app_bundle(&exe), Some(app.bundle().as_path()));
    assert_eq!(installable_bundle(&exe), Ok(app.bundle().as_path()));
    let other = app.fixture.root().join("pobrs");
    assert_eq!(
        installable_bundle(&other),
        Err(ManualInstallReason::NotInAppBundle)
    );
    let renamed = app.fixture.root().join("Games/pobrs 2.app");
    write_bundle(&renamed, b"0.2.0")?;
    assert_eq!(
        installable_bundle(&renamed.join("Contents/MacOS/pobrs")),
        Ok(renamed.as_path()),
        "a renamed bundle updates too"
    );

    Ok(())
}

#[cfg(unix)]
#[test]
fn a_bundle_in_a_read_only_folder_needs_a_manual_install() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let fixture = pob_fixtures::DesktopFixture::new("updater_read_only")?;
    let volume = fixture.root().join("Volumes/pobrs");
    let bundle = volume.join("pobrs.app");
    write_bundle(&bundle, b"0.2.0")?;
    fs::set_permissions(&volume, fs::Permissions::from_mode(0o555))?;
    let result = installable_bundle(&bundle.join("Contents/MacOS/pobrs")).map(drop);
    fs::set_permissions(&volume, fs::Permissions::from_mode(0o755))?;
    assert_eq!(result, Err(ManualInstallReason::ReadOnlyLocation));
    Ok(())
}

#[test]
fn the_relaunch_waits_for_the_process_then_opens_the_bundle() {
    let command = relaunch_command(42, std::path::Path::new("/Applications/pobrs.app"));
    assert_eq!(command.get_program(), "/bin/sh");
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args[3..], ["42", "/Applications/pobrs.app"]);
    assert_eq!(
        args[1],
        r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; open "$2""#
    );
}

#[test]
fn windows_starts_the_verified_installer_in_passive_mode() -> TestResult {
    let (app, updater) = staged_app("updater_install_windows", Platform::WindowsX86_64)?;
    updater.install()?;
    let setup = app.staging_dir().join("0.3.0").join(WINDOWS_ASSET);
    assert_eq!(
        app.launcher.commands(),
        [vec![
            setup.to_string_lossy().into_owned(),
            "/P".into(),
            "/R".into(),
            "/NS".into()
        ]]
    );
    Ok(())
}

#[test]
fn windows_refuses_an_installer_that_changed_after_the_download() -> TestResult {
    let app = TestApp::new("updater_install_changed", Platform::WindowsX86_64)?;
    let updater = app.updater()?;
    assert!(matches!(
        updater.check(CheckTrigger::Automatic, || true),
        UpdateStatus::ReadyToRestart { .. }
    ));
    let mut changed = WINDOWS_PAYLOAD.to_vec();
    changed[0] ^= 1;
    fs::write(app.staging_dir().join("0.3.0").join(WINDOWS_ASSET), changed)?;
    assert!(matches!(updater.install(), Err(UpdateError::NothingStaged)));
    assert_eq!(app.launcher.commands(), Vec::<Vec<String>>::new());
    Ok(())
}

#[test]
fn the_next_launch_keeps_only_newer_staged_versions() -> TestResult {
    let app = TestApp::new("updater_cleanup", Platform::WindowsX86_64)?;
    for name in ["0.1.0", "0.2.0", "0.3.0", "unpack", "not-a-version"] {
        fs::create_dir_all(app.staging_dir().join(name))?;
    }
    fs::write(app.staging_dir().join("payload.part"), b"x")?;
    app.updater()?.remove_old_files()?;
    assert_eq!(names(&app.staging_dir()), ["0.3.0"]);
    Ok(())
}
