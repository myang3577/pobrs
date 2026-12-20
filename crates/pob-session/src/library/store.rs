//! The local build library that every session of the process shares.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use pob_build::{BUILD_EXTENSION, BuildState, DocumentStore, SavedKind, SharedItemsStore};
use pob_core::Game;

use super::atlas_trees::ATLAS_EXTENSION;
use crate::SessionError;
use crate::sessions::atlas::AtlasState;
use crate::settings::store::SettingsStore;
use crate::settings::{LocationFile, UserFolder};

/// Saved builds, atlas trees, shared items, and shared item sets in the user folder. Clones share
/// the same library.
#[derive(Debug, Clone)]
pub struct Library {
    inner: Arc<LibraryInner>,
}

#[derive(Debug)]
struct LibraryInner {
    /// The user folder and its saved builds. The lock serializes every saved-build operation.
    saved_builds: Mutex<SavedBuilds>,
    /// The saved atlas trees of the user folder. The lock serializes every atlas operation.
    atlas_trees: Mutex<DocumentStore>,
    /// Serializes every read-modify-write of the shared items and shared item sets files. The
    /// files have no file lock, and many sessions change them.
    shared_files: Mutex<SharedFiles>,
    /// The builds of the sessions that use this library. A rename or delete of a saved build
    /// updates each of them.
    open_builds: OpenDocuments<BuildState>,
    /// The atlas trees of the atlas sessions that use this library. A rename or delete of a saved
    /// atlas tree updates each of them.
    open_atlas_trees: OpenDocuments<AtlasState>,
}

/// The open documents of the sessions of a library, which end with their sessions.
type OpenDocuments<T> = Mutex<Vec<Weak<Mutex<T>>>>;

#[derive(Debug)]
struct SavedBuilds {
    folder: UserFolder,
    store: DocumentStore,
}

impl SavedBuilds {
    fn new(folder: &UserFolder) -> Self {
        Self {
            folder: folder.clone(),
            store: DocumentStore::new(folder.builds_dir(), BUILD_EXTENSION),
        }
    }
}

/// The shared items and shared item sets files of the user folder, and the highest IDs that
/// this process gave in them.
#[derive(Debug)]
pub(super) struct SharedFiles {
    pub(super) items: SharedItemsStore,
    item_sets_dir: PathBuf,
    pub(super) item_ids: HashMap<Game, u32>,
    pub(super) item_set_ids: HashMap<Game, u32>,
}

impl SharedFiles {
    fn new(folder: &UserFolder) -> Self {
        Self {
            items: SharedItemsStore::new(folder.shared_items_dir()),
            item_sets_dir: folder.shared_item_sets_dir(),
            item_ids: HashMap::new(),
            item_set_ids: HashMap::new(),
        }
    }

    /// The shared item sets file of a game.
    pub(super) fn item_sets_path(&self, game: Game) -> PathBuf {
        self.item_sets_dir.join(format!("{game}.json"))
    }
}

impl Library {
    /// Creates a library of the user folder `folder`.
    pub(crate) fn new(folder: &UserFolder) -> Self {
        Self {
            inner: Arc::new(LibraryInner {
                saved_builds: Mutex::new(SavedBuilds::new(folder)),
                atlas_trees: Mutex::new(DocumentStore::new(folder.atlas_dir(), ATLAS_EXTENSION)),
                shared_files: Mutex::new(SharedFiles::new(folder)),
                open_builds: Mutex::default(),
                open_atlas_trees: Mutex::default(),
            }),
        }
    }

    fn lock_saved_builds(&self) -> MutexGuard<'_, SavedBuilds> {
        // The stores hold only paths, so a poisoned lock still holds valid stores.
        self.inner
            .saved_builds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_atlas_trees(&self) -> MutexGuard<'_, DocumentStore> {
        self.inner
            .atlas_trees
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The user folder of the library.
    #[must_use]
    pub fn user_folder(&self) -> UserFolder {
        self.lock_saved_builds().folder.clone()
    }

    /// Directory where saved builds and folders live on disk.
    #[must_use]
    pub fn builds_dir(&self) -> PathBuf {
        self.lock_saved_builds().store.dir().to_path_buf()
    }

    /// Directory where saved atlas trees and folders live on disk.
    #[must_use]
    pub fn atlas_dir(&self) -> PathBuf {
        self.lock_atlas_trees().dir().to_path_buf()
    }

