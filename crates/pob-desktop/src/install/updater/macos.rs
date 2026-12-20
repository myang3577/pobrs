//! Replaces the macOS app bundle: the location check, the swap with rollback, the relaunch,
//! and the removal of the old bundle at the next launch.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::staging::remove_path;

/// Waits until the process `$1` exits, so the new app can take the instance lock, then opens
/// the bundle `$2`.
const RELAUNCH_SCRIPT: &str = r#"while kill -0 "$1" 2>/dev/null; do sleep 0.1; done; open "$2""#;

/// Why pobrs cannot replace itself, so the user must install the update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualInstallReason {
    /// The executable is not `<name>.app/Contents/MacOS/pobrs`.
    NotInAppBundle,
    /// macOS runs the app from a random read-only copy, because the user opened it from the
    /// download folder or the disk image without moving it.
    Translocated,
    /// The folder of the app bundle is read-only for this user, such as a mounted disk image.
    ReadOnlyLocation,
}

impl fmt::Display for ManualInstallReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotInAppBundle => "pobrs does not run from its app bundle",
            Self::Translocated => {
                "macOS runs pobrs from a temporary copy. Move pobrs.app to the Applications \
                 folder and open it again"
            }
            Self::ReadOnlyLocation => "pobrs cannot write to the folder of pobrs.app",
        })
    }
}

/// The app bundle of `exe`, which must be `<name>.app/Contents/MacOS/pobrs`.
pub(super) fn app_bundle(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (exe.file_name()? == "pobrs"
        && macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then_some(bundle)
}

/// The bundle that an update can replace, or why the user must install the update.
pub(super) fn installable_bundle(exe: &Path) -> Result<&Path, ManualInstallReason> {
    let bundle = app_bundle(exe).ok_or(ManualInstallReason::NotInAppBundle)?;
    if bundle
        .components()
        .any(|part| part.as_os_str() == "AppTranslocation")
    {
        return Err(ManualInstallReason::Translocated);
    }
    let parent = bundle.parent().ok_or(ManualInstallReason::NotInAppBundle)?;
    let probe = parent.join(format!(".pobrs-update-probe-{}", std::process::id()));
    fs::create_dir(&probe)
        .and_then(|()| fs::remove_dir(&probe))
        .map_err(|_| ManualInstallReason::ReadOnlyLocation)?;
    Ok(bundle)
}

/// `<bundle>.old`, the previous bundle until the next launch removes it.
pub(super) fn old_bundle(bundle: &Path) -> PathBuf {
    with_suffix(bundle, ".old")
}

/// The folder next to `bundle` that receives the new bundle before the swap.
fn incoming_bundle(bundle: &Path) -> PathBuf {
    with_suffix(bundle, ".new")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Replaces `bundle` with `staged`. It moves the staged bundle next to `bundle` first, so the two
/// renames of the swap are on one volume. On an error the old bundle stays in place, and the
/// staged bundle goes back to staging, so the user can try again.
pub(super) fn swap_bundle(staged: &Path, bundle: &Path) -> io::Result<()> {
    let incoming = incoming_bundle(bundle);
    remove_path(&incoming)?;
    if let Err(err) = move_dir(staged, &incoming) {
        let _ = remove_path(&incoming);
        return Err(err);
    }
    let result = replace_bundle(&incoming, bundle);
    if result.is_err() && move_dir(&incoming, staged).is_err() {
        // Best effort: the swap error is the one to report.
        let _ = remove_path(&incoming);
    }
    result
}

/// Renames `bundle` to `<bundle>.old`, then `incoming` to `bundle`. When the second rename
/// fails, it renames `<bundle>.old` back.
pub(super) fn replace_bundle(incoming: &Path, bundle: &Path) -> io::Result<()> {
    let old = old_bundle(bundle);
    remove_path(&old)?;
    fs::rename(bundle, &old)?;
    if let Err(err) = fs::rename(incoming, bundle) {
        fs::rename(&old, bundle)?;
        return Err(err);
    }
    Ok(())
}

/// Renames `from` to `to`, or copies it when they are on different volumes.
fn move_dir(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(err) if err.kind() == io::ErrorKind::CrossesDevices => copy_dir(from, to),
        result => result,
    }
}

/// Copies a folder of folders and regular files. `fs::copy` keeps the permissions. Any other
/// entry is an error, because the staged bundle has none.
fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    let mut pending = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((source, target)) = pending.pop() {
        fs::create_dir(&target)?;
        for entry in fs::read_dir(&source)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let destination = target.join(entry.file_name());
            if kind.is_dir() {
                pending.push((entry.path(), destination));
            } else if kind.is_file() {
                fs::copy(entry.path(), destination)?;
            } else {
                return Err(io::Error::other("the staged bundle has a link"));
            }
        }
    }
    Ok(())
}

/// The command that opens `bundle` after the process `pid` exits.
pub(super) fn relaunch_command(pid: u32, bundle: &Path) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", RELAUNCH_SCRIPT, "sh"])
        .arg(pid.to_string())
        .arg(OsString::from(bundle.as_os_str()));
    command
}

/// Removes the previous bundle and an incoming bundle of an interrupted swap.
pub(super) fn remove_old_bundles(exe: &Path) -> io::Result<()> {
    let Some(bundle) = app_bundle(exe) else {
        return Ok(());
    };
    remove_path(&old_bundle(bundle))?;
    remove_path(&incoming_bundle(bundle))
}
