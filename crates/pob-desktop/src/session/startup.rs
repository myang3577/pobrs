//! The game data load that every window waits for, and the build that a window opens with.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use pob_session::{SessionError, Sessions};

/// The build that a window shows when it opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupBuild {
    /// The saved build that was open at the end of the last launch, as upstream opens at start.
    LastBuild,
    /// The new build that the session opened with.
    New,
}

/// The game data load of the process. The first window to open runs it, and each later window
/// waits for it before its first view. Clones share the same load.
#[derive(Debug, Clone)]
pub struct GameDataLoad {
    inner: Arc<GameDataLoadInner>,
}

#[derive(Debug)]
struct GameDataLoadInner {
    sessions: Sessions,
    data_dir: Result<PathBuf, SessionError>,
    loaded: OnceLock<()>,
}

impl GameDataLoad {
    /// Creates the load of the game data in `data_dir` into `sessions`. Nothing loads before
    /// the first window opens, but the pictures of the games are available at once.
    #[must_use]
    pub fn new(sessions: Sessions, data_dir: Result<PathBuf, SessionError>) -> Self {
        if let Ok(dir) = &data_dir {
            sessions.locate_assets(dir);
        }
        Self {
            inner: Arc::new(GameDataLoadInner {
                sessions,
                data_dir,
                loaded: OnceLock::new(),
            }),
        }
    }

    /// Loads the game data on the first call. Later calls block until that load ends.
    pub(super) fn wait(&self) {
        let inner = &self.inner;
        inner
            .loaded
            .get_or_init(|| inner.sessions.load_game_data(&inner.data_dir));
    }
}
