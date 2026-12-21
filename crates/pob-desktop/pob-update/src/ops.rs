//! System operation traits so the swap and rollback logic runs in tests on non-Windows hosts.

use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::swap::APP_EXE;

/// Registry subkey under `HKEY_CURRENT_USER` written by the NSIS installer template
/// (`crates/pob-desktop/packaging/installer.nsi`).
pub const UNINSTALL_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\pobrs";

/// File system operations used during an update swap.
pub trait FsOps {
    /// Returns whether `path` exists as a regular file.
    fn is_file(&self, path: &Path) -> bool;

    /// Returns whether `path` exists as a directory.
    fn is_dir(&self, path: &Path) -> bool;

    /// Returns whether any directory entry exists at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Creates `path` and any missing parent directories.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if directory creation fails.
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;

    /// Removes a file or directory tree if present. A missing path is not an error.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if removal fails for a reason other than not found.
    fn remove_path(&self, path: &Path) -> io::Result<()>;

    /// Renames `from` to `to`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the rename fails.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
}

/// Process monitoring and launch operations.
pub trait ProcessOps {
    /// Reports whether process `pid` is still running.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if process state cannot be queried.
    fn is_running(&self, pid: u32) -> io::Result<bool>;

    /// Starts `exe` without arguments, with `working_dir` as its current directory.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the process fails to spawn.
    fn spawn_app(&self, exe: &Path, working_dir: &Path) -> io::Result<()>;
}

/// Registry update operation for the Windows Uninstall entry.
pub trait RegistryOps {
    /// Updates `DisplayVersion` under [`UNINSTALL_SUBKEY`] to `version`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the registry update fails.
    fn set_display_version(&self, version: &str) -> io::Result<()>;
}

/// Delay primitive used for PID polling and rename retries.
pub trait Sleeper {
    /// Sleeps for `duration`.
    fn sleep(&self, duration: Duration);
}

/// Real operating system implementation of [`FsOps`], [`ProcessOps`], [`RegistryOps`], and
/// [`Sleeper`].
#[derive(Debug, Default)]
pub struct SystemOps;

impl FsOps for SystemOps {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }

    fn remove_path(&self, path: &Path) -> io::Result<()> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        if meta.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
}

impl ProcessOps for SystemOps {
    fn is_running(&self, pid: u32) -> io::Result<bool> {
        is_pid_running(pid)
    }

    fn spawn_app(&self, exe: &Path, working_dir: &Path) -> io::Result<()> {
        Command::new(exe)
            .current_dir(working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
    }
}

impl RegistryOps for SystemOps {
    #[cfg(target_os = "windows")]
    fn set_display_version(&self, version: &str) -> io::Result<()> {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

        let user = RegKey::predef(HKEY_CURRENT_USER);
        let key = match user.open_subkey_with_flags(UNINSTALL_SUBKEY, KEY_SET_VALUE) {
            Ok(key) => key,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        };
        key.set_value("DisplayVersion", &version)
    }

    #[cfg(not(target_os = "windows"))]
    fn set_display_version(&self, _version: &str) -> io::Result<()> {
        Ok(())
    }
}

impl Sleeper for SystemOps {
    fn sleep(&self, duration: Duration) {
        thread::sleep(duration);
    }
}

/// Checks whether CSV output from
/// `tasklist /FI "IMAGENAME eq pobrs.exe" /FI "PID eq <pid>" /FO CSV /NH` lists `pobrs.exe`
/// (case-insensitive) with exact PID `pid`.
#[must_use]
pub fn tasklist_contains_pid(output: &str, pid: u32) -> bool {
    let target = pid.to_string();
    output.lines().any(|line| {
        csv_image_and_pid(line.trim())
            .is_some_and(|(image, field)| image.eq_ignore_ascii_case(APP_EXE) && field == target)
    })
}

fn csv_image_and_pid(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('"')?;
    let (image, after_first) = rest.split_once("\",\"")?;
    let (pid, after_second) = after_first.split_once('"')?;
    if !after_second.is_empty() && !after_second.starts_with(',') {
        return None;
    }
    Some((image, pid))
}

#[cfg(target_os = "windows")]
fn is_pid_running(pid: u32) -> io::Result<bool> {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;

    // Prevents flashing a console window when querying tasklist from the GUI subsystem helper.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let tasklist = std::env::var_os("SystemRoot").map_or_else(
        || PathBuf::from("tasklist.exe"),
        |root| PathBuf::from(root).join("System32").join("tasklist.exe"),
    );
    let output = Command::new(tasklist)
        .args([
            "/FI",
            &format!("IMAGENAME eq {APP_EXE}"),
            "/FI",
            &format!("PID eq {pid}"),
            "/FO",
            "CSV",
            "/NH",
        ])
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "tasklist exited with {}",
            output.status
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(tasklist_contains_pid(&stdout, pid))
}

#[cfg(not(target_os = "windows"))]
fn is_pid_running(pid: u32) -> io::Result<bool> {
    let status = Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}
