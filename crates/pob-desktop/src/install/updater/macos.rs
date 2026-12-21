//! Replaces the macOS app bundle: the location check, the swap with rollback, the relaunch,
//! and the removal of the old bundle at the next launch.

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::manifest;
use super::staging::remove_path;

/// The file inside `data/` holding its SHA-256 content ID.
pub(super) const CONTENT_ID_FILE: &str = ".content-id";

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

/// The bundled game data folder inside a macOS app `bundle`.
pub(super) fn bundle_data_dir(bundle: &Path) -> PathBuf {
    bundle.join("Contents/Resources/data")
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

/// Copies `from` to `to` using APFS copy-on-write cloning on macOS, falling back to a recursive
/// copy when cloning fails (for example across volumes).
pub(super) fn clone_or_copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    clone_or_copy_dir_with(from, to, clone_dir)
}

/// Copies `from` to `to` with `clone`, falling back to a recursive copy when `clone` returns an
/// error. Any partial folder left by a failed clone is removed before the copy starts.
pub(super) fn clone_or_copy_dir_with(
    from: &Path,
    to: &Path,
    clone: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    // Strip any trailing slash so BSD `cp -R` copies the folder itself rather than its contents.
    let from = from.components().as_path();
    remove_path(to)?;
    if clone(from, to).is_ok() {
        return Ok(());
    }
    remove_path(to)?;
    copy_dir(from, to)
}

#[cfg(target_os = "macos")]
fn clone_dir(from: &Path, to: &Path) -> io::Result<()> {
    // Workspace lints forbid `unsafe_code`; `/bin/cp -cR` invokes `clonefile(2)` safely on APFS.
    let status = Command::new("/bin/cp")
        .args(["-cR", "--"])
        .arg(from)
        .arg(to)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("cp -cR exited with {status}")))
    }
}

#[cfg(not(target_os = "macos"))]
fn clone_dir(_from: &Path, _to: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "APFS cloning is only available on macOS",
    ))
}

/// Verifies the code signature of a staged macOS app bundle with
/// `codesign --verify --deep --strict`.
pub(super) fn verify_bundle_signature(bundle: &Path) -> Result<(), String> {
    let output = Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(bundle)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("cannot run codesign: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        if stderr.is_empty() {
            Err(format!("codesign exited with {}", output.status))
        } else {
            Err(stderr)
        }
    }
}

/// Removes the previous bundle and an incoming bundle of an interrupted swap.
pub(super) fn remove_old_bundles(exe: &Path) -> io::Result<()> {
    let Some(bundle) = app_bundle(exe) else {
        return Ok(());
    };
    remove_path(&old_bundle(bundle))?;
    remove_path(&incoming_bundle(bundle))
}
