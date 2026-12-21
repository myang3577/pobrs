//! Split program/data updates on macOS: content-ID matching, APFS clone and copy fallback,
//! progress across downloaded parts, signature verification and one-time fallback to the full
//! payload, and keeping Windows on the full installer path.

use std::fs;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use pob_fixtures::DesktopFixture;

use super::super::macos::{self, clone_or_copy_dir_with};
use super::super::{
    CheckTrigger, DownloadChoice, MANIFEST_URL, Platform, SIGNATURE_URL, UpdateStatus,
};
use super::{
    DATA_CONTENT_ID, DATA_PAYLOAD, DATA_URL, MACOS_PAYLOAD, MACOS_PROGRAM_PAYLOAD,
    MACOS_PROGRAM_URL, MACOS_URL, Served, TestApp, TestResult, WINDOWS_ASSET, WINDOWS_URL, names,
    version,
};

fn ready() -> UpdateStatus {
    UpdateStatus::ReadyToRestart {
        version: version("0.3.0"),
        notes_url: "https://github.com/myang3577/pobrs/releases/tag/v0.3.0".to_owned(),
    }
}

/// Runs a parts-manifest automatic check on `app`, asserts `ReadyToRestart` and expected
/// request URLs, and returns the updater for further assertions.
fn assert_staged_requests(
    app: &TestApp,
    expected_requests: &[&str],
    expected_choice: DownloadChoice,
    reason: &str,
) -> Result<super::super::Updater, Box<dyn std::error::Error>> {
    let updater = app.updater()?;
    assert_eq!(updater.check(CheckTrigger::Automatic, || true), ready());
    assert_eq!(app.transport.requests(), expected_requests, "{reason}");
    assert_eq!(updater.last_download(), Some(expected_choice), "{reason}");
    Ok(updater)
}

fn assert_corrupted_part_fails(
    label: &str,
    installed_id: &str,
    part_url: &str,
    part_bytes: &[u8],
    expected_requests: &[&str],
) -> TestResult {
    let app = TestApp::with_parts(label, Platform::MacosAarch64)?;
    app.write_installed_data_id(installed_id)?;
    let mut corrupted = part_bytes.to_vec();
    corrupted[0] ^= 1;
    app.transport.serve(part_url, Served::Body(corrupted));
    let status = app.updater()?.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, .. } if message.contains("SHA-256")),
        "{label}: {status:?}"
    );
    assert_eq!(
        app.transport.requests(),
        expected_requests,
        "{label}: a hash mismatch must not fall back to the full payload"
    );
    assert_eq!(names(&app.staging_dir()), Vec::<String>::new());
    Ok(())
}

#[test]
fn same_data_id_downloads_only_program_part_and_clones_installed_data() -> TestResult {
    let app = TestApp::with_parts("updater_parts_same_id", Platform::MacosAarch64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    fs::create_dir_all(app.installed_data_dir().join("assets"))?;
    fs::write(
        app.installed_data_dir().join("assets/cloned-marker.txt"),
        b"from-installed-bundle",
    )?;

    let updater = assert_staged_requests(
        &app,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL],
        DownloadChoice::ProgramOnly {
            program_bytes: MACOS_PROGRAM_PAYLOAD.len() as u64,
            reused_data_bytes: DATA_PAYLOAD.len() as u64,
        },
        "only the program part downloads when data content_id matches",
    )?;
    assert_eq!(app.verifier.calls(), 1);

    let staged = app.staging_dir().join("0.3.0");
    assert_eq!(names(&staged), ["pobrs.app", "staged.json"]);
    assert_eq!(
        fs::read_to_string(staged.join("pobrs.app/Contents/MacOS/pobrs"))?,
        "#!/bin/sh\necho pobrs 0.3.0\n"
    );
    assert_eq!(
        fs::read(staged.join("pobrs.app/Contents/Resources/data/assets/cloned-marker.txt"))?,
        b"from-installed-bundle",
        "installed data/ was cloned into the staged bundle"
    );
    assert_eq!(
        macos::read_content_id(&staged.join("pobrs.app/Contents/Resources/data")),
        Some(super::super::manifest::parse_sha256(DATA_CONTENT_ID)?)
    );

    // After a restart, the staged update is recognized without another download.
    let relaunched = app.updater()?;
    assert_eq!(relaunched.check(CheckTrigger::User, || false), ready());
    assert_eq!(
        app.transport
            .requests()
            .iter()
            .filter(|url| *url == MACOS_PROGRAM_URL)
            .count(),
        1
    );

    // Installing swaps the bundle and records the relaunch command.
    updater.install()?;
    assert_eq!(
        fs::read(
            app.bundle()
                .join("Contents/Resources/data/assets/cloned-marker.txt")
        )?,
        b"from-installed-bundle"
    );
    assert_eq!(app.launcher.commands().len(), 1);
    Ok(())
}

