//! The local build library that every session of the process shares.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use pob_build::{BuildState, SavedBuildsStore, SharedItemsStore};
use pob_core::Game;

/// Saved builds, shared items, and shared item sets on this computer. Clones share the same
/// library.
#[derive(Debug, Clone)]
pub struct Library {
    inner: Arc<LibraryInner>,
}

#[derive(Debug)]
struct LibraryInner {
    builds: SavedBuildsStore,
    saved_builds: Mutex<()>,
    shared_items: SharedItemsStore,
    shared_item_sets: PathBuf,
    /// Serializes every read-modify-write of the shared items and shared item sets files. The
    /// files have no file lock, and many sessions change them.
    shared_files: Mutex<SharedFiles>,
    /// The builds of the sessions that use this library. A rename or delete of a saved build
    /// updates each of them.
    open_builds: Mutex<Vec<Weak<Mutex<BuildState>>>>,
}

#[derive(Debug, Default)]
pub(super) struct SharedFiles {
    pub(super) item_ids: HashMap<Game, u32>,
    pub(super) item_set_ids: HashMap<Game, u32>,
}

impl Library {
    /// Creates a library with saved builds in `builds_dir`, and shared items and item sets next
    /// to it.
    pub(crate) fn new(builds_dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(LibraryInner {
                shared_items: SharedItemsStore::new(builds_dir.with_file_name("shared-items")),
                shared_item_sets: builds_dir.with_file_name("shared-item-sets"),
                builds: SavedBuildsStore::new(builds_dir),
                saved_builds: Mutex::default(),
                shared_files: Mutex::default(),
                open_builds: Mutex::default(),
            }),
        }
    }

    /// Directory where saved builds and folders live on disk.
    #[must_use]
    pub fn builds_dir(&self) -> &Path {
        self.inner.builds.dir()
    }

    /// Runs a saved-build operation from path lookup through disk I/O and session updates.
    /// Acquire this lock before any build lock.
    pub(crate) fn with_saved_builds<T>(&self, access: impl FnOnce(&SavedBuildsStore) -> T) -> T {
        let _saved_builds = self
            .inner
            .saved_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        access(&self.inner.builds)
    }

    pub(crate) fn shared_items(&self) -> &SharedItemsStore {
        &self.inner.shared_items
    }

    pub(crate) fn shared_item_sets_path(&self, game: Game) -> PathBuf {
        self.inner.shared_item_sets.join(format!("{game}.json"))
    }

    /// Holds the lock of the shared items and shared item sets files. Each file write is atomic,
    /// so the files stay valid after a panic that poisons the lock.
    pub(super) fn lock_shared_files(&self) -> MutexGuard<'_, SharedFiles> {
        self.inner
            .shared_files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Adds the build of a new session.
    pub(crate) fn add_open_build(&self, state: &Arc<Mutex<BuildState>>) {
        let mut open = self
            .inner
            .open_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        open.retain(|build| build.strong_count() > 0);
        open.push(Arc::downgrade(state));
    }

    /// Applies `update` to the build of each session, one build at a time. A session that is
    /// unavailable keeps its build.
    pub(crate) fn update_open_builds(&self, mut update: impl FnMut(&mut BuildState)) {
        let open: Vec<_> = self
            .inner
            .open_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(Weak::upgrade)
            .collect();
        for build in open {
            if let Ok(mut state) = build.lock() {
                update(&mut state);
            }
        }
    }
}
