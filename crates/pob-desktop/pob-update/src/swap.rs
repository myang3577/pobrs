//! Executes the staged Windows update swap with retries, rollback, registry update, and relaunch.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::args::{UpdateConfig, validate_config};
use crate::ops::{FsOps, ProcessOps, RegistryOps, Sleeper};

/// Name of the main application executable.
pub const APP_EXE: &str = "pobrs.exe";
/// Name of the update swap helper executable.
pub const HELPER_EXE: &str = "pobrs-update.exe";
/// Name of the bundled game data folder.
pub const DATA_DIR: &str = "data";
/// Folder inside the install directory that holds staged updates and the `.update/old` backup.
pub const UPDATE_DIR: &str = ".update";
/// Backup folder inside `.update/` holding the previous installed files until the next launch.
pub const OLD_DIR: &str = "old";

/// Timing configuration for PID exit polling and rename retries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwapTiming {
    /// Maximum number of PID polls before giving up while waiting for the app to exit.
    pub pid_max_polls: u32,
    /// Delay between consecutive PID exit checks.
    pub pid_poll_interval: Duration,
    /// Maximum number of rename attempts for a single file or directory.
    pub rename_max_attempts: u32,
    /// Delay between consecutive rename retry attempts.
    pub rename_retry_interval: Duration,
}

impl Default for SwapTiming {
    fn default() -> Self {
        Self {
            // 15 seconds total waiting for pobrs.exe to exit cleanly.
            pid_max_polls: 150,
            pid_poll_interval: Duration::from_millis(100),
            // 5 seconds total retrying each rename if antivirus or handles briefly lock a file.
            rename_max_attempts: 50,
            rename_retry_interval: Duration::from_millis(100),
        }
    }
}

/// Summary returned when the swap succeeds and `pobrs.exe` is launched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapOutcome {
    /// Names of the items swapped into the install directory.
    pub swapped_items: Vec<&'static str>,
    /// Non-fatal warning if updating the Windows Uninstall registry `DisplayVersion` failed.
    pub registry_warning: Option<String>,
}

/// Why an update swap did not complete.
#[derive(Debug)]
pub enum SwapError {
    /// The supplied `--pid`, `--install-dir`, or `--version` argument was invalid.
    InvalidConfig(String),
    /// The exiting `pobrs.exe` process did not exit within the timeout.
    WaitTimeout {
        /// Process ID that remained alive.
        pid: u32,
    },
    /// Querying process state failed while waiting for `pobrs.exe` to exit.
    WaitFailed(io::Error),
    /// The staged folder did not contain the required executables.
    InvalidStaging(String),
    /// A file system operation failed during the swap; rollback was attempted.
    SwapFailed {
        /// What step failed.
        context: String,
        /// Underlying I/O error.
        source: io::Error,
        /// Errors encountered while rolling back, if any.
        rollback_errors: Vec<String>,
    },
    /// The swap succeeded, but starting the updated `pobrs.exe` failed.
    LaunchFailed(io::Error),
}

impl fmt::Display for SwapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "invalid update arguments: {msg}"),
            Self::WaitTimeout { pid } => {
                write!(f, "timed out waiting for pobrs (PID {pid}) to exit")
            }
            Self::WaitFailed(err) => write!(f, "cannot check if pobrs exited: {err}"),
            Self::InvalidStaging(msg) => write!(f, "staged update is incomplete: {msg}"),
            Self::SwapFailed {
                context,
                source,
                rollback_errors,
            } => {
                write!(f, "{context}: {source}")?;
                if !rollback_errors.is_empty() {
                    write!(f, " (rollback errors: {})", rollback_errors.join("; "))?;
                }
                Ok(())
            }
            Self::LaunchFailed(err) => {
                write!(f, "updated pobrs, but failed to start it: {err}")
            }
        }
    }
}

impl std::error::Error for SwapError {}

struct SwappedItem {
    name: &'static str,
    had_installed: bool,
    staged_moved_in: bool,
}

/// Waits for `config.pid` to exit, swaps staged items into `config.install_dir` with retries and
/// rollback on failure, updates `DisplayVersion` in the registry, and starts `pobrs.exe`.
///
/// # Errors
///
/// Returns [`SwapError`] if waiting, validation, swapping, or launching fails.
pub fn run<O>(config: &UpdateConfig, ops: &O, timing: SwapTiming) -> Result<SwapOutcome, SwapError>
where
    O: FsOps + ProcessOps + RegistryOps + Sleeper,
{
    validate_config(config).map_err(|err| SwapError::InvalidConfig(err.to_string()))?;
    let staging_dir = config.staging_dir();

    wait_for_exit(config.pid, ops, timing)?;

    let items = match plan_items(&staging_dir, ops) {
        Ok(items) => items,
        Err(err) => {
            relaunch_best_effort(&config.install_dir, ops);
            return Err(err);
        }
    };

    let old_dir = config.install_dir.join(UPDATE_DIR).join(OLD_DIR);
    if let Err(source) = prepare_old_dir(&old_dir, ops) {
        relaunch_best_effort(&config.install_dir, ops);
        return Err(SwapError::SwapFailed {
            context: format!("cannot prepare backup folder {}", old_dir.display()),
            source,
            rollback_errors: Vec::new(),
        });
    }

    let mut swapped = Vec::with_capacity(items.len());
    for &name in &items {
        if let Err((context, source)) = swap_one(
            &config.install_dir,
            &staging_dir,
            &old_dir,
            name,
            &mut swapped,
            ops,
            timing,
        ) {
            let rollback_errors = rollback(
                &config.install_dir,
                &staging_dir,
                &old_dir,
                &swapped,
                ops,
                timing,
            );
            relaunch_best_effort(&config.install_dir, ops);
            return Err(SwapError::SwapFailed {
                context,
                source,
                rollback_errors,
            });
        }
    }

    let registry_warning = ops
        .set_display_version(&config.version)
        .err()
        .map(|err| err.to_string());

    let app_exe = config.install_dir.join(APP_EXE);
    ops.spawn_app(&app_exe, &config.install_dir)
        .map_err(SwapError::LaunchFailed)?;

    Ok(SwapOutcome {
        swapped_items: items,
        registry_warning,
    })
}