#[test]
fn different_data_id_downloads_both_parts_and_tracks_combined_progress() -> TestResult {
    let app = TestApp::with_parts("updater_parts_diff_id", Platform::MacosAarch64)?;
    app.write_installed_data_id(&"a".repeat(64))?;
    let updater = app.updater()?;

    // Observe the Download status right as the second part starts downloading.
    let observed = Arc::new(Mutex::new(None));
    let observed_hook = Arc::clone(&observed);
    let watcher = updater.clone();
    app.transport.on_request(DATA_URL, move || {
        *observed_hook.lock().unwrap_or_else(PoisonError::into_inner) = Some(watcher.status());
    });

    assert_eq!(updater.check(CheckTrigger::Automatic, || true), ready());
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL, DATA_URL],
        "both program and data parts download when content_id differs"
    );
    let program_bytes = MACOS_PROGRAM_PAYLOAD.len() as u64;
    let data_bytes = DATA_PAYLOAD.len() as u64;
    assert_eq!(
        updater.last_download(),
        Some(DownloadChoice::ProgramAndData {
            program_bytes,
            data_bytes,
        })
    );
    assert_eq!(
        *observed.lock().unwrap_or_else(PoisonError::into_inner),
        Some(UpdateStatus::Downloading {
            version: version("0.3.0"),
            downloaded: program_bytes,
            total: program_bytes + data_bytes,
        }),
        "progress covers both parts continuously"
    );
    assert_eq!(app.verifier.calls(), 1);

    let staged_data = app
        .staging_dir()
        .join("0.3.0/pobrs.app/Contents/Resources/data");
    assert!(staged_data.join("game-data-poe1.json").is_file());
    assert!(staged_data.join("assets/Coward's Chains.webp").is_file());
    assert_eq!(
        macos::read_content_id(&staged_data),
        Some(super::super::manifest::parse_sha256(DATA_CONTENT_ID)?)
    );
    Ok(())
}

#[test]
fn missing_or_unreadable_content_id_uses_full_payload() -> TestResult {
    let full_choice = DownloadChoice::Full {
        bytes: MACOS_PAYLOAD.len() as u64,
    };
    let app = TestApp::with_parts("updater_parts_no_marker", Platform::MacosAarch64)?;
    assert_staged_requests(
        &app,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_URL],
        full_choice,
        "missing .content-id downloads the full payload",
    )?;

    let bad = TestApp::with_parts("updater_parts_bad_marker", Platform::MacosAarch64)?;
    bad.write_installed_data_id("not-a-sha256")?;
    assert_staged_requests(
        &bad,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_URL],
        full_choice,
        "malformed .content-id downloads the full payload",
    )?;
    Ok(())
}

#[test]
fn wrong_hash_of_a_part_fails_without_fallback_and_stages_nothing() -> TestResult {
    assert_corrupted_part_fails(
        "updater_parts_bad_prog_hash",
        DATA_CONTENT_ID,
        MACOS_PROGRAM_URL,
        MACOS_PROGRAM_PAYLOAD,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL],
    )?;
    assert_corrupted_part_fails(
        "updater_parts_bad_data_hash",
        &"b".repeat(64),
        DATA_URL,
        DATA_PAYLOAD,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL, DATA_URL],
    )
}

#[test]
fn failed_verification_discards_staging_and_falls_back_to_full_payload_once() -> TestResult {
    let app = TestApp::with_parts("updater_parts_verify_fallback", Platform::MacosAarch64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    fs::write(app.installed_data_dir().join("stale.txt"), b"tampered")?;
    app.verifier.fail_first(1);

    assert_staged_requests(
        &app,
        &[MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL, MACOS_URL],
        DownloadChoice::FallbackToFull {
            bytes: MACOS_PAYLOAD.len() as u64,
        },
        "verification failure on parts falls back to the full payload once",
    )?;
    assert_eq!(app.verifier.calls(), 2);

    let staged = app.staging_dir().join("0.3.0");
    assert_eq!(names(&staged), ["pobrs.app", "staged.json"]);
    assert!(
        !staged
            .join("pobrs.app/Contents/Resources/data/stale.txt")
            .exists(),
        "parts staging was discarded before unpacking the full payload"
    );
    assert!(
        staged
            .join("pobrs.app/Contents/Resources/data/game-data-poe1.json")
            .is_file()
    );
    Ok(())
}

#[test]
fn failed_verification_on_fallback_stops_and_leaves_nothing_staged() -> TestResult {
    let app = TestApp::with_parts("updater_parts_verify_always_fail", Platform::MacosAarch64)?;
    app.write_installed_data_id(DATA_CONTENT_ID)?;
    app.verifier.always_fail();

    let status = app.updater()?.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(&status, UpdateStatus::Error { message, .. } if message.contains("signature verification")),
        "{status:?}"
    );
    assert_eq!(
        app.transport.requests(),
        [MANIFEST_URL, SIGNATURE_URL, MACOS_PROGRAM_URL, MACOS_URL],
        "fallback happens at most once"
    );
    assert_eq!(app.verifier.calls(), 2);
    assert_eq!(names(&app.staging_dir()), Vec::<String>::new());
    Ok(())
}

