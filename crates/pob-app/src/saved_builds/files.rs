//! File operations that never replace a file by mistake and never leave a file half written.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Counter that makes the temporary file names of one process unique.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
/// Maximum attempts to open a fresh temporary file when stale `.tmp-*` files exist.
const MAX_TEMP_ATTEMPTS: usize = 16;

/// Returns true if `path` is a regular file and not a symlink.
pub(super) fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

/// Returns true if `path` is a directory and not a symlink.
pub(super) fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn open_unique_temp(dir: &Path, counter: &AtomicU64) -> std::io::Result<(PathBuf, fs::File)> {
    let pid = std::process::id();
    for attempt in 0..MAX_TEMP_ATTEMPTS {
        let unique = counter.fetch_add(1, Ordering::Relaxed);
        // The extension is not that of a build, so the build list never shows the file.
        let temp = dir.join(format!(".pobrs-{pid}-{unique}.tmp"));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(err)
                if err.kind() == ErrorKind::AlreadyExists && attempt + 1 < MAX_TEMP_ATTEMPTS => {}
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        ErrorKind::AlreadyExists,
        "exhausted temporary file attempts",
    ))
}

/// Writes to a temporary file in the directory of `path` and renames it to `path`. A failure
/// never truncates `path`, and the rename replaces a symlink at `path` instead of following it.
pub(super) fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomically_with_counter(path, bytes, &TEMP_COUNTER)
}

pub(super) fn write_atomically_with_counter(
    path: &Path,
    bytes: &[u8],
    counter: &AtomicU64,
) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("the path has no directory"))?;
    let (temp, mut file) = open_unique_temp(dir, counter)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        // Best effort: only runs after `open_unique_temp` created `temp`.
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Runs `fill`, which puts a file at `path`, only if nothing exists at `path`. It first creates an
/// empty file, so another program cannot put a file there that `fill` then replaces.
pub(super) fn fill_new_file(
    path: &Path,
    fill: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    drop(OpenOptions::new().write(true).create_new(true).open(path)?);
    let result = fill();
    if result.is_err() {
        // Best effort: the file is the empty one that this function created.
        let _ = fs::remove_file(path);
    }
    result
}

/// Returns true if `from` and `to` differ only in the case of the last part, and a file system that
/// ignores case has no other entry at `to`. A rename then cannot replace another file.
pub(super) fn is_case_change(from: &Path, to: &Path) -> bool {
    let name_of = |path: &Path| Some(path.file_name()?.to_str()?.to_owned());
    let (Some(from_name), Some(to_name)) = (name_of(from), name_of(to)) else {
        return false;
    };
    let has_exact = |name: &str| {
        to.parent()
            .and_then(|dir| fs::read_dir(dir).ok())
            .is_some_and(|mut entries| {
                entries.any(|entry| entry.is_ok_and(|entry| entry.file_name() == name))
            })
    };
    from.parent() == to.parent()
        && from_name != to_name
        && from_name.to_lowercase() == to_name.to_lowercase()
        && !has_exact(&to_name)
}

/// Copies a directory and all its files into the new directory `to`. It does not copy symlinks.
pub(super) fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
