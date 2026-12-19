//! Settings stored in `settings.json` in the app data directory.

use crate::WorkbenchError;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pob_build::{BuildState, SessionStatus};
use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::RestoreError;
use crate::Workbench;

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;

/// Values that the app remembers between launches.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// Path of the saved build that was open last. `None` when the last build had no saved build.
    last_build: Option<String>,
}

/// The settings file, an in-memory copy of it, and the startup restore failures.
#[derive(Debug, Clone)]
pub(crate) struct SettingsStore {
    path: PathBuf,
    current: Arc<Mutex<Settings>>,
    restore_errors: Arc<Mutex<Vec<RestoreError>>>,
    /// Why the last build did not open at startup.
    last_build_error: Arc<Mutex<Option<String>>>,
}

/// Writes `bytes` to `path` and flushes them to disk, so a rename over another file never exposes
/// an empty file after a power loss.
fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Writes `bytes` to `path` so a crash never leaves a partial file: it writes a temporary file
/// in the same directory, flushes it to disk, then renames it over `path`.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp_name = path
        .file_name()
        .ok_or_else(|| io::Error::other("target path has no file name"))?
        .to_owned();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = write_synced(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        // The write error is the one to report. A missing temporary file is fine.
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Writes `bytes` to a new file at `path`, and fails if `path` exists. It first creates an empty
/// file, so another program cannot put a file there that the atomic write then replaces.
pub(crate) fn write_atomic_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    drop(std::fs::File::create_new(path)?);
    let result = write_atomic(path, bytes);
    if result.is_err() {
        // Best effort: the file is the empty one that this function created.
        let _ = std::fs::remove_file(path);
    }
    result
}

impl SettingsStore {
    /// Reads the settings file. A missing or invalid file gives the default settings, so a
    /// damaged file never stops the app from starting.
    pub(crate) fn open(path: PathBuf) -> Self {
        let current = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            current: Arc::new(Mutex::new(current)),
            restore_errors: Arc::default(),
            last_build_error: Arc::default(),
        }
    }

    pub(crate) fn snapshot(&self) -> Settings {
        self.current
            .lock()
            .map_or_default(|settings| settings.clone())
    }

    pub(crate) fn restore_errors(&self) -> Vec<RestoreError> {
        self.restore_errors
            .lock()
            .map_or_default(|errors| errors.clone())
    }

    pub(super) fn set_restore_errors(&self, errors: Vec<RestoreError>) {
        if let Ok(mut current) = self.restore_errors.lock() {
            *current = errors;
        }
    }

    /// Changes the settings. It writes the settings file only when a value changes.
    fn update(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let mut settings = self
            .current
            .lock()
            .map_err(|_| io::Error::other("settings lock poisoned"))?;
        let mut updated = settings.clone();
        change(&mut updated);
        if *settings == updated {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_atomic(&self.path, &serde_json::to_vec_pretty(&updated)?)?;
        *settings = updated;
        Ok(())
    }

    /// Remembers the saved build that is open.
    fn remember_last_build(&self, path: Option<&str>) -> io::Result<()> {
        self.update(|settings| settings.last_build = path.map(str::to_owned))
    }
}

/// Session status and startup errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopStatus {
    /// Status of the engines and the active build.
    pub session_status: SessionStatus,
    /// Desktop application version (`CARGO_PKG_VERSION`).
    pub app_version: String,
    /// Data directories that did not load at startup.
    pub restore_errors: Vec<RestoreError>,
    /// Why the last build did not open at startup.
    pub last_build_error: Option<String>,
}

impl DesktopStatus {
    fn new(session_status: SessionStatus, store: &SettingsStore) -> Self {
        Self {
            session_status,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            restore_errors: store.restore_errors(),
            last_build_error: store
                .last_build_error
                .lock()
                .map_or_default(|error| error.clone()),
        }
    }
}

impl Workbench {
    fn desktop_status(&self, session_status: SessionStatus) -> DesktopStatus {
        DesktopStatus::new(session_status, &self.settings)
    }

    /// Returns the active game, data load status, and startup errors.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn status(&self) -> Result<DesktopStatus, WorkbenchError> {
        let session_status = self.lock()?.session_status();
        Ok(self.desktop_status(session_status))
    }

    /// Switches games and starts a clean build if the current build belongs to the other game.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or cannot start a build.
    pub fn switch_game(&self, game: Game) -> Result<DesktopStatus, WorkbenchError> {
        let mut state = self.lock()?;
        if state.active_build().is_none_or(|doc| doc.game != game) {
            state.new_build(game)?;
            self.remember_last_build(&state);
        } else {
            state.switch_game(game);
        }
        Ok(self.desktop_status(state.session_status()))
    }

    /// Remembers the saved build of the active build for the next launch. `state` is the locked
    /// session of `self`. A settings file that cannot be written must not fail the action.
    pub(crate) fn remember_last_build(&self, state: &BuildState) {
        self.settings
            .remember_last_build(state.active_build_name())
            .ok();
    }

    /// Opens the saved build that was open at the end of the last launch, as upstream does. A
    /// build that does not open is recorded, and the app starts with a new build.
    pub fn reopen_last_build(&self) {
        let Some(path) = self.settings.snapshot().last_build else {
            return;
        };
        if let Err(message) = self.load_saved_build(&path)
            && let Ok(mut error) = self.settings.last_build_error.lock()
        {
            *error = Some(format!("The last build did not open: {message}"));
        }
    }
}
