//! The payload download: its size and digest checks, and the files that a failure leaves.

use super::super::{CheckTrigger, Platform, UpdateStatus};
use super::{
    MACOS_URL, Served, TestApp, TestResult, WINDOWS_ASSET, WINDOWS_PAYLOAD, WINDOWS_URL, names,
};

/// Serves `served` for the Windows payload, checks, and returns the error message.
fn failed_download(label: &str, served: Served) -> Result<String, Box<dyn std::error::Error>> {
    let app = TestApp::new(label, Platform::WindowsX86_64)?;
    app.transport.serve(WINDOWS_URL, served);
    let status = app.updater()?.check(CheckTrigger::Automatic, || true);
    let UpdateStatus::Error {
        message,
        user_initiated,
    } = status
    else {
        return Err(format!("{label}: {status:?}").into());
    };
    assert!(!user_initiated);
    assert_eq!(
        names(&app.staging_dir()),
        Vec::<String>::new(),
        "{label}: nothing of the download stays"
    );
    Ok(message)
}

#[test]
fn a_changed_payload_fails_the_digest_and_is_removed() -> TestResult {
    let mut changed = WINDOWS_PAYLOAD.to_vec();
    changed[0] ^= 1;
    let message = failed_download("updater_changed_payload", Served::Body(changed))?;
    assert!(message.contains("SHA-256"), "{message}");
    Ok(())
}

#[test]
fn a_payload_of_another_size_is_removed() -> TestResult {
    let short = WINDOWS_PAYLOAD[1..].to_vec();
    let mut long = WINDOWS_PAYLOAD.to_vec();
    long.push(b'!');
    for (label, served) in [
        ("updater_short_length", Served::Body(short.clone())),
        ("updater_short_chunked", Served::Chunked(short)),
        ("updater_long_length", Served::Body(long.clone())),
        ("updater_long_chunked", Served::Chunked(long)),
    ] {
        let message = failed_download(label, served)?;
        assert!(
            message.contains("bytes, but the manifest gives"),
            "{label}: {message}"
        );
    }
    Ok(())
}

#[test]
fn a_broken_connection_or_no_network_is_an_error() -> TestResult {
    let half = WINDOWS_PAYLOAD[..10].to_vec();
    let message = failed_download("updater_broken_download", Served::Broken(half))?;
    assert!(message.contains("reset"), "{message}");
    let message = failed_download("updater_offline_download", Served::Offline)?;
    assert!(message.contains(WINDOWS_URL), "{message}");
    Ok(())
}

#[test]
fn a_verified_payload_without_content_length_stages() -> TestResult {
    let app = TestApp::new("updater_chunked", Platform::WindowsX86_64)?;
    app.transport
        .serve(WINDOWS_URL, Served::Chunked(WINDOWS_PAYLOAD.to_vec()));
    let status = app.updater()?.check(CheckTrigger::Automatic, || true);
    assert!(
        matches!(status, UpdateStatus::ReadyToRestart { .. }),
        "{status:?}"
    );
    let staged = app.staging_dir().join("0.3.0");
    assert_eq!(names(&staged), [WINDOWS_ASSET, "staged.json"]);
    assert_eq!(std::fs::read(staged.join(WINDOWS_ASSET))?, WINDOWS_PAYLOAD);
    assert!(
        !app.transport.requests().iter().any(|url| url == MACOS_URL),
        "only the payload of the platform downloads"
    );
    Ok(())
}

#[test]
fn the_download_reports_its_progress_up_to_the_payload_size() -> TestResult {
    let fixture = pob_fixtures::DesktopFixture::new("updater_progress")?;
    let release = super::super::manifest::release(
        super::MANIFEST,
        Platform::WindowsX86_64,
        &super::version("0.2.0"),
    )?
    .ok_or("no release")?;
    let mut progress = Vec::new();
    let path = fixture.root().join("payload.part");
    super::super::download::save(
        &mut std::io::Cursor::new(WINDOWS_PAYLOAD),
        &path,
        &release.full,
        &mut |bytes| progress.push(bytes),
    )?;
    assert_eq!(progress.last(), Some(&(WINDOWS_PAYLOAD.len() as u64)));
    assert!(progress.is_sorted());
    assert!(super::super::download::matches(&path, &release.full)?);
    Ok(())
}