    /// The file or directory on disk for an existing saved build or folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the path is invalid or does not exist.
    pub fn saved_entry_path(&self, kind: SavedKind, path: &str) -> Result<PathBuf, SessionError> {
        self.with_saved_builds(|store| store.entry_path(kind, path))
            .map_err(SessionError::from)
    }

    /// Runs a saved-build operation from path lookup through disk I/O and session updates.
    /// Acquire this lock before any build lock.
    pub(crate) fn with_saved_builds<T>(&self, access: impl FnOnce(&DocumentStore) -> T) -> T {
        access(&self.lock_saved_builds().store)
    }

    /// Runs an atlas tree store operation under the atlas store lock.
    pub(super) fn with_atlas_trees<T>(&self, access: impl FnOnce(&DocumentStore) -> T) -> T {
        access(&self.lock_atlas_trees())
    }

    /// Holds the lock of the shared items and shared item sets files. Each file write is atomic,
    /// so the files stay valid after a panic that poisons the lock.
    pub(super) fn lock_shared_files(&self) -> MutexGuard<'_, SharedFiles> {
        self.inner
            .shared_files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Uses `folder` for the user data from now on, with the settings file in it, and records it
    /// in `location` first. The files of the old folder stay where they are. The build and the
    /// atlas tree of each open session keep their content and lose their saved files, because the
    /// new folder can have other files at those paths. Returns `false` and changes nothing when
    /// `folder` is the current folder.
    pub(crate) fn change_folder(
        &self,
        folder: &UserFolder,
        location: &LocationFile,
        settings: &SettingsStore,
    ) -> Result<bool, SessionError> {
        let mut saved_builds = self.lock_saved_builds();
        if saved_builds.folder.is_same(folder) {
            return Ok(false);
        }
        location.write(folder)?;
        let mut atlas_trees = self.lock_atlas_trees();
        let mut shared_files = self.lock_shared_files();
        *saved_builds = SavedBuilds::new(folder);
        *atlas_trees = DocumentStore::new(folder.atlas_dir(), ATLAS_EXTENSION);
        *shared_files = SharedFiles::new(folder);
        settings.switch(folder.settings_file());
        drop(shared_files);
        drop(atlas_trees);
        self.update_open_builds(|state| {
            if let Some(name) = state.active_build_name().map(str::to_owned) {
                state.forget_saved(SavedKind::Build, &name);
            }
        });
        self.update_open_atlas_trees(AtlasState::forget_saved_tree);
        Ok(true)
    }

    /// Adds the build of a new session.
    pub(crate) fn add_open_build(&self, state: &Arc<Mutex<BuildState>>) {
        add_open(&self.inner.open_builds, state);
    }

    /// Applies `update` to the build of each session, one build at a time. A session that is
    /// unavailable keeps its build.
    pub(crate) fn update_open_builds(&self, mut update: impl FnMut(&mut BuildState)) {
        for build in upgrade_open(&self.inner.open_builds) {
            if let Ok(mut state) = build.lock() {
                update(&mut state);
            }
        }
    }

    /// Adds the atlas tree of a new atlas session.
    pub(crate) fn add_open_atlas_tree(&self, state: &Arc<Mutex<AtlasState>>) {
        add_open(&self.inner.open_atlas_trees, state);
    }

    /// Applies `update` to the atlas tree of each atlas session, one tree at a time. The atlas
    /// store lock comes before each atlas tree lock.
    pub(super) fn update_open_atlas_trees(&self, mut update: impl FnMut(&mut AtlasState)) {
        for tree in upgrade_open(&self.inner.open_atlas_trees) {
            // Atlas edits commit only complete states, so a poisoned lock still holds valid data.
            update(&mut tree.lock().unwrap_or_else(PoisonError::into_inner));
        }
    }
}

/// Adds `state` to `open` and drops the documents of the sessions that ended.
fn add_open<T>(open: &OpenDocuments<T>, state: &Arc<Mutex<T>>) {
    let mut open = open.lock().unwrap_or_else(PoisonError::into_inner);
    open.retain(|document| document.strong_count() > 0);
    open.push(Arc::downgrade(state));
}

/// The documents of `open` whose sessions still exist.
fn upgrade_open<T>(open: &OpenDocuments<T>) -> Vec<Arc<Mutex<T>>> {
    open.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter_map(Weak::upgrade)
        .collect()
}