#[test]
fn windows_keeps_full_installer_path_even_when_manifest_has_parts() -> TestResult {
    let app = TestApp::with_parts("updater_parts_windows_full", Platform::WindowsX86_64)?;
    assert_staged_requests(
        &app,
        &[MANIFEST_URL, SIGNATURE_URL, WINDOWS_URL],
        DownloadChoice::Full {
            bytes: super::WINDOWS_PAYLOAD.len() as u64,
        },
        "Windows keeps the full setup.exe path",
    )?;
    assert_eq!(
        names(&app.staging_dir().join("0.3.0")),
        [WINDOWS_ASSET, "staged.json"]
    );
    Ok(())
}

#[test]
fn clone_fallback_copies_recursively_and_cleans_partial_clone_state() -> TestResult {
    let fixture = DesktopFixture::new("updater_clone_fallback")?;
    let source = fixture.root().join("installed-data");
    let target = fixture.root().join("staged-data");
    fs::create_dir_all(source.join("nested/deep"))?;
    fs::write(source.join(".content-id"), format!("{DATA_CONTENT_ID}\n"))?;
    fs::write(source.join("nested/deep/item.json"), b"{\"ok\":true}")?;

    clone_or_copy_dir_with(&source, &target, |_from, to| {
        // Simulate a failed cross-volume clone that leaves a partial folder behind.
        fs::create_dir_all(to)?;
        fs::write(to.join("partial-junk"), b"broken")?;
        Err(io::Error::from(io::ErrorKind::CrossesDevices))
    })?;

    assert!(!target.join("partial-junk").exists());
    assert_eq!(
        fs::read_to_string(target.join(".content-id"))?,
        format!("{DATA_CONTENT_ID}\n")
    );
    assert_eq!(
        fs::read(target.join("nested/deep/item.json"))?,
        b"{\"ok\":true}"
    );
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn real_codesign_verifies_ad_hoc_signed_bundle_and_detects_tampered_data() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    use super::super::{BundleVerifier, CodesignVerifier};

    let fixture = DesktopFixture::new("updater_real_codesign")?;
    let bundle = fixture.root().join("pobrs.app");
    let contents = bundle.join("Contents");
    let data = contents.join("Resources/data");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir_all(data.join("assets"))?;
    fs::write(
        contents.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>pobrs</string>
<key>CFBundleIdentifier</key><string>com.myang3577.pobrs.test</string>
<key>CFBundleName</key><string>pobrs</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>1</string>
</dict></plist>
"#,
    )?;
    let exe = contents.join("MacOS/pobrs");
    fs::write(&exe, b"#!/bin/sh\necho pobrs\n")?;
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
    fs::write(data.join("assets/file.txt"), b"sealed-data")?;
    fs::write(data.join(".content-id"), format!("{DATA_CONTENT_ID}\n"))?;

    let sign = Command::new("/usr/bin/codesign")
        .args(["-s", "-", "--deep"])
        .arg(&bundle)
        .output()?;
    assert!(
        sign.status.success(),
        "codesign -s - failed: {}",
        String::from_utf8_lossy(&sign.stderr)
    );

    let verifier = CodesignVerifier;
    verifier
        .verify(&bundle)
        .map_err(|err| format!("expected signed bundle to verify: {err}"))?;

    // Save a clean APFS clone of `data/`, tamper with the bundle's `data/`, and verify that
    // codesign rejects the modified bundle.
    let backup_data = fixture.root().join("backup-data");
    macos::clone_or_copy_dir(&data, &backup_data)?;
    fs::write(data.join("assets/file.txt"), b"tampered-data")?;
    assert!(
        verifier.verify(&bundle).is_err(),
        "codesign must reject a bundle whose data/ does not match the seal"
    );

    // Clone the clean `data/` back into the bundle and check codesign passes again.
    macos::clone_or_copy_dir(&backup_data, &data)?;
    verifier
        .verify(&bundle)
        .map_err(|err| format!("expected bundle with cloned data to verify: {err}"))?;
    Ok(())
}
