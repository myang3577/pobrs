//! The update files in the app data folder: the lock, and one staging folder for each version.
//! They never go in the user folder, which a cloud service can sync.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use super::error::IoContext;
use super::manifest::{self, Release, to_hex};
use super::{Platform, UpdateError, archive, download};

const LOCK_FILE: &str = "update.lock";
/// The file inside `data/` holding its SHA-256 content ID.
pub(super) const CONTENT_ID_FILE: &str = ".content-id";
/// The file that marks a staging folder as complete and verified. The updater writes it last.
pub(super) const MARKER_FILE: &str = "staged.json";
/// The download file in a staging folder until its size and digest are checked.
pub(super) const PART_FILE: &str = "payload.part";
/// The program part download file in a staging folder until unpacked.
pub(super) const PROGRAM_PART_FILE: &str = "program.part";
/// The data part download file in a staging folder until unpacked.
pub(super) const DATA_PART_FILE: &str = "data.part";
/// The macOS bundle in a staging folder.
pub(super) const STAGED_BUNDLE: &str = "pobrs.app";

/// The update files in `<app_data_dir>`.
#[derive(Debug, Clone)]
pub(super) struct UpdatePaths {
    app_data_dir: PathBuf,
}

/// The release that a staging folder holds.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Marker {
    version: String,
    asset_name: String,
    sha256: String,
}

impl Marker {
    fn of(release: &Release) -> Self {
        Self {
            version: release.version.to_string(),
            asset_name: release.full.name.clone(),
            sha256: to_hex(&release.full.sha256),
        }
    }
}

/// The update lock. Another holder of the lock, in this process or another, gets
/// [`UpdateError::Busy`] until it drops.
#[derive(Debug)]
pub(super) struct UpdateLock(File);

impl Drop for UpdateLock {
    fn drop(&mut self) {
        // Explicitly unlock the open file description so a concurrent child spawn cannot briefly
        // hold the flock open past drop.
        let _ = self.0.unlock();
    }
}

impl UpdatePaths {
    pub(super) fn new(app_data_dir: PathBuf) -> Self {
        Self { app_data_dir }
    }

    /// `<app_data_dir>/updates/staging`.
    pub(super) fn staging_dir(&self) -> PathBuf {
        self.app_data_dir.join("updates").join("staging")
    }

    /// The staging folder of `version`.
    pub(super) fn version_dir(&self, version: &Version) -> PathBuf {
        self.staging_dir().join(version.to_string())
    }

    /// Takes the update lock without waiting.
    pub(super) fn lock(&self) -> Result<UpdateLock, UpdateError> {
        fs::create_dir_all(&self.app_data_dir).context("cannot create the app data folder")?;
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.app_data_dir.join(LOCK_FILE))
            .context("cannot open the update lock")?;
        match file.try_lock() {
            Ok(()) => Ok(UpdateLock(file)),
            Err(TryLockError::WouldBlock) => Err(UpdateError::Busy),
            Err(TryLockError::Error(source)) => Err(UpdateError::Io {
                context: "cannot take the update lock",
                source,
            }),
        }
    }

    /// Marks the staging folder of `release` as complete. Call it only after its payload passed
    /// all checks.
    pub(super) fn mark_staged(&self, release: &Release) -> Result<(), UpdateError> {
        let dir = self.version_dir(&release.version);
        write_json_atomic(&dir.join(MARKER_FILE), &Marker::of(release))
    }

    /// Whether the staging folder holds a complete and verified payload of `release`. A Windows
    /// installer gets its digest checked again; a macOS bundle gets its files checked.
    pub(super) fn is_staged(&self, release: &Release, platform: Platform) -> bool {
        let dir = self.version_dir(&release.version);
        let marker = fs::read(dir.join(MARKER_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Marker>(&bytes).ok());
        if marker != Some(Marker::of(release)) {
            return false;
        }
        match platform {
            Platform::MacosAarch64 => archive::validate_bundle(&dir.join(STAGED_BUNDLE)).is_ok(),
            Platform::WindowsX86_64 => {
                download::matches(&dir.join(&release.full.name), &release.full).unwrap_or(false)
            }
        }
    }

    /// Removes the staging folders of versions up to `current`, and folders that are not a
    /// version, such as a partial download of an interrupted run.
    pub(super) fn remove_old(&self, current: &Version) -> io::Result<()> {
        remove_old_versions(&self.staging_dir(), current).map(drop)
    }
}

/// Removes entries inside `dir` except folders whose names parse as a version strictly newer than
/// `current`. Returns whether any newer entry was kept. A missing `dir` returns `Ok(false)`.
pub(super) fn remove_old_versions(dir: &Path, current: &Version) -> io::Result<bool> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    let mut kept_any = false;
    for entry in entries {
        let entry = entry?;
        let keep = entry
            .file_name()
            .to_str()
            .and_then(|name| Version::parse(name).ok())
            .is_some_and(|version| version.cmp_precedence(current).is_gt());
        if keep {
            kept_any = true;
        } else {
            remove_path(&entry.path())?;
        }
    }
    Ok(kept_any)
}

/// Serializes `value` as JSON and writes it to `path` via a sibling `.tmp` file and rename so
/// the marker appears complete or not at all.
pub(super) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), UpdateError> {
    let bytes = serde_json::to_vec(value).map_err(|err| UpdateError::Manifest(err.to_string()))?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    File::create(&tmp)
        .and_then(|mut file| file.write_all(&bytes).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&tmp, path))
        .context("cannot mark the update ready")
}

/// Reads and parses `<data_dir>/.content-id` as a SHA-256 digest. Returns `None` when the file is
/// missing, unreadable, or does not contain a valid 64-character hex digest.
pub(super) fn read_content_id(data_dir: &Path) -> Option<[u8; 32]> {
    let mut text = String::new();
    File::open(data_dir.join(CONTENT_ID_FILE))
        .ok()?
        .take(128)
        .read_to_string(&mut text)
        .ok()?;
    manifest::parse_sha256(text.trim()).ok()
}

/// Removes a file or a folder with its content. A missing path is fine.
pub(super) fn remove_path(path: &Path) -> io::Result<()> {
    let result = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(err) => Err(err),
    };
    match result {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
