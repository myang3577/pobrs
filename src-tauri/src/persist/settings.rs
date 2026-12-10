//! Settings stored in `settings.json` in the app data directory.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pob_app::{AppStatus, GameBundle};
use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::DesktopState;

/// Values that the app remembers between launches.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    poe1_data_dir: Option<String>,
    poe2_data_dir: Option<String>,
}

impl Settings {
    pub(crate) fn data_dir(&self, game: Game) -> Option<&str> {
        match game {
            Game::Poe1 => self.poe1_data_dir.as_deref(),
            Game::Poe2 => self.poe2_data_dir.as_deref(),
        }
    }

    fn data_dir_mut(&mut self, game: Game) -> &mut Option<String> {
        match game {
            Game::Poe1 => &mut self.poe1_data_dir,
            Game::Poe2 => &mut self.poe2_data_dir,
        }
    }
}

/// A remembered data directory that did not load at startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct RestoreError {
    /// Game of the data directory.
    pub(crate) game: Game,
    /// The remembered data directory.
    pub(crate) dir: String,
    /// Why the directory did not load.
    pub(crate) message: String,
}

/// The settings file, an in-memory copy of it, and the startup restore failures.
#[derive(Debug, Clone)]
pub(crate) struct SettingsStore {
    path: PathBuf,
    current: Arc<Mutex<Settings>>,
    restore_errors: Arc<Mutex<Vec<RestoreError>>>,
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

    /// Replaces the restore failure of `error.game`.
    fn set_restore_error(&self, game: Game, error: Option<RestoreError>) {
        if let Ok(mut errors) = self.restore_errors.lock() {
            errors.retain(|old| old.game != game);
            errors.extend(error);
        }
    }

    /// Remembers the data directory of `game`. It writes the settings file only when the value
    /// changes.
    pub(crate) fn remember_data_dir(&self, game: Game, dir: &Path) -> io::Result<()> {
        let dir = std::path::absolute(dir)?;
        let dir = dir
            .to_str()
            .ok_or_else(|| io::Error::other("data directory is not valid UTF-8"))?;
        let mut settings = self
            .current
            .lock()
            .map_err(|_| io::Error::other("settings lock poisoned"))?;
        if settings.data_dir(game) == Some(dir) {
            return Ok(());
        }
        let mut updated = settings.clone();
        *updated.data_dir_mut(game) = Some(dir.to_owned());
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        write_atomic(&self.path, &serde_json::to_vec_pretty(&updated)?)?;
        *settings = updated;
        Ok(())
    }
}

/// The app status and the remembered data directories, as the UI receives them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct DesktopStatus {
    /// Status of the engines and the active build.
    #[serde(flatten)]
    pub(crate) status: AppStatus,
    /// Remembered data directory of `PoE` 1.
    pub(crate) poe1_data_dir: Option<String>,
    /// Remembered data directory of `PoE` 2.
    pub(crate) poe2_data_dir: Option<String>,
    /// Remembered data directories that did not load at startup.
    pub(crate) restore_errors: Vec<RestoreError>,
}

impl DesktopStatus {
    pub(crate) fn new(status: AppStatus, store: &SettingsStore) -> Self {
        let settings = store.snapshot();
        Self {
            status,
            poe1_data_dir: settings.data_dir(Game::Poe1).map(str::to_owned),
            poe2_data_dir: settings.data_dir(Game::Poe2).map(str::to_owned),
            restore_errors: store.restore_errors(),
        }
    }
}

impl DesktopState {
    fn desktop_status(&self, status: AppStatus) -> DesktopStatus {
        DesktopStatus::new(status, &self.settings)
    }

    pub(crate) fn status(&self) -> Result<DesktopStatus, String> {
        let status = self.lock()?.status();
        Ok(self.desktop_status(status))
    }

    pub(crate) fn switch_game(&self, game: Game) -> Result<DesktopStatus, String> {
        let mut state = self.lock()?;
        if state.active_build().is_none_or(|doc| doc.game != game) {
            state.new_build(game).map_err(|err| err.to_string())?;
        } else {
            state.switch_game(game);
        }
        Ok(self.desktop_status(state.status()))
    }

    fn load_bundle_into_session(&self, game: Game, dir: &Path) -> Result<AppStatus, String> {
        // Load before locking: reading the data files is slow.
        let bundle = GameBundle::load_from_dir(game, dir).map_err(|err| err.to_string())?;
        let status = {
            let mut state = self.lock()?;
            state.load_bundle(bundle);
            state.refresh_blank_build(game);
            state.status()
        };
        self.assets.set_data_dir(game, dir);
        Ok(status)
    }

    /// Loads the game data in `dir` and remembers the directory for the next launch.
    pub(crate) fn load_game_data(&self, game: Game, dir: &Path) -> Result<DesktopStatus, String> {
        let status = self.load_bundle_into_session(game, dir)?;
        // The data is loaded. A settings file that cannot be written must not fail the load.
        self.settings.remember_data_dir(game, dir).ok();
        self.settings.set_restore_error(game, None);
        Ok(self.desktop_status(status))
    }

    fn restore_bundled_game(&self, game: Game, candidates: &[PathBuf]) {
        let filename = format!("game-data-{game}.json");
        for candidate in candidates {
            if candidate.join(&filename).is_file()
                && self.load_bundle_into_session(game, candidate).is_ok()
            {
                return;
            }
        }
    }

    /// Loads the data directories that earlier launches remembered, falling back to
    /// `bundled_data_dirs` in priority order for any game without a saved user override.
    ///
    /// Remembered directories that moved or went bad are skipped and recorded in `restore_errors`.
    /// Bundled fallback loads try each candidate directory per game until one loads cleanly; they
    /// do not overwrite `settings.json` and do not record restore errors when candidates are
    /// absent, empty, or lack data for a game.
    pub(crate) fn restore_data_dirs(&self, bundled_data_dirs: &[PathBuf]) {
        let settings = self.settings.snapshot();
        for game in [Game::Poe1, Game::Poe2] {
            if let Some(dir) = settings.data_dir(game) {
                if let Err(message) = self.load_game_data(game, Path::new(dir)) {
                    let error = RestoreError {
                        game,
                        dir: dir.to_owned(),
                        message,
                    };
                    self.settings.set_restore_error(game, Some(error));
                }
                continue;
            }
            self.restore_bundled_game(game, bundled_data_dirs);
        }
    }
}
