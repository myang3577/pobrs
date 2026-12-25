//! Data patches: an update with the installed data of an older release downloads only the files
//! that changed, on both platforms, and gets the full payload when the result is not the data of
//! the release.

use std::fs;
use std::io;
use std::path::PathBuf;

use pob_fixtures::DesktopFixture;

use super::super::data_patch;
use super::super::manifest::parse_sha256;
use super::super::{
    CheckTrigger, DownloadChoice, MANIFEST_URL, Platform, SIGNATURE_URL, UpdateError, Updater,
    archive,
};
use super::{
    DATA_CONTENT_ID, DATA_PAYLOAD, MACOS_PAYLOAD, MACOS_PROGRAM_PAYLOAD, MACOS_PROGRAM_URL,
    MACOS_URL, TestApp, TestResult, WINDOWS_PAYLOAD, WINDOWS_PROGRAM_PAYLOAD, WINDOWS_PROGRAM_URL,
    WINDOWS_URL, assert_relaunch_reuses_staged, names, ready_v030,
};

/// The patch from the data of 0.2.0 to the data of 0.3.0.
pub(super) const PAYLOAD: &[u8] = include_bytes!("fixtures/data-patch.tar.gz");
pub(super) const URL: &str = "https://github.com/myang3577/pobrs/releases/download/v0.3.0/pobrs_0.3.0_data_from_0.2.0.tar.gz";
/// The content ID of the data that the patch changes, see [`write_old_data`].
pub(super) const OLD_CONTENT_ID: &str =
    "cc1c3164d2c8a723ddf80f0fb1d1b73c9cd847a862625aa18a55bf8f18b966a9";
/// The file `assets/Coward's Chains.webp` of the data fixtures.
const COWARDS: &[u8] = b"art\n";

/// A platform with its program part, its full payload, and its staging folder.
struct Case {
    platform: Platform,
    program_url: &'static str,
    program_bytes: u64,
    full_url: &'static str,
    full_bytes: u64,
}

const CASES: [Case; 2] = [
    Case {
        platform: Platform::MacosAarch64,
        program_url: MACOS_PROGRAM_URL,
        program_bytes: MACOS_PROGRAM_PAYLOAD.len() as u64,
        full_url: MACOS_URL,
        full_bytes: MACOS_PAYLOAD.len() as u64,
    },
    Case {
        platform: Platform::WindowsX86_64,
        program_url: WINDOWS_PROGRAM_URL,
        program_bytes: WINDOWS_PROGRAM_PAYLOAD.len() as u64,
        full_url: WINDOWS_URL,
        full_bytes: WINDOWS_PAYLOAD.len() as u64,
    },
];

/// Writes the installed data that the patch changes: another `game-data-poe1.json`,
/// one file more, and one file that is the same.
fn write_old_data(app: &TestApp) -> io::Result<()> {
    let data = app.installed_data_dir();
    fs::create_dir_all(data.join("assets"))?;
    fs::write(
        data.join("game-data-poe1.json"),
        "{\"version\":\"0.2.0\"}\n",
    )?;
    fs::write(data.join("assets/gone.webp"), "gone")?;
    fs::write(data.join("assets/Coward's Chains.webp"), COWARDS)?;
    app.write_installed_data_id(OLD_CONTENT_ID)
}

impl Case {
    /// Runs an automatic check of an app with the data that the patch changes, after `change`, and
    /// asserts the requests after the ones of the manifest.
    fn update(
        &self,
        label: &str,
        change: impl FnOnce(&TestApp) -> io::Result<()>,
        downloads: &[&str],
    ) -> Result<(TestApp, Updater), Box<dyn std::error::Error>> {
        let app = TestApp::with_parts(&format!("{label}_{}", self.platform.key()), self.platform)?;
        write_old_data(&app)?;
        change(&app)?;
        let updater = app.updater()?;
        assert_eq!(
            updater.check(CheckTrigger::Automatic, || true),
            ready_v030()
        );
        assert_eq!(
            app.transport.requests(),
            [&[MANIFEST_URL, SIGNATURE_URL], downloads].concat()
        );
        Ok((app, updater))
    }

