//! Windows update staging, swap helper launch, NSIS fallback launch, and startup cleanup.
//!
//! Split update parts unpack into `<install_dir>/.update/<version>/` on the same volume as the
//! installation. At Restart to Update, `pobrs.exe` starts `pobrs-update.exe` from that staging
//! folder and exits. At the next launch, [`remove_old_updates`] deletes `.update/old/`, installed
//! or older version staging folders, and `.update/` itself once empty.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;
use serde::{Deserialize, Serialize};

use super::UpdateError;
use super::manifest::{Release, to_hex};
use super::staging::{MARKER_FILE, read_content_id, remove_old_versions, write_json_atomic};

/// Folder inside the Windows install directory that holds staged version folders and `old/`.
pub(super) const UPDATE_DIR: &str = ".update";
/// Name of the main Windows executable.
pub(super) const APP_EXE: &str = "pobrs.exe";
/// Name of the Windows restart swap helper executable.
pub(super) const HELPER_EXE: &str = "pobrs-update.exe";
/// Name of the bundled game data folder next to `pobrs.exe`.
pub(super) const DATA_DIR: &str = "data";

/// The installer options: `/P` shows only a progress bar, `/R` starts pobrs when it is done, and
/// `/NS` does not create the shortcuts again.
const INSTALLER_ARGS: [&str; 3] = ["/P", "/R", "/NS"];

/// Marker written last into `<install_dir>/.update/<version>/staged.json` once Windows parts are
/// unpacked and verified.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PartsMarker {
    version: String,
    program_name: String,
    program_sha256: String,
    data_content_id: String,
    data_sha256: Option<String>,
}

impl PartsMarker {
    fn of(release: &Release, has_data: bool) -> Option<Self> {
        let parts = release.parts.as_ref()?;
        Some(Self {
            version: release.version.to_string(),
            program_name: parts.program.name.clone(),
            program_sha256: to_hex(&parts.program.sha256),
            data_content_id: to_hex(&parts.data.content_id),
            data_sha256: has_data.then(|| to_hex(&parts.data.asset.sha256)),
        })
    }
}

/// Returns the Windows install folder containing `exe`, or `None` if `exe` has no parent folder.
pub(super) fn install_dir(exe: &Path) -> Option<&Path> {
    exe.parent().filter(|parent| !parent.as_os_str().is_empty())
}

/// Returns `<install_dir>/.update`, or `None` if `exe` has no parent folder.
pub(super) fn update_root(exe: &Path) -> Option<PathBuf> {
    Some(install_dir(exe)?.join(UPDATE_DIR))
}

/// Returns `<install_dir>/.update/<version>`, or `None` if `exe` has no parent folder.
pub(super) fn version_dir(exe: &Path, version: &Version) -> Option<PathBuf> {
    Some(update_root(exe)?.join(version.to_string()))
}

/// Returns `<install_dir>/data`, or `None` if `exe` has no parent folder.
pub(super) fn installed_data_dir(exe: &Path) -> Option<PathBuf> {
    Some(install_dir(exe)?.join(DATA_DIR))
}

/// Writes `staged.json` atomically into `dir` after Windows parts staging finishes.
pub(super) fn write_staged_marker(
    dir: &Path,
    release: &Release,
    has_data: bool,
) -> Result<(), UpdateError> {
    let marker = PartsMarker::of(release, has_data)
        .ok_or_else(|| UpdateError::Manifest("release has no parts".to_owned()))?;
    write_json_atomic(&dir.join(MARKER_FILE), &marker)
}

/// Reports whether `<install_dir>/.update/<version>/` holds a complete staged parts update for
/// `release`.
pub(super) fn is_parts_staged(exe: &Path, release: &Release) -> bool {
    let Some(parts) = release.parts.as_ref() else {
        return false;
    };
    let Some(dir) = version_dir(exe, &release.version) else {
        return false;
    };
    let Some(marker) = fs::read(dir.join(MARKER_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<PartsMarker>(&bytes).ok())
    else {
        return false;
    };
    let expected = PartsMarker::of(release, marker.data_sha256.is_some());
    if Some(&marker) != expected.as_ref() {
        return false;
    }
    if !dir.join(APP_EXE).is_file() || !dir.join(HELPER_EXE).is_file() {
        return false;
    }
    let staged_data = dir.join(DATA_DIR);
    if marker.data_sha256.is_some() {
        staged_data.is_dir() && read_content_id(&staged_data) == Some(parts.data.content_id)
    } else {
        !staged_data.exists()
            && installed_data_dir(exe).and_then(|data| read_content_id(&data))
                == Some(parts.data.content_id)
    }
}

/// The command that runs the staged `pobrs-update.exe` from `<install_dir>/.update/<version>/`.
/// Sets the working directory to `install_dir` so the helper does not hold a directory handle on
/// the staging folder.
pub(super) fn helper_command(pid: u32, install_dir: &Path, version: &Version) -> Command {
    let helper = install_dir
        .join(UPDATE_DIR)
        .join(version.to_string())
        .join(HELPER_EXE);
    let mut command = Command::new(helper);
    command
        .current_dir(install_dir)
        .arg("--pid")
        .arg(pid.to_string())
        .arg("--install-dir")
        .arg(install_dir)
        .arg("--version")
        .arg(version.to_string());
    command
}

/// The command that runs the staged installer `setup`. The app must quit after it starts, because
/// the installer replaces the running executable.
pub(super) fn installer_command(setup: &Path) -> Command {
    let mut command = Command::new(setup);
    command.args(INSTALLER_ARGS);
    command
}

/// Removes `.update/old/`, staging folders of versions up to `current`, and any non-version
/// entries under `<install_dir>/.update/`. Removes `.update/` itself when empty.
pub(super) fn remove_old_updates(exe: &Path, current: &Version) -> io::Result<()> {
    let Some(root) = update_root(exe) else {
        return Ok(());
    };
    if !remove_old_versions(&root, current)? {
        let _ = fs::remove_dir(&root);
    }
    Ok(())
}
