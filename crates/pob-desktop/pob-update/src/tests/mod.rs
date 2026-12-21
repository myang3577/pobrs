//! Shared test fixtures and CLI/tasklist unit tests for `pob-update`.

mod swap;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::args::{UpdateConfig, parse_args};
use crate::ops::{FsOps, ProcessOps, RegistryOps, Sleeper, SystemOps, tasklist_contains_pid};
use crate::swap::{APP_EXE, DATA_DIR, HELPER_EXE, OLD_DIR, SwapTiming, UPDATE_DIR};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

static NEXT_DIR_ID: AtomicUsize = AtomicUsize::new(0);

/// RAII temporary folder under `std::env::temp_dir()`.
pub(super) struct TempInstall {
    root: PathBuf,
}

impl TempInstall {
    pub(super) fn new(label: &str) -> io::Result<Self> {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("pob_update_{label}_{}_{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub(super) fn install_dir(&self) -> PathBuf {
        self.root.join("pobrs")
    }

    pub(super) fn staging_dir(&self, version: &str) -> PathBuf {
        self.install_dir().join(UPDATE_DIR).join(version)
    }

    pub(super) fn old_dir(&self) -> PathBuf {
        self.install_dir().join(UPDATE_DIR).join(OLD_DIR)
    }

    /// Populates a realistic installed app (`pobrs.exe`, optional `pobrs-update.exe`, `data/`).
    pub(super) fn seed_installed(&self, version: &str, with_helper: bool) -> io::Result<()> {
        let install = self.install_dir();
        fs::create_dir_all(install.join(DATA_DIR).join("assets"))?;
        fs::write(install.join(APP_EXE), format!("app-{version}"))?;
        if with_helper {
            fs::write(install.join(HELPER_EXE), format!("helper-{version}"))?;
        }
        fs::write(
            install.join(DATA_DIR).join("game-data.json"),
            format!("data-{version}"),
        )?;
        Ok(())
    }

    /// Populates a staged version directory with executables and optional `data/`.
    pub(super) fn seed_staged(&self, version: &str, with_data: bool) -> io::Result<PathBuf> {
        let staging = self.staging_dir(version);
        fs::create_dir_all(&staging)?;
        fs::write(staging.join(APP_EXE), format!("app-{version}"))?;
        fs::write(staging.join(HELPER_EXE), format!("helper-{version}"))?;
        if with_data {
            fs::create_dir_all(staging.join(DATA_DIR).join("assets"))?;
            fs::write(
                staging.join(DATA_DIR).join("game-data.json"),
                format!("data-{version}"),
            )?;
            fs::write(
                staging.join(DATA_DIR).join("assets/new.webp"),
                b"new-art-bytes",
            )?;
        }
        Ok(staging)
    }

    pub(super) fn config(&self, version: &str) -> UpdateConfig {
        UpdateConfig {
            pid: 4242,
            install_dir: self.install_dir(),
            version: version.to_owned(),
        }
    }

    /// Asserts that `install_dir` holds the expected version markers for app, helper, and data.
    pub(super) fn assert_installed_versions(
        &self,
        app: &str,
        helper: &str,
        data: &str,
    ) -> TestResult {
        assert_dir_versions(&self.install_dir(), app, helper, Some(data))
    }

    /// Asserts that `staging_dir(version)` holds the expected version markers.
    pub(super) fn assert_staged_versions(
        &self,
        version: &str,
        app: &str,
        helper: &str,
        data: Option<&str>,
    ) -> TestResult {
        assert_dir_versions(&self.staging_dir(version), app, helper, data)
    }
}

fn assert_dir_versions(dir: &Path, app: &str, helper: &str, data: Option<&str>) -> TestResult {
    assert_eq!(fs::read_to_string(dir.join(APP_EXE))?, format!("app-{app}"));
    assert_eq!(
        fs::read_to_string(dir.join(HELPER_EXE))?,
        format!("helper-{helper}")
    );
    if let Some(data) = data {
        assert_eq!(
            fs::read_to_string(dir.join(DATA_DIR).join("game-data.json"))?,
            format!("data-{data}")
        );
    }
    Ok(())
}

impl Drop for TempInstall {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Fault-injecting wrapper over [`SystemOps`] for testing retries, rollbacks, registry writes,
/// PID waits, and relaunches without sleeping or touching real processes/registry.
pub(super) struct FakeOps {
    running_polls: RefCell<u32>,
    fail_renames: RefCell<HashMap<(PathBuf, PathBuf), u32>>,
    pub(super) renames: RefCell<Vec<(PathBuf, PathBuf)>>,
    pub(super) registry_error: RefCell<Option<String>>,
    pub(super) registry_writes: RefCell<Vec<String>>,
    pub(super) launches: RefCell<Vec<(PathBuf, PathBuf)>>,
    pub(super) sleeps: RefCell<Vec<Duration>>,
}

impl FakeOps {
    pub(super) fn new() -> Self {
        Self {
            running_polls: RefCell::new(0),
            fail_renames: RefCell::new(HashMap::new()),
            renames: RefCell::new(Vec::new()),
            registry_error: RefCell::new(None),
            registry_writes: RefCell::new(Vec::new()),
            launches: RefCell::new(Vec::new()),
            sleeps: RefCell::new(Vec::new()),
        }
    }