    fn staged(&self, app: &TestApp) -> PathBuf {
        match self.platform {
            Platform::MacosAarch64 => app.staging_dir().join("0.3.0"),
            Platform::WindowsX86_64 => app.windows_update_dir().join("0.3.0"),
        }
    }

    fn staged_data(&self, app: &TestApp) -> PathBuf {
        match self.platform {
            Platform::MacosAarch64 => self.staged(app).join("pobrs.app/Contents/Resources/data"),
            Platform::WindowsX86_64 => self.staged(app).join("data"),
        }
    }
}

#[test]
fn data_of_an_older_release_downloads_only_the_patch() -> TestResult {
    for case in CASES {
        let downloads = [case.program_url, URL];
        let (app, updater) = case.update("updater_patch", |_| Ok(()), &downloads)?;
        assert_eq!(
            updater.last_download(),
            Some(DownloadChoice::ProgramAndPatch {
                program_bytes: case.program_bytes,
                patch_bytes: PAYLOAD.len() as u64,
            })
        );

        let data = case.staged_data(&app);
        assert_eq!(
            names(&data),
            [".content-id", "assets", "game-data-poe1.json"]
        );
        assert_eq!(names(&data.join("assets")), ["Coward's Chains.webp"]);
        assert_eq!(
            fs::read_to_string(data.join("game-data-poe1.json"))?,
            "{\"version\":\"0.3.0\"}\n"
        );
        assert_eq!(
            data_patch::content_id(&data)?,
            parse_sha256(DATA_CONTENT_ID)?
        );
        assert!(!case.staged(&app).join("patch").exists());
        assert_eq!(
            data_patch::content_id(&app.installed_data_dir())?,
            parse_sha256(OLD_CONTENT_ID)?,
            "the installed data does not change"
        );
        assert_relaunch_reuses_staged(&app, URL)?;
    }
    Ok(())
}

#[test]
fn damaged_installed_data_gets_the_full_payload() -> TestResult {
    for case in CASES {
        let (_app, updater) = case.update(
            "updater_patch_damaged",
            |app| fs::write(app.installed_data_dir().join("assets/extra.webp"), "extra"),
            &[case.program_url, URL, case.full_url],
        )?;
        assert_eq!(
            updater.last_download(),
            Some(DownloadChoice::FallbackToFull {
                bytes: case.full_bytes
            })
        );
    }
    Ok(())
}

#[test]
fn the_content_id_is_the_one_of_the_release_script() -> TestResult {
    let fixture = DesktopFixture::new("updater_content_id")?;
    let payload = fixture.root().join("data.tar.gz");
    fs::write(&payload, DATA_PAYLOAD)?;
    archive::unpack_data(&payload, fixture.root())?;
    let data = fixture.root().join("data");
    assert_eq!(fs::read(data.join("assets/Coward's Chains.webp"))?, COWARDS);
    assert_eq!(
        data_patch::content_id(&data)?,
        parse_sha256(DATA_CONTENT_ID)?
    );
    Ok(())
}

#[test]
fn a_patch_removes_only_files_of_the_data() -> TestResult {
    for removed in [
        "../outside.txt",
        "data/../outside.txt",
        "outside.txt",
        "data",
    ] {
        let fixture = DesktopFixture::new("updater_patch_unsafe")?;
        let root = fixture.root();
        fs::create_dir_all(root.join("installed"))?;
        fs::create_dir_all(root.join("staged"))?;
        fs::write(root.join("staged/outside.txt"), "keep")?;
        let payload = root.join("patch.tar.gz");
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            fs::File::create(&payload)?,
            flate2::Compression::fast(),
        ));
        let mut header = tar::Header::new_gnu();
        header.set_size(removed.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, "data/.removed", removed.as_bytes())?;
        tar.into_inner()?.finish()?;

        let result = data_patch::apply(
            &payload,
            &root.join("installed"),
            &root.join("staged"),
            &root.join("work"),
            &[0; 32],
        );
        assert!(
            matches!(&result, Err(UpdateError::Verification(reason)) if reason.contains("unsafe path")),
            "{removed}: {result:?}"
        );
        assert!(root.join("staged/outside.txt").exists(), "{removed}");
    }
    Ok(())
}
