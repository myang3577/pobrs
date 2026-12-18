//! Settings stored in `settings.json` in the app data directory.

use crate::WorkbenchError;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pob_app::{AppState, AppStatus};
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
    /// The last poe.ninja league of each game that a search used.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    poe_ninja_leagues: BTreeMap<Game, String>,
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

    /// The last poe.ninja league of `game`. Empty when there is none.
    pub(crate) fn poe_ninja_league(&self, game: Game) -> String {
        self.current.lock().map_or_default(|settings| {
            settings
                .poe_ninja_leagues
                .get(&game)
                .cloned()
                .unwrap_or_default()
        })
    }

    /// Remembers `league` as the last poe.ninja league of `game`.
    pub(crate) fn remember_poe_ninja_league(&self, game: Game, league: &str) -> io::Result<()> {
        self.update(|settings| {
            settings.poe_ninja_leagues.insert(game, league.to_owned());
        })
    }
}

/// App status and startup errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopStatus {
    /// Status of the engines and the active build.
    pub status: AppStatus,
    /// Desktop application version (`CARGO_PKG_VERSION`).
    pub app_version: String,
    /// Data directories that did not load at startup.
    pub restore_errors: Vec<RestoreError>,
    /// Why the last build did not open at startup.
    pub last_build_error: Option<String>,
}

impl DesktopStatus {
    fn new(status: AppStatus, store: &SettingsStore) -> Self {
        Self {
            status,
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
    fn desktop_status(&self, status: AppStatus) -> DesktopStatus {
        DesktopStatus::new(status, &self.settings)
    }

    /// Returns the active game, data load status, and startup errors.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn status(&self) -> Result<DesktopStatus, WorkbenchError> {
        let status = self.lock()?.status();
        Ok(self.desktop_status(status))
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
        Ok(self.desktop_status(state.status()))
    }

    /// Remembers the saved build of the active build for the next launch. `state` is the locked
    /// session of `self`. A settings file that cannot be written must not fail the action.
    pub(crate) fn remember_last_build(&self, state: &AppState) {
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
