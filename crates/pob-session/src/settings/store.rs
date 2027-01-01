//! Settings stored in `settings.json` in the user folder.

use crate::SessionError;
use crate::database::EntryId;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use pob_build::{BuildState, SessionStatus};
use pob_core::Game;
use serde::{Deserialize, Serialize};

use super::overlay::OverlaySettings;
use super::{LocationFile, RestoreError, UserFolder};
use crate::{BuildSession, SessionKind};

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;

/// The most entries of the database of a game that the settings keep.
const VIEWED_LIMIT: usize = 12;

/// How the build list sorts the builds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildSort {
    /// Natural ascending order by path.
    #[default]
    Name,
    /// Ascending by class, then ascendancy, then natural path.
    Class,
    /// Descending by modification time (newest first), then natural path.
    Edited,
    /// Ascending by character level, then natural path.
    Level,
}

impl BuildSort {
    /// All sort modes in the order of the sort list.
    pub const ALL: [Self; 4] = [Self::Name, Self::Class, Self::Edited, Self::Level];

    /// Label of the sort mode in the sort list.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Sort by Name",
            Self::Class => "Sort by Class",
            Self::Edited => "Sort by Last Edited",
            Self::Level => "Sort by Level",
        }
    }
}

/// The place of a window on the displays, in the units that the system gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    /// The UUID of the display.
    pub display: String,
    /// The left edge.
    pub x: i32,
    /// The top edge.
    pub y: i32,
    /// The width of the content.
    pub width: u32,
    /// The height of the content.
    pub height: u32,
    /// Whether the window fills the display. The other values are then its place after the user
    /// restores it.
    pub is_maximized: bool,
}

/// Values that the app remembers between launches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// Path of the saved build that was open last. `None` when the last build had no saved build.
    last_build: Option<String>,
    /// Sort mode of the build list.
    build_sort: BuildSort,
    /// Whether a packaged app checks for updates and downloads them without a request.
    auto_update: bool,
    /// Whether the panel at the right of the atlas tree shows.
    atlas_panel_open: bool,
    /// Whether the navigation rail shows the names of its pages.
    rail_expanded: bool,
    /// Zoom of the app in percent.
    zoom_percent: u16,
    /// The place of the window that the user moved or resized last.
    window: Option<WindowPlace>,
    /// The folder of the build planner of the game that the user chose. `None` for the default.
    planner_folder: Option<PathBuf>,
    /// The settings of the in-game overlay.
    overlay: OverlaySettings,
    /// The entries of the database of each game that the user viewed, the last one first.
    database_viewed: BTreeMap<Game, Vec<EntryId>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            last_build: None,
            build_sort: BuildSort::default(),
            auto_update: true,
            atlas_panel_open: true,
            rail_expanded: true,
            zoom_percent: 100,
            window: None,
            planner_folder: None,
            overlay: OverlaySettings::default(),
            database_viewed: BTreeMap::new(),
        }
    }
}

/// The settings file of the user folder and an in-memory copy of it.
#[derive(Debug)]
struct SettingsFile {
    path: PathBuf,
    settings: Settings,
    /// Why the file could not be read. The app then uses the default settings and never writes
    /// the file, so the user can repair it.
    error: Option<String>,
}

impl SettingsFile {
    fn read(path: PathBuf) -> Self {
        let read = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|err| err.to_string()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(err) => Err(err.to_string()),
        };
        let (settings, error) = match read {
            Ok(settings) => (settings, None),
            Err(err) => (
                Settings::default(),
                Some(format!(
                    "Couldn't read settings file {} ({err}). Using default settings without \
                     modifying the file.",
                    path.display()
                )),
            ),
        };
        Self {
            path,
            settings,
            error,
        }
    }
}

/// The settings file and an in-memory copy of it. One store serves every session of the
/// process.
#[derive(Debug, Clone)]
pub(crate) struct SettingsStore {
    current: Arc<Mutex<SettingsFile>>,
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
    /// Reads the settings file. A missing file gives the default settings. A file that cannot be
    /// read gives the default settings and an [`Self::error`].
    pub(crate) fn open(path: PathBuf) -> Self {
        Self {
            current: Arc::new(Mutex::new(SettingsFile::read(path))),
        }
    }

    fn lock(&self) -> MutexGuard<'_, SettingsFile> {
        // Each change of the file is complete before the lock is released.
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Uses the settings file at `path` from now on.
    pub(crate) fn switch(&self, path: PathBuf) {
        *self.lock() = SettingsFile::read(path);
    }

    pub(crate) fn snapshot(&self) -> Settings {
        self.lock().settings.clone()
    }

    /// Why the settings file could not be read.
    pub(crate) fn error(&self) -> Option<String> {
        self.lock().error.clone()
    }

