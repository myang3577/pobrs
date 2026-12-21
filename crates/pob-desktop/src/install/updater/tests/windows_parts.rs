//! Split program/data staging, helper launch, fallback to `setup.exe`, and startup cleanup on
//! Windows.

use std::fs;

use super::super::staging;
use super::super::{
    CheckTrigger, DownloadChoice, MANIFEST_URL, Platform, SIGNATURE_URL, UpdateStatus,
};
use super::{
    DATA_CONTENT_ID, DATA_PAYLOAD, DATA_URL, Served, TestApp, TestResult, WINDOWS_PAYLOAD,
    WINDOWS_PROGRAM_PAYLOAD, WINDOWS_PROGRAM_URL, WINDOWS_URL,
    assert_both_parts_download_with_progress, assert_relaunch_reuses_staged, assert_setup_command,
    names, ready_v030,
};

#[test]
fn same_data_id_stages_program_only_and_launches_helper_from_staging() -> TestResult {
    let app = TestApp::with_parts("win_parts_same_id", Platform::WindowsX86_64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    fs::write(app.installed_data_dir().join("existing.json"), b"keep-me")?;

    let updater = app.updater()?;
    assert_eq!(
        updater.check(CheckTrigger::Automatic, || true),
        ready_v030()
    );
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_PROGRAM_URL],
        "only the program part downloads when data content_id matches"
    );
    assert_eq!(
        updater.last_download(),
        Some(DownloadChoice::ProgramOnly {
            program_bytes: WINDOWS_PROGRAM_PAYLOAD.len() as u64,
            reused_data_bytes: DATA_PAYLOAD.len() as u64,
        })
    );
    assert!(
        !app.staging_dir().join("0.3.0").exists(),
        "app_data staging folder is not used for Windows parts"
    );

    let staged = app.windows_update_dir().join("0.3.0");
    assert_eq!(
        names(&staged),
        ["pobrs-update.exe", "pobrs.exe", "staged.json"],
        "data/ is not copied when the installed data matches"
    );
    assert_eq!(
        fs::read_to_string(staged.join("pobrs.exe"))?,
        "pobrs 0.3.0 windows exe\n"
    );
    assert_eq!(
        fs::read_to_string(staged.join("pobrs-update.exe"))?,
        "pobrs-update 0.3.0 windows exe\n"
    );
    assert_eq!(
        fs::read(app.installed_data_dir().join("existing.json"))?,
        b"keep-me"
    );

    assert_relaunch_reuses_staged(&app, WINDOWS_PROGRAM_URL)?;

    // Restart to update launches the helper from the staging folder with the expected flags and
    // sets its working directory to the install folder.
    updater.install()?;
    let pid = std::process::id().to_string();
    let install_dir = app.windows_install_dir();
    let helper = staged.join("pobrs-update.exe");
    assert_eq!(
        app.launcher.commands(),
        [vec![
            helper.to_string_lossy().into_owned(),
            "--pid".into(),
            pid,
            "--install-dir".into(),
            install_dir.to_string_lossy().into_owned(),
            "--staging-dir".into(),
            staged.to_string_lossy().into_owned(),
            "--version".into(),
            "0.3.0".into(),
        ]]
    );
    assert_eq!(app.launcher.current_dirs(), [Some(install_dir)]);
    Ok(())
}

#[test]
fn different_data_id_stages_both_parts_and_tracks_combined_progress() -> TestResult {
    let app = TestApp::with_parts("win_parts_diff_id", Platform::WindowsX86_64)?;
    let updater = assert_both_parts_download_with_progress(
        &app,
        WINDOWS_PROGRAM_URL,
        WINDOWS_PROGRAM_PAYLOAD.len() as u64,
    )?;

    let staged = app.windows_update_dir().join("0.3.0");
    assert_eq!(
        names(&staged),
        ["data", "pobrs-update.exe", "pobrs.exe", "staged.json"]
    );
    assert!(staged.join("data/game-data-poe1.json").is_file());
    assert!(staged.join("data/assets/Coward's Chains.webp").is_file());
    assert_eq!(
        staging::read_content_id(&staged.join("data")),
        Some(super::super::manifest::parse_sha256(DATA_CONTENT_ID)?)
    );

    updater.install()?;
    let [command] = app
        .launcher
        .commands()
        .try_into()
        .map_err(|_| "one helper command")?;
    assert_eq!(
        command[0],
        staged.join("pobrs-update.exe").to_string_lossy()
    );
    Ok(())
}

