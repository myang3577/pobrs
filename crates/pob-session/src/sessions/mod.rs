//! The open build sessions of the process and the stores and game data that they share.

use std::fmt;
use std::path::Path;
use std::str::FromStr;
use std::sync::{Arc, Mutex, PoisonError};

use pob_build::BuildState;
use pob_core::Game;

use crate::assets::AssetStore;
use crate::library::Library;
use crate::settings::UserFolder;
use crate::settings::data_load::LoadedGameData;
use crate::settings::overlay::OverlaySettings;
use crate::settings::store::{SettingsStore, WindowPlace};
use crate::{BuildRevision, BuildSession, SessionError};

pub mod atlas;
mod changes;
#[cfg(test)]
mod tests;

pub(crate) use changes::ChangeListeners;
pub use changes::{ChangeSource, SessionChange};

/// Whether a session shows in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionKind {
    /// The session of a desktop window.
    Window,
    /// A session without a window.
    Windowless,
}

/// The ID of an open session: `w1`, `w2`, ... for sessions with a window, and `s1`, `s2`, ...
/// for sessions without a window. A process never gives an ID to two sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId {
    kind: SessionKind,
    number: u32,
}

impl SessionId {
    /// Whether the session shows in a window.
    #[must_use]
    pub const fn kind(self) -> SessionKind {
        self.kind
    }
}

/// A session ID text that is not `w<number>` or `s<number>`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a session ID. A session ID is `w` or `s` and a number, for example `w1`")]
pub struct SessionIdError(String);

impl FromStr for SessionId {
    type Err = SessionIdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || SessionIdError(text.to_owned());
        let kind = match text.chars().next() {
            Some('w') => SessionKind::Window,
            Some('s') => SessionKind::Windowless,
            _ => return Err(error()),
        };
        let digits = &text[1..];
        if !digits.chars().all(|digit| digit.is_ascii_digit()) {
            return Err(error());
        }
        let number = digits.parse().map_err(|_| error())?;
        Ok(Self { kind, number })
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = match self.kind {
            SessionKind::Window => 'w',
            SessionKind::Windowless => 's',
        };
        write!(f, "{prefix}{}", self.number)
    }
}

/// An open session and its active build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    /// ID of the session.
    pub id: SessionId,
    /// Whether the session shows in a window.
    pub kind: SessionKind,
    /// Whether the window of the session is the last active window of the app. The flag stays
    /// when the user switches to another app. Always `false` for a session without a window.
    pub focused: bool,
    /// Active game, which is the game of the active build.
    pub game: Game,
    /// Saved build of the active build. `None` when the build is not saved.
    pub build_name: Option<String>,
    /// Class of the active build.
    pub class_name: Option<String>,
    /// Ascendancy of the active build.
    pub ascendancy: Option<String>,
    /// Character level of the active build. `None` when the session has no build.
    pub level: Option<u32>,
    /// Whether the active build has unsaved changes.
    pub is_dirty: bool,
    /// Version of the active build.
    pub revision: BuildRevision,
}

/// The open sessions of the process. Clones share the same sessions.
///
/// All sessions share one user folder with the build library and the settings file, one asset
/// store, and the loaded game data of each game.
#[derive(Debug, Clone)]
pub struct Sessions {
    inner: Arc<SessionsInner>,
}

#[derive(Debug)]
struct SessionsInner {
    library: Library,
    settings: SettingsStore,
    assets: AssetStore,
    game_data: LoadedGameData,
    open: Mutex<OpenSessions>,
    changes: Arc<ChangeListeners>,
}

/// The open sessions in the order in which they opened, the session of the last active window,
/// and the last ID number of each kind.
#[derive(Debug, Default)]
pub(crate) struct OpenSessions {
    sessions: Vec<(SessionId, BuildSession)>,
    focused: Option<SessionId>,
    last_window: u32,
    last_windowless: u32,
}

impl OpenSessions {
    /// The open sessions.
    pub(crate) fn sessions(&self) -> Vec<BuildSession> {
        self.sessions
            .iter()
            .map(|(_, session)| session.clone())
            .collect()
    }

    fn next_id(&mut self, kind: SessionKind) -> SessionId {
        let last = match kind {
            SessionKind::Window => &mut self.last_window,
            SessionKind::Windowless => &mut self.last_windowless,
        };
        *last += 1;
        SessionId {
            kind,
            number: *last,
        }
    }
}

impl Sessions {
    /// Creates the sessions of the process with no open session. The user data lives in the
    /// user folder `user_folder`, and `assets` serves the visual assets of all sessions.
    #[must_use]
    pub fn new(user_folder: &Path, assets: AssetStore) -> Self {
        let folder = UserFolder::at(user_folder);
        Self {
            inner: Arc::new(SessionsInner {
                library: Library::new(&folder),
                settings: SettingsStore::open(folder.settings_file()),
                assets,
                game_data: LoadedGameData::default(),
                open: Mutex::default(),
                changes: Arc::default(),
            }),
        }
    }

    /// The build library of all sessions.
    #[must_use]
    pub fn library(&self) -> &Library {
        &self.inner.library
    }

    /// The asset store of all sessions.
    #[must_use]
    pub fn assets(&self) -> &AssetStore {
        &self.inner.assets
    }