fn wait_for_exit<O>(pid: u32, ops: &O, timing: SwapTiming) -> Result<(), SwapError>
where
    O: ProcessOps + Sleeper,
{
    for poll in 0..timing.pid_max_polls {
        if !ops.is_running(pid).map_err(SwapError::WaitFailed)? {
            return Ok(());
        }
        if poll + 1 < timing.pid_max_polls {
            ops.sleep(timing.pid_poll_interval);
        }
    }
    Err(SwapError::WaitTimeout { pid })
}

fn plan_items(staging_dir: &Path, fs: &impl FsOps) -> Result<Vec<&'static str>, SwapError> {
    if !fs.is_file(&staging_dir.join(APP_EXE)) {
        return Err(SwapError::InvalidStaging(format!("missing {APP_EXE}")));
    }
    if !fs.is_file(&staging_dir.join(HELPER_EXE)) {
        return Err(SwapError::InvalidStaging(format!("missing {HELPER_EXE}")));
    }
    // Move data\ first so a transient lock there never touches executables, and move pobrs.exe
    // last so the main executable acts as the commit step.
    let mut items = Vec::with_capacity(3);
    let staged_data = staging_dir.join(DATA_DIR);
    if fs.is_dir(&staged_data) {
        items.push(DATA_DIR);
    } else if fs.exists(&staged_data) {
        return Err(SwapError::InvalidStaging(format!(
            "{DATA_DIR} is not a folder"
        )));
    }
    items.push(HELPER_EXE);
    items.push(APP_EXE);
    Ok(items)
}

fn prepare_old_dir(old_dir: &Path, fs: &impl FsOps) -> io::Result<()> {
    fs.remove_path(old_dir)?;
    fs.create_dir_all(old_dir)
}

fn swap_one<O>(
    install_dir: &Path,
    staging_dir: &Path,
    old_dir: &Path,
    name: &'static str,
    swapped: &mut Vec<SwappedItem>,
    ops: &O,
    timing: SwapTiming,
) -> Result<(), (String, io::Error)>
where
    O: FsOps + Sleeper,
{
    let installed = install_dir.join(name);
    let backup = old_dir.join(name);
    let staged = staging_dir.join(name);

    let had_installed = ops.exists(&installed);
    if had_installed {
        rename_with_retry(&installed, &backup, ops, timing)
            .map_err(|err| (format!("cannot move installed {name} to backup"), err))?;
    }

    swapped.push(SwappedItem {
        name,
        had_installed,
        staged_moved_in: false,
    });

    rename_with_retry(&staged, &installed, ops, timing)
        .map_err(|err| (format!("cannot move staged {name} into place"), err))?;

    if let Some(entry) = swapped.last_mut() {
        entry.staged_moved_in = true;
    }
    Ok(())
}

fn rollback<O>(
    install_dir: &Path,
    staging_dir: &Path,
    old_dir: &Path,
    swapped: &[SwappedItem],
    ops: &O,
    timing: SwapTiming,
) -> Vec<String>
where
    O: FsOps + Sleeper,
{
    let mut errors = Vec::new();
    for item in swapped.iter().rev() {
        let installed = install_dir.join(item.name);
        if item.staged_moved_in {
            let staged = staging_dir.join(item.name);
            if let Err(err) = rename_with_retry(&installed, &staged, ops, timing) {
                errors.push(format!("restore staged {}: {err}", item.name));
                // Do not attempt to move the backup over a path that still holds the staged item.
                continue;
            }
        }
        if item.had_installed {
            let backup = old_dir.join(item.name);
            if let Err(err) = rename_with_retry(&backup, &installed, ops, timing) {
                errors.push(format!("restore installed {}: {err}", item.name));
            }
        }
    }
    errors
}

fn rename_with_retry<O>(from: &Path, to: &Path, ops: &O, timing: SwapTiming) -> io::Result<()>
where
    O: FsOps + Sleeper,
{
    let attempts = timing.rename_max_attempts.max(1);
    let mut last_err = None;
    for attempt in 0..attempts {
        match ops.rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Err(err),
            Err(err) => {
                last_err = Some(err);
                if attempt + 1 < attempts {
                    ops.sleep(timing.rename_retry_interval);
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::other("rename failed")))
}

fn relaunch_best_effort(install_dir: &Path, process: &impl ProcessOps) {
    let app_exe: PathBuf = install_dir.join(APP_EXE);
    let _ = process.spawn_app(&app_exe, install_dir);
}