#[test]
fn missing_or_malformed_content_id_falls_back_to_setup_exe() -> TestResult {
    let full_choice = DownloadChoice::Full {
        bytes: WINDOWS_PAYLOAD.len() as u64,
    };

    let missing = TestApp::with_parts("win_parts_no_marker", Platform::WindowsX86_64)?;
    let updater = missing.updater()?;
    assert_eq!(
        updater.check(CheckTrigger::Automatic, || true),
        ready_v030()
    );
    assert_eq!(
        missing.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]
    );
    assert_eq!(updater.last_download(), Some(full_choice));
    assert!(!missing.windows_update_dir().exists());
    updater.install()?;
    assert_setup_command(&missing);

    let bad = TestApp::with_parts("win_parts_bad_marker", Platform::WindowsX86_64)?;
    bad.write_installed_data_id("not-a-sha256")?;
    let bad_updater = bad.updater()?;
    assert_eq!(
        bad_updater.check(CheckTrigger::Automatic, || true),
        ready_v030()
    );
    assert_eq!(
        bad.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL]
    );
    assert_eq!(bad_updater.last_download(), Some(full_choice));
    Ok(())
}

#[cfg(unix)]
#[test]
fn unwritable_install_dir_falls_back_to_setup_exe_without_downloading_parts() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let app = TestApp::with_parts("win_parts_readonly_fallback", Platform::WindowsX86_64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    let install_dir = app.windows_install_dir();
    fs::set_permissions(&install_dir, fs::Permissions::from_mode(0o555))?;

    let updater = app.updater()?;
    let status = updater.check(CheckTrigger::Automatic, || true);
    fs::set_permissions(&install_dir, fs::Permissions::from_mode(0o755))?;

    assert_eq!(status, ready_v030());
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL],
        "falls back to setup.exe immediately when .update cannot be created"
    );
    assert_eq!(
        updater.last_download(),
        Some(DownloadChoice::FallbackToFull {
            bytes: WINDOWS_PAYLOAD.len() as u64,
        })
    );
    updater.install()?;
    assert_setup_command(&app);
    Ok(())
}

#[test]
fn corrupted_windows_part_fails_without_fallback_and_cleans_update_dir() -> TestResult {
    let app = TestApp::with_parts("win_parts_bad_hash", Platform::WindowsX86_64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    let mut corrupted = WINDOWS_PROGRAM_PAYLOAD.to_vec();
    corrupted[0] ^= 1;
    app.transport
        .serve(WINDOWS_PROGRAM_URL, Served::Body(corrupted));

    let status = app.updater()?.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, .. } if message.contains("SHA-256")),
        "{status:?}"
    );
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, WINDOWS_PROGRAM_URL],
        "a checksum mismatch must not fall back to the full installer"
    );
    assert!(!app.windows_update_dir().join("0.3.0").exists());
    Ok(())
}

#[test]
fn program_only_staging_is_invalidated_if_installed_data_changes() -> TestResult {
    let app = TestApp::with_parts("win_parts_data_changed", Platform::WindowsX86_64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    assert_eq!(
        app.updater()?.check(CheckTrigger::Automatic, || true),
        ready_v030()
    );

    // Installed data ID changes before the user restarts to update.
    app.write_installed_data_id(&"c".repeat(64))?;
    let next = app.updater()?;
    assert_eq!(next.check(CheckTrigger::Automatic, || true), ready_v030());
    assert!(
        app.windows_update_dir().join("0.3.0/data").is_dir(),
        "re-downloaded both parts once installed data diverged"
    );
    assert_eq!(
        app.transport
            .requests()
            .iter()
            .filter(|url| *url == DATA_URL)
            .count(),
        1
    );
    Ok(())
}

#[test]
fn next_launch_cleans_windows_update_old_and_current_staging_folders() -> TestResult {
    let app = TestApp::with_parts("win_parts_cleanup", Platform::WindowsX86_64)?;
    let update_dir = app.windows_update_dir();
    for name in ["old", "0.2.0", "0.3.0", "0.4.0", "leftover"] {
        fs::create_dir_all(update_dir.join(name))?;
        fs::write(update_dir.join(name).join("file.bin"), b"x")?;
    }

    // Launching 0.3.0 removes old/, 0.2.0/, 0.3.0/, and leftover/, keeping only newer 0.4.0/.
    app.updater_of("0.3.0")?.remove_old_files()?;
    assert_eq!(names(&update_dir), ["0.4.0"]);

    // Launching 0.4.0 removes 0.4.0/ and the now-empty .update/ folder itself.
    app.updater_of("0.4.0")?.remove_old_files()?;
    assert!(!update_dir.exists());
    Ok(())
}