    pub(super) fn with_running_polls(self, polls: u32) -> Self {
        *self.running_polls.borrow_mut() = polls;
        self
    }

    pub(super) fn fail_rename(&self, from: PathBuf, to: PathBuf, times: u32) {
        self.fail_renames.borrow_mut().insert((from, to), times);
    }
}

impl FsOps for FakeOps {
    fn is_file(&self, path: &Path) -> bool {
        SystemOps.is_file(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        SystemOps.is_dir(path)
    }

    fn exists(&self, path: &Path) -> bool {
        SystemOps.exists(path)
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        SystemOps.create_dir_all(path)
    }

    fn remove_path(&self, path: &Path) -> io::Result<()> {
        SystemOps.remove_path(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let key = (from.to_path_buf(), to.to_path_buf());
        self.renames.borrow_mut().push(key.clone());
        if let Some(remaining) = self.fail_renames.borrow_mut().get_mut(&key)
            && *remaining > 0
        {
            *remaining -= 1;
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "simulated file lock",
            ));
        }
        SystemOps.rename(from, to)
    }
}

impl ProcessOps for FakeOps {
    fn is_running(&self, _pid: u32) -> io::Result<bool> {
        let mut polls = self.running_polls.borrow_mut();
        if *polls > 0 {
            *polls -= 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn spawn_app(&self, exe: &Path, working_dir: &Path) -> io::Result<()> {
        self.launches
            .borrow_mut()
            .push((exe.to_path_buf(), working_dir.to_path_buf()));
        Ok(())
    }
}

impl RegistryOps for FakeOps {
    fn set_display_version(&self, version: &str) -> io::Result<()> {
        if let Some(msg) = self.registry_error.borrow().as_deref() {
            return Err(io::Error::other(msg.to_owned()));
        }
        self.registry_writes.borrow_mut().push(version.to_owned());
        Ok(())
    }
}

impl Sleeper for FakeOps {
    fn sleep(&self, duration: Duration) {
        self.sleeps.borrow_mut().push(duration);
    }
}

pub(super) fn fast_timing() -> SwapTiming {
    SwapTiming {
        pid_max_polls: 5,
        pid_poll_interval: Duration::from_millis(10),
        rename_max_attempts: 4,
        rename_retry_interval: Duration::from_millis(5),
    }
}

fn os_args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn parse_args_accepts_valid_flags_and_derives_staging_dir() -> TestResult {
    let install_dir = if cfg!(windows) {
        r"C:\Users\exile\AppData\Local\pobrs"
    } else {
        "/Users/exile/pobrs"
    };
    let config = parse_args(os_args(&[
        "--pid",
        "1234",
        "--install-dir",
        install_dir,
        "--version",
        "0.6.0",
    ]))?;
    assert_eq!(config.pid, 1234);
    assert_eq!(config.install_dir, PathBuf::from(install_dir));
    assert_eq!(
        config.staging_dir(),
        PathBuf::from(install_dir).join(UPDATE_DIR).join("0.6.0")
    );
    assert_eq!(config.version, "0.6.0");
    Ok(())
}

#[test]
fn parse_args_rejects_invalid_flags_and_unsafe_paths() {
    let valid_dir = if cfg!(windows) {
        r"C:\Users\exile\AppData\Local\pobrs"
    } else {
        "/Users/exile/pobrs"
    };
    let traversal_dir = if cfg!(windows) {
        r"C:\Users\exile\..\pobrs"
    } else {
        "/Users/exile/../pobrs"
    };
    let bad_flag_cases: &[&[&str]] = &[
        &[],
        &[
            "--pid",
            "0",
            "--install-dir",
            valid_dir,
            "--version",
            "0.6.0",
        ],
        &[
            "--pid",
            "abc",
            "--install-dir",
            valid_dir,
            "--version",
            "0.6.0",
        ],
        &[
            "--pid",
            "1",
            "--pid",
            "2",
            "--install-dir",
            valid_dir,
            "--version",
            "0.6.0",
        ],
        &[
            "--pid",
            "1",
            "--install-dir",
            valid_dir,
            "--version",
            "0.6.0",
            "--staging-dir",
            valid_dir,
        ],
        &[
            "--pid",
            "1",
            "--install-dir",
            valid_dir,
            "--version",
            "0.6.0",
            "--extra",
            "x",
        ],
    ];
    for case in bad_flag_cases {
        assert!(parse_args(os_args(case)).is_err(), "{case:?}");
    }
    for dir in ["pobrs", "relative/pobrs", traversal_dir] {
        let args = os_args(&["--pid", "1", "--install-dir", dir, "--version", "0.6.0"]);
        assert!(parse_args(args).is_err(), "install_dir={dir:?}");
    }
    for version in [
        "",
        "  ",
        "old",
        "OLD",
        ".",
        "..",
        "../evil",
        r"..\evil",
        "0.6.0/sub",
        r"0.6.0\sub",
    ] {
        let args = os_args(&[
            "--pid",
            "1",
            "--install-dir",
            valid_dir,
            "--version",
            version,
        ]);
        assert!(parse_args(args).is_err(), "version={version:?}");
    }
}

#[test]
fn tasklist_csv_parser_matches_pobrs_image_and_exact_pid() {
    let running = "\"pobrs.exe\",\"4242\",\"Console\",\"1\",\"120,000 K\"\r\n";
    assert!(tasklist_contains_pid(running, 4242));
    assert!(!tasklist_contains_pid(running, 424));
    assert!(!tasklist_contains_pid(running, 42420));

    let upper = "\"POBRS.EXE\",\"4242\",\"Console\",\"1\",\"120,000 K\"\r\n";
    assert!(tasklist_contains_pid(upper, 4242));

    let recycled = "\"RuntimeBroker.exe\",\"4242\",\"Console\",\"1\",\"10,000 K\"\r\n";
    assert!(!tasklist_contains_pid(recycled, 4242));

    let none = "INFO: No tasks are running which match the specified criteria.\r\n";
    assert!(!tasklist_contains_pid(none, 4242));

    let trick_name = "\"pobrs 4242.exe\",\"9999\",\"Console\",\"1\",\"10,000 K\"\r\n";
    assert!(!tasklist_contains_pid(trick_name, 4242));
    assert!(!tasklist_contains_pid(trick_name, 9999));
}
