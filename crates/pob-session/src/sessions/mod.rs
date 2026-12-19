//! The open build sessions of the process and the stores and game data that they share.

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use pob_build::BuildState;
use pob_core::Game;

use crate::BuildSession;
use crate::assets::AssetStore;
use crate::library::Library;
use crate::settings::data_load::LoadedGameData;
use crate::settings::store::SettingsStore;

#[cfg(test)]
mod tests;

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
    /// Game of the active build, or the active game when the session has no build.
    pub game: Game,
    /// Saved build of the active build. `None` when the build is not saved.
    pub build_name: Option<String>,
    /// Whether the active build has unsaved changes.
    pub is_dirty: bool,
}

/// The open sessions of the process. Clones share the same sessions.
///
/// All sessions share one build library, one settings file, one asset store, and the loaded
/// game data of each game.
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
}

/// The open sessions in the order in which they opened, and the last ID number of each kind.
#[derive(Debug, Default)]
pub(crate) struct OpenSessions {
    sessions: Vec<(SessionId, BuildSession)>,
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
    /// Creates the sessions of the process with no open session. Saved builds live in
    /// `builds_dir`, and shared items next to it. Settings live in the file `settings_path`.
    #[must_use]
    pub fn new(builds_dir: PathBuf, settings_path: PathBuf) -> Self {
        Self {
            inner: Arc::new(SessionsInner {
                library: Library::new(builds_dir),
                settings: SettingsStore::open(settings_path),
                assets: AssetStore::default(),
                game_data: LoadedGameData::default(),
                open: Mutex::default(),
            }),
        }
    }

    /// The asset store of all sessions.
    #[must_use]
    pub fn assets(&self) -> &AssetStore {
        &self.inner.assets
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

    /// Opens a session with a clean Level 1 build of `game` and the loaded game data.
    #[must_use]
    pub fn open(&self, kind: SessionKind, game: Game) -> (SessionId, BuildSession) {
        self.with_open_sessions(|open| {
            let mut state = BuildState::new();
            for game_data in self.inner.game_data.games().iter().cloned() {
                state.load_game_data(game_data);
            }
            let _ = state.new_build(game);
            let session = BuildSession::new(
                state,
                self.inner.library.clone(),
                self.inner.settings.clone(),
                self.inner.assets.clone(),
                self.inner.game_data.clone(),
            );
            let id = open.next_id(kind);
            open.sessions.push((id, session.clone()));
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
        let open = self.with_open_sessions(|open| open.sessions.clone());
        open.into_iter()
            .map(|(id, session)| session.entry(id))
            .collect()
    }

    /// Closes the session with ID `id`. Returns `false` when no open session has the ID.
    #[must_use]
    pub fn close(&self, id: &SessionId) -> bool {
        self.with_open_sessions(|open| {
            let count = open.sessions.len();
            open.sessions.retain(|(open_id, _)| open_id != id);
            open.sessions.len() != count
        })
    }
}
