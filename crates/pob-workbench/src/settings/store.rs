//! Settings stored in `settings.json` in the app data directory.

use crate::WorkbenchError;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pob_app::{AppState, AppStatus, GameBundle};
use pob_core::Game;
use serde::{Deserialize, Serialize};

use crate::Workbench;

/// Values that the app remembers between launches.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    poe1_data_dir: Option<String>,
    poe2_data_dir: Option<String>,
    /// Path of the saved build that was open last. `None` when the last build had no saved build.
    last_build: Option<String>,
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

/// A data directory that did not load at startup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreError {
    /// Game of the data directory.
    pub game: Game,
    /// The remembered or bundled data directory. `None` when the app cannot find the bundled one.
    pub dir: Option<String>,
    /// Why the directory did not load.
    pub message: String,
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

/// Installs a fully written file only if the destination does not exist.
pub(crate) fn write_atomic_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
    let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".pobrs-{}-{id}.tmp", std::process::id()));
    let mut file = std::fs::File::create_new(&tmp)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| std::fs::hard_link(&tmp, path));
    let _ = std::fs::remove_file(tmp);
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

    /// Replaces the restore failure of `error.game`.
    fn set_restore_error(&self, game: Game, error: Option<RestoreError>) {
        if let Ok(mut errors) = self.restore_errors.lock() {
            errors.retain(|old| old.game != game);
            errors.extend(error);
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

    /// Remembers the data directory of `game`.
    pub(crate) fn remember_data_dir(&self, game: Game, dir: &Path) -> io::Result<()> {
        let dir = std::path::absolute(dir)?;
        let dir = dir
            .to_str()
            .ok_or_else(|| io::Error::other("data directory is not valid UTF-8"))?;
        self.update(|settings| *settings.data_dir_mut(game) = Some(dir.to_owned()))
    }

    /// Remembers the saved build that is open.
    fn remember_last_build(&self, path: Option<&str>) -> io::Result<()> {
        self.update(|settings| settings.last_build = path.map(str::to_owned))
    }
}

/// App status and the game data directories remembered across launches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesktopStatus {
    /// Status of the engines and the active build.
    #[serde(flatten)]
    pub status: AppStatus,
    /// Desktop application version (`CARGO_PKG_VERSION`).
    pub app_version: String,
    /// Remembered data directory of `PoE` 1.
    pub poe1_data_dir: Option<String>,
    /// Remembered data directory of `PoE` 2.
    pub poe2_data_dir: Option<String>,
    /// Data directories that did not load at startup.
    pub restore_errors: Vec<RestoreError>,
    /// Why the last build did not open at startup.
    pub last_build_error: Option<String>,
}

impl DesktopStatus {
    fn new(status: AppStatus, store: &SettingsStore) -> Self {
        let settings = store.snapshot();
        Self {
            status,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            poe1_data_dir: settings.data_dir(Game::Poe1).map(str::to_owned),
            poe2_data_dir: settings.data_dir(Game::Poe2).map(str::to_owned),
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

    fn load_bundle_into_session(
        &self,
        game: Game,
        dir: &Path,
    ) -> Result<AppStatus, WorkbenchError> {
        // Load before locking: reading the data files is slow.
        let bundle = GameBundle::load_from_dir(game, dir)?;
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
    ///
    /// # Errors
    ///
    /// Returns an error if the game data cannot be loaded.
    pub fn load_game_data(&self, game: Game, dir: &Path) -> Result<DesktopStatus, WorkbenchError> {
        let status = self.load_bundle_into_session(game, dir)?;
        // The data is loaded. A settings file that cannot be written must not fail the load.
        self.settings.remember_data_dir(game, dir).ok();
        self.settings.set_restore_error(game, None);
        Ok(self.desktop_status(status))
    }

    /// Loads the data directory that an earlier launch remembered for each game, else
    /// `bundled_data_dir`, which is an error when the app cannot find it. A directory that does
    /// not load is recorded in `restore_errors`.
    ///
    /// A load of the bundled data does not change `settings.json`.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn restore_data_dirs(&self, bundled_data_dir: &Result<PathBuf, WorkbenchError>) {
        let settings = self.settings.snapshot();
        for game in [Game::Poe1, Game::Poe2] {
            let dir = settings
                .data_dir(game)
                .map_or_else(|| bundled_data_dir.as_deref(), |dir| Ok(Path::new(dir)));
            let loaded = match dir {
                Ok(dir) => self.load_bundle_into_session(game, dir).map(|_| ()),
                Err(error) => {
                    self.settings.set_restore_error(
                        game,
                        Some(RestoreError {
                            game,
                            dir: None,
                            message: error.to_string(),
                        }),
                    );
                    continue;
                }
            };
            if let Err(message) = loaded {
                let error = RestoreError {
                    game,
                    dir: dir.ok().map(|dir| dir.display().to_string()),
                    message: message.to_string(),
                };
                self.settings.set_restore_error(game, Some(error));
            }
        }
    }
}
