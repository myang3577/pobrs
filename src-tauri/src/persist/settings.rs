//! Settings stored in `settings.json` in the app data directory.

use std::io;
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

/// The settings file and an in-memory copy of it.
#[derive(Debug, Clone)]
pub(crate) struct SettingsStore {
    path: PathBuf,
    current: Arc<Mutex<Settings>>,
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
        }
    }

    pub(crate) fn snapshot(&self) -> Settings {
        self.current
            .lock()
            .map_or_default(|settings| settings.clone())
    }

    /// Remembers the data directory of `game` and writes the settings file.
    pub(crate) fn remember_data_dir(&self, game: Game, dir: &Path) -> io::Result<()> {
        let dir = std::path::absolute(dir)?;
        let dir = dir
            .to_str()
            .ok_or_else(|| io::Error::other("data directory is not valid UTF-8"))?;
        let mut settings = self
            .current
            .lock()
            .map_err(|_| io::Error::other("settings lock poisoned"))?;
        let mut updated = settings.clone();
        *updated.data_dir_mut(game) = Some(dir.to_owned());
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, serde_json::to_vec_pretty(&updated)?)?;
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
}

impl DesktopStatus {
    pub(crate) fn new(status: AppStatus, settings: &Settings) -> Self {
        Self {
            status,
            poe1_data_dir: settings.data_dir(Game::Poe1).map(str::to_owned),
            poe2_data_dir: settings.data_dir(Game::Poe2).map(str::to_owned),
        }
    }
}

impl DesktopState {
    fn desktop_status(&self, status: AppStatus) -> DesktopStatus {
        DesktopStatus::new(status, &self.settings.snapshot())
    }

    pub(crate) fn status(&self) -> Result<DesktopStatus, String> {
        let status = self.lock()?.status();
        Ok(self.desktop_status(status))
    }

    pub(crate) fn switch_game(&self, game: Game) -> Result<DesktopStatus, String> {
        let status = self.lock()?.switch_game(game);
        Ok(self.desktop_status(status))
    }

    /// Loads the game data in `dir` and remembers the directory for the next launch.
    pub(crate) fn load_game_data(&self, game: Game, dir: &Path) -> Result<DesktopStatus, String> {
        // Load before locking: reading the data files is slow.
        let bundle = GameBundle::load_from_dir(game, dir).map_err(|err| err.to_string())?;
        let status = {
            let mut state = self.lock()?;
            state.load_bundle(bundle);
            state.status()
        };
        // The data is loaded. A settings file that cannot be written must not fail the load.
        self.settings.remember_data_dir(game, dir).ok();
        Ok(self.desktop_status(status))
    }

    /// Loads the data directories that earlier launches remembered. Directories that moved or
    /// went bad are skipped, so the app always starts.
    pub(crate) fn restore_data_dirs(&self) {
        let settings = self.settings.snapshot();
        for game in [Game::Poe1, Game::Poe2] {
            if let Some(dir) = settings.data_dir(game) {
                self.load_game_data(game, Path::new(dir)).ok();
            }
        }
    }
}