    /// Whether the app checks for updates and downloads them without a request. The default is
    /// `true`.
    #[must_use]
    pub fn auto_update(&self) -> bool {
        self.inner.settings.auto_update()
    }

    /// Remembers whether the app checks for updates and downloads them without a request.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn set_auto_update(&self, enabled: bool) -> Result<(), SessionError> {
        self.settings_result(self.inner.settings.remember_auto_update(enabled))
    }

    /// The zoom of the app in percent. The default is 100.
    #[must_use]
    pub fn zoom_percent(&self) -> u16 {
        self.inner.settings.zoom_percent()
    }

    /// Remembers the zoom of the app in percent.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn set_zoom_percent(&self, percent: u16) -> Result<(), SessionError> {
        self.settings_result(self.inner.settings.remember_zoom_percent(percent))
    }

    /// The place of the window that the user moved or resized last. `None` before the first change.
    #[must_use]
    pub fn window_place(&self) -> Option<WindowPlace> {
        self.inner.settings.window_place()
    }

    /// Remembers the place of a window for the next one.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn set_window_place(&self, place: WindowPlace) -> Result<(), SessionError> {
        self.settings_result(self.inner.settings.remember_window_place(place))
    }

    /// The settings of the in-game overlay.
    #[must_use]
    pub fn overlay(&self) -> OverlaySettings {
        self.inner.settings.overlay()
    }

    /// Remembers the settings of the in-game overlay.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn set_overlay(&self, overlay: OverlaySettings) -> Result<(), SessionError> {
        self.settings_result(self.inner.settings.remember_overlay(overlay))
    }

    /// The result of a write of the settings file, with the path of the file in the error.
    fn settings_result(&self, written: std::io::Result<()>) -> Result<(), SessionError> {
        written.map_err(|source| SessionError::UserFolder {
            path: self.inner.library.user_folder().settings_file(),
            source,
        })
    }

    pub(crate) fn game_data(&self) -> &LoadedGameData {
        &self.inner.game_data
    }

    /// Runs `access` while no session opens or closes. It must not lock a session.
    pub(crate) fn with_open_sessions<T>(&self, access: impl FnOnce(&mut OpenSessions) -> T) -> T {
        // Each change of the list is complete before the lock is released, so a poisoned lock
        // still holds a valid list.
        let mut open = self
            .inner
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        access(&mut open)
    }

    /// Opens a session with a clean Level 1 build of `game` and the loaded game data, and tells
    /// the receivers of [`Self::changes`].
    #[must_use]
    pub fn open(&self, kind: SessionKind, game: Game) -> (SessionId, BuildSession) {
        self.with_open_sessions(|open| {
            let mut state = BuildState::new();
            for game_data in self.inner.game_data.games().iter().cloned() {
                state.load_game_data(game_data);
            }
            let _ = state.new_build(game);
            let id = open.next_id(kind);
            let session = BuildSession::new(
                state,
                id,
                self.inner.library.clone(),
                self.inner.settings.clone(),
                self.inner.assets.clone(),
                self.inner.game_data.clone(),
                Arc::clone(&self.inner.changes),
            );
            open.sessions.push((id, session.clone()));
            // The lock of the list keeps the changes in the order of the list.
            self.inner.changes.send(&SessionChange::Opened(id));
            (id, session)
        })
    }

    /// Returns the open session with ID `id`.
    #[must_use]
    pub fn get(&self, id: &SessionId) -> Option<BuildSession> {
        self.with_open_sessions(|open| {
            open.sessions
                .iter()
                .find(|(open_id, _)| open_id == id)
                .map(|(_, session)| session.clone())
        })
    }

    /// Lists the open sessions in the order in which they opened.
    #[must_use]
    pub fn list(&self) -> Vec<SessionEntry> {
        let (open, focused) = self.with_open_sessions(|open| (open.sessions.clone(), open.focused));
        open.into_iter()
            .map(|(id, session)| session.entry(id, focused == Some(id)))
            .collect()
    }

    /// Records that the window of the session `id` became the active window of the app. The
    /// window stays the focused one when it loses activity, so an agent can find the window that
    /// the user used last while the user works in another app.
    pub fn set_window_focused(&self, id: SessionId) {
        self.with_open_sessions(|open| open.focused = Some(id));
    }

    /// The session of the window that the user used last. `None` when that window is closed.
    #[must_use]
    pub fn focused_window(&self) -> Option<SessionId> {
        self.with_open_sessions(|open| open.focused)
    }

    /// Returns a receiver of each later change: a session that opens or closes, and each change
    /// that [`BuildSession::notify_change`] reports.
    #[must_use]
    pub fn changes(&self) -> async_channel::Receiver<SessionChange> {
        self.inner.changes.subscribe()
    }

    /// Closes the session with ID `id`, and tells the receivers of [`Self::changes`]. Returns
    /// `false` when no open session has the ID.
    #[must_use]
    pub fn close(&self, id: &SessionId) -> bool {
        self.with_open_sessions(|open| {
            let count = open.sessions.len();
            open.sessions.retain(|(open_id, _)| open_id != id);
            if open.focused.as_ref() == Some(id) {
                open.focused = None;
            }
            let closed = open.sessions.len() != count;
            if closed {
                self.inner.changes.send(&SessionChange::Closed(*id));
            }
            closed
        })
    }
}