    /// Changes the settings. It writes the settings file only when a value changes and the file
    /// could be read.
    fn update(&self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let mut file = self.lock();
        let mut updated = file.settings.clone();
        change(&mut updated);
        if file.settings == updated {
            return Ok(());
        }
        if file.error.is_none() {
            if let Some(parent) = file.path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            write_atomic(&file.path, &serde_json::to_vec_pretty(&updated)?)?;
        }
        file.settings = updated;
        Ok(())
    }

    /// Remembers the saved build that is open.
    fn remember_last_build(&self, path: Option<&str>) -> io::Result<()> {
        self.update(|settings| settings.last_build = path.map(str::to_owned))
    }

    /// Remembers the sort mode of the build list.
    pub(crate) fn remember_build_sort(&self, sort: BuildSort) -> io::Result<()> {
        self.update(|settings| settings.build_sort = sort)
    }

    /// The sort mode of the build list.
    pub(crate) fn build_sort(&self) -> BuildSort {
        self.lock().settings.build_sort
    }

    /// Whether the app checks for updates and downloads them without a request.
    pub(crate) fn auto_update(&self) -> bool {
        self.lock().settings.auto_update
    }

    /// Remembers whether the app checks for updates and downloads them without a request.
    pub(crate) fn remember_auto_update(&self, enabled: bool) -> io::Result<()> {
        self.update(|settings| settings.auto_update = enabled)
    }

    /// The zoom of the app in percent.
    pub(crate) fn zoom_percent(&self) -> u16 {
        self.lock().settings.zoom_percent
    }

    /// Remembers the zoom of the app in percent.
    pub(crate) fn remember_zoom_percent(&self, percent: u16) -> io::Result<()> {
        self.update(|settings| settings.zoom_percent = percent)
    }

    /// The place of the window that the user moved or resized last.
    pub(crate) fn window_place(&self) -> Option<WindowPlace> {
        self.lock().settings.window.clone()
    }

    /// Remembers the place of a window.
    pub(crate) fn remember_window_place(&self, place: WindowPlace) -> io::Result<()> {
        self.update(|settings| settings.window = Some(place))
    }

    /// The settings of the in-game overlay.
    pub(crate) fn overlay(&self) -> OverlaySettings {
        self.lock().settings.overlay.clone()
    }

    /// Remembers the settings of the in-game overlay.
    pub(crate) fn remember_overlay(&self, overlay: OverlaySettings) -> io::Result<()> {
        self.update(|settings| settings.overlay = overlay)
    }

    /// Whether the panel at the right of the atlas tree shows.
    fn atlas_panel_open(&self) -> bool {
        self.lock().settings.atlas_panel_open
    }

    /// Remembers whether the panel at the right of the atlas tree shows.
    fn remember_atlas_panel_open(&self, open: bool) -> io::Result<()> {
        self.update(|settings| settings.atlas_panel_open = open)
    }

    /// Whether the navigation rail shows the names of its pages.
    fn rail_expanded(&self) -> bool {
        self.lock().settings.rail_expanded
    }

    /// Remembers whether the navigation rail shows the names of its pages.
    fn remember_rail_expanded(&self, expanded: bool) -> io::Result<()> {
        self.update(|settings| settings.rail_expanded = expanded)
    }

    /// The entries of the database of `game` that the user viewed, the last one first.
    fn database_viewed(&self, game: Game) -> Vec<EntryId> {
        let settings = &self.lock().settings;
        settings
            .database_viewed
            .get(&game)
            .cloned()
            .unwrap_or_default()
    }

    /// Remembers that the user viewed `entry` of the database of `game`.
    fn remember_database_viewed(&self, game: Game, entry: EntryId) -> io::Result<()> {
        self.update(|settings| {
            let viewed = settings.database_viewed.entry(game).or_default();
            viewed.retain(|known| *known != entry);
            viewed.insert(0, entry);
            viewed.truncate(VIEWED_LIMIT);
        })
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
    /// Why the settings file of the user folder could not be read.
    pub settings_error: Option<String>,
}

impl BuildSession {
    fn desktop_status(&self, session_status: SessionStatus) -> DesktopStatus {
        DesktopStatus {
            session_status,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            restore_errors: self.game_data.restore_errors(),
            settings_error: self.settings.error(),
        }
    }

    /// Returns the active game, data load status, and startup errors.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn status(&self) -> Result<DesktopStatus, SessionError> {
        let session_status = self.lock()?.session_status();
        Ok(self.desktop_status(session_status))
    }

    /// The status of the open builds. `None` when an operation of the session runs, so that the
    /// caller does not wait for it.
    #[must_use]
    pub fn try_session_status(&self) -> Option<SessionStatus> {
        let state = match self.state.try_lock() {
            Ok(state) => state,
            // A poisoned lock holds the last good build.
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(state.session_status())
    }

    /// Switches to `game` and shows its open build again as it was. The first switch to a game
    /// starts a clean build. The open build of the other game stays.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or cannot start a build.
    pub fn switch_game(&self, game: Game) -> Result<DesktopStatus, SessionError> {
        let mut state = self.lock()?;
        if state.active_game() != game || state.active_build().is_none() {
            state.switch_game(game);
            if state.active_build().is_none() {
                state.new_build(game)?;
            }
            // A game without a saved build must not replace the build that the next launch opens.
            if state.active_build_name().is_some() {
                self.remember_last_build(&state);
            }
        }
        Ok(self.desktop_status(state.session_status()))
    }

    /// Remembers the saved build of the active build for the next launch. `state` is the locked
    /// session of `self`. A settings file that cannot be written must not fail the action. Only a
    /// session with a window remembers it, because the next launch reopens it in a window.
    pub(crate) fn remember_last_build(&self, state: &BuildState) {
        if self.id.kind() != SessionKind::Window {
            return;
        }
        self.settings
            .remember_last_build(state.active_build_name())
            .ok();
    }

    /// Uses `folder` for the user data of all sessions from now on, and records it in `location`
    /// first, so that the next launch uses it too. The files of the old folder stay where they
    /// are. The build of each session keeps its content but no longer has a saved build, so a
    /// save asks for a name in the new folder. Returns `false` and changes nothing when `folder`
    /// is the current folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the location file cannot be written. The current folder then stays.
    pub fn change_user_folder(
        &self,
        folder: &UserFolder,
        location: &LocationFile,
    ) -> Result<bool, SessionError> {
        self.library.change_folder(folder, location, &self.settings)
    }

    /// The sort mode of the build list.
    #[must_use]
    pub fn build_sort(&self) -> BuildSort {
        self.settings.build_sort()
    }

    /// Remembers the sort mode of the build list for the next launch.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_build_sort(&self, sort: BuildSort) -> Result<(), SessionError> {
        self.settings_result(self.settings.remember_build_sort(sort))
    }

    /// Whether the panel at the right of the atlas tree shows. The default is `true`.
    #[must_use]
    pub fn atlas_panel_open(&self) -> bool {
        self.settings.atlas_panel_open()
    }

    /// Remembers for the next launch whether the panel at the right of the atlas tree
    /// shows.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_atlas_panel_open(&self, open: bool) -> Result<(), SessionError> {
        self.settings_result(self.settings.remember_atlas_panel_open(open))
    }

    /// Whether the navigation rail shows the names of its pages. The default is `true`.
    #[must_use]
    pub fn rail_expanded(&self) -> bool {
        self.settings.rail_expanded()
    }

    /// Remembers for the next launch whether the navigation rail shows the names of its pages.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_rail_expanded(&self, expanded: bool) -> Result<(), SessionError> {
        self.settings_result(self.settings.remember_rail_expanded(expanded))
    }

    /// The entries of the database of `game` that the user viewed, the last one first.
    #[must_use]
    pub fn database_viewed(&self, game: Game) -> Vec<EntryId> {
        self.settings.database_viewed(game)
    }

    /// Remembers for the next launch that the user viewed `entry` of the database of `game`.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_database_viewed(&self, game: Game, entry: EntryId) -> Result<(), SessionError> {
        self.settings_result(self.settings.remember_database_viewed(game, entry))
    }

    /// The league that the user chose for the prices of `game`. `None` for the current league.
    #[must_use]
    pub fn price_league(&self, game: Game) -> Option<String> {
        self.settings.overlay().league(game).map(str::to_owned)
    }

    /// The folder of the build planner of the game that the user chose. `None` for the default
    /// folder of the game.
    #[must_use]
    pub fn planner_folder(&self) -> Option<PathBuf> {
        self.settings.snapshot().planner_folder
    }

    /// Remembers the folder of the build planner of the game for the next launch.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn remember_planner_folder(&self, folder: PathBuf) -> Result<(), SessionError> {
        let update = |settings: &mut Settings| settings.planner_folder = Some(folder);
        self.settings_result(self.settings.update(update))
    }

    /// The result of a write of the settings file, with the path of the file in the error.
    fn settings_result(&self, written: io::Result<()>) -> Result<(), SessionError> {
        written.map_err(|source| SessionError::UserFolder {
            path: self.library.user_folder().settings_file(),
            source,
        })
    }

    /// Opens the saved build that was open at the end of the last launch, as upstream does.
    /// Returns why the build did not open. The session then keeps its new build. A build for
    /// another game version opens converted: the user converted it when they opened it.
    #[must_use]
    pub fn reopen_last_build(&self) -> Option<String> {
        self.library.with_saved_builds(|builds| {
            let path = self.settings.snapshot().last_build?;
            self.load_saved_build_from(builds, &path, pob_build::OldVersion::Convert)
                .err()
                .map(|message| format!("Couldn't reopen your last build: {message}"))
        })
    }
}
