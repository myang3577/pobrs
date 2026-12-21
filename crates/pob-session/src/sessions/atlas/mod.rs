//! Atlas passive tree editing session with undo/redo, dirty tracking, and library persistence.

mod edits;
mod import;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex, MutexGuard};

use pob_build::atlas::planner::{self, AtlasPoints, AtlasStatTotals};
use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasTree, AtlasVariant};
use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_data_gen::default_atlas_tree_version;
use pob_data_gen::tree::AtlasTreeData;

use crate::assets::AssetStore;
use crate::library::{Library, SavedAtlasList};
use crate::settings::data_load::LoadedGameData;
use crate::{BuildSession, SessionError, Sessions};

/// Maximum number of snapshots kept in each undo/redo stack.
const HISTORY_LIMIT: usize = 50;

/// Fallback `PoE 1` atlas tree version when constructing a session before game data loads.
fn default_poe1_atlas_version() -> &'static str {
    default_atlas_tree_version(Game::Poe1).unwrap_or("3_30")
}

/// Source of `PoE 1` [`GameData`] for an [`AtlasSession`].
#[derive(Debug, Clone)]
enum AtlasDataSource {
    /// Shared startup game-data loader used by [`Sessions`] and [`BuildSession`].
    Loaded(LoadedGameData),
    /// Fixed [`GameData`] supplied directly by a caller or test.
    Fixed(Arc<GameData>),
}

impl AtlasDataSource {
    fn poe1(&self) -> Result<Arc<GameData>, SessionError> {
        match self {
            Self::Loaded(loaded) => loaded
                .games()
                .iter()
                .find(|data| data.game == Game::Poe1)
                .cloned()
                .ok_or_else(|| BuildError::GameDataNotLoaded(Game::Poe1).into()),
            Self::Fixed(data) if data.game == Game::Poe1 => Ok(Arc::clone(data)),
            Self::Fixed(_) => Err(BuildError::GameDataNotLoaded(Game::Poe1).into()),
        }
    }
}

/// Read-only snapshot of an open [`AtlasSession`] for UI rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasSnapshot {
    /// Active atlas tree document.
    pub tree: AtlasTree,
    /// Saved library path, or `None` for an unsaved tree.
    pub saved_name: Option<String>,
    /// Whether the document differs from its last saved or opened clean state.
    pub is_dirty: bool,
    /// Monotonic revision incremented on every document mutation, undo, redo, new, or load.
    pub revision: u64,
    /// Whether an undo step is available.
    pub can_undo: bool,
    /// Whether a redo step is available.
    pub can_redo: bool,
    /// Active loadout point usage vs budget.
    pub points: AtlasPoints,
    /// Active loadout aggregated stat totals and allocated keystones.
    pub totals: AtlasStatTotals,
}

/// The open document of an [`AtlasSession`] and its history. The [`Library`] holds the state of
/// every session, so a rename or delete of a saved atlas tree updates each of them.
#[derive(Debug)]
pub(crate) struct AtlasState {
    doc: AtlasTree,
    saved_name: Option<String>,
    undo: Vec<AtlasTree>,
    redo: Vec<AtlasTree>,
    clean: Option<AtlasTree>,
    generation: u64,
    revision: u64,
}

impl AtlasState {
    fn new_clean(doc: AtlasTree) -> Self {
        Self {
            clean: Some(doc.clone()),
            doc,
            saved_name: None,
            undo: Vec::new(),
            redo: Vec::new(),
            generation: 0,
            revision: 0,
        }
    }

    fn is_dirty(&self) -> bool {
        self.clean.as_ref() != Some(&self.doc)
    }

    fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Commits a document change to the undo stack when `self.doc` differs from `before`.
    fn commit_change(&mut self, before: AtlasTree) {
        if self.doc != before {
            push_bounded(&mut self.undo, before);
            self.redo.clear();
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Replaces the open document and resets undo/redo history. When `clean` is `false` (an
    /// imported unsaved tree), the document starts dirty until saved.
    fn replace_document(&mut self, doc: AtlasTree, saved_name: Option<String>, clean: bool) {
        self.clean = clean.then(|| doc.clone());
        self.doc = doc;
        self.saved_name = saved_name;
        self.undo.clear();
        self.redo.clear();
        self.generation = self.generation.wrapping_add(1);
        self.revision = self.revision.wrapping_add(1);
    }

    fn swap_history(&mut self, undo: bool) -> Result<(), SessionError> {
        let (from, to, label) = if undo {
            (&mut self.undo, &mut self.redo, "undo")
        } else {
            (&mut self.redo, &mut self.undo, "redo")
        };
        let snapshot = from
            .pop()
            .ok_or_else(|| BuildError::InvalidInput(format!("nothing to {label}")))?;
        let previous = std::mem::replace(&mut self.doc, snapshot);
        push_bounded(to, previous);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Follows the rename or move of the saved atlas tree, or of a folder (`is_folder`), at
    /// `from` to `to`. The dirty state does not change.
    pub(crate) fn rename_saved(&mut self, is_folder: bool, from: &str, to: &str) {
        if let Some(rest) = saved_path_below(self.saved_name.as_deref(), is_folder, from) {
            self.saved_name = Some(format!("{to}{rest}"));
        }
    }

    /// Forgets the saved name after the saved atlas tree, or a folder (`is_folder`) with it, at
    /// `path` is deleted.
    pub(crate) fn forget_saved(&mut self, is_folder: bool, path: &str) {
        if saved_path_below(self.saved_name.as_deref(), is_folder, path).is_some() {
            self.forget_saved_tree();
        }
    }

    /// Forgets the saved name, for example after a change of the user folder, which can have
    /// another atlas tree at that path. The open tree then has no clean state and is dirty.
    pub(crate) fn forget_saved_tree(&mut self) {
        self.saved_name = None;
        self.clean = None;
    }
}

/// The rest of `saved_name` after `path` when `path` is the saved tree itself or, with
/// `is_folder`, a folder that holds it.
fn saved_path_below<'a>(
    saved_name: Option<&'a str>,
    is_folder: bool,
    path: &str,
) -> Option<&'a str> {
    let rest = saved_name?.strip_prefix(path)?;
    let below = if is_folder {
        rest.starts_with('/')
    } else {
        rest.is_empty()
    };
    below.then_some(rest)
}

fn push_bounded(stack: &mut Vec<AtlasTree>, doc: AtlasTree) {
    if stack.len() == HISTORY_LIMIT {
        stack.remove(0);
    }
    stack.push(doc);
}

/// One open Atlas passive tree editing session. Clones share the same open document.
#[derive(Debug, Clone)]
pub struct AtlasSession {
    state: Arc<Mutex<AtlasState>>,
    library: Library,
    assets: AssetStore,
    game_data: AtlasDataSource,
}

impl AtlasSession {
    /// Creates an atlas session backed by an explicit `PoE 1` [`GameData`] instance.
    #[must_use]
    pub fn new(library: Library, assets: AssetStore, game_data: Arc<GameData>) -> Self {
        Self::with_source(library, assets, AtlasDataSource::Fixed(game_data))
    }

    /// Creates an atlas session sharing the library, assets, and loaded game data of `sessions`.
    #[must_use]
    pub fn from_sessions(sessions: &Sessions) -> Self {
        Self::from_parts(
            sessions.library().clone(),
            sessions.assets().clone(),
            sessions.game_data().clone(),
        )
    }

    pub(crate) fn from_parts(
        library: Library,
        assets: AssetStore,
        game_data: LoadedGameData,
    ) -> Self {
        Self::with_source(library, assets, AtlasDataSource::Loaded(game_data))
    }

    fn with_source(library: Library, assets: AssetStore, game_data: AtlasDataSource) -> Self {
        let doc = AtlasTree::new(
            Game::Poe1,
            default_poe1_atlas_version(),
            AtlasVariant::Standard,
        );
        let state = Arc::new(Mutex::new(AtlasState::new_clean(doc)));
        library.add_open_atlas_tree(&state);
        Self {
            state,
            library,
            assets,
            game_data,
        }
    }

    fn lock(&self) -> MutexGuard<'_, AtlasState> {
        // Edits restore or only commit complete states, so a poisoned lock still holds valid data.
        self.state.lock().unwrap_or_else(|poisoned| {
            self.state.clear_poison();
            poisoned.into_inner()
        })
    }

    /// The shared library store.
    #[must_use]
    pub const fn library(&self) -> &Library {
        &self.library
    }

    /// The shared asset store.
    #[must_use]
    pub const fn assets(&self) -> &AssetStore {
        &self.assets
    }

    /// Returns the monotonic revision counter of the open atlas document.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    /// Returns whether the open atlas document has unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.lock().is_dirty()
    }

    /// Returns the saved library path of the open atlas document, if any.
    #[must_use]
    pub fn saved_name(&self) -> Option<String> {
        self.lock().saved_name.clone()
    }

    /// Returns whether an undo step is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.lock().can_undo()
    }

    /// Returns whether a redo step is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.lock().can_redo()
    }

    /// Returns a clone of the open [`AtlasTree`] document.
    #[must_use]
    pub fn document(&self) -> AtlasTree {
        self.lock().doc.clone()
    }

    /// Runs `read` with the [`AtlasTreeData`] for the open document's version and variant.
    ///
    /// The session lock is released before calling `read`.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain the document's
    /// atlas tree version and variant.
    pub fn with_tree_data<T>(
        &self,
        read: impl FnOnce(&AtlasTreeData) -> T,
    ) -> Result<T, SessionError> {
        let (version, variant) = {
            let state = self.lock();
            (state.doc.tree_version.clone(), state.doc.variant)
        };
        let game_data = self.game_data.poe1()?;
        let data = game_data.atlas_tree(Some(&version), variant.into())?;
        Ok(read(data))
    }

    /// Returns the point budget of the atlas tree `version` and `variant`.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain that atlas tree
    /// version and variant.
    pub fn point_budget(
        &self,
        version: &str,
        variant: AtlasVariant,
    ) -> Result<usize, SessionError> {
        let game_data = self.game_data.poe1()?;
        let data = game_data.atlas_tree(Some(version), variant.into())?;
        Ok(planner::points(data, &AtlasLoadout::default()).budget)
    }

    /// Returns a consistent UI snapshot of the open atlas session, including point budget and
    /// aggregated stat totals.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain the document's
    /// atlas tree version and variant.
    pub fn snapshot(&self) -> Result<AtlasSnapshot, SessionError> {
        let (tree, saved_name, is_dirty, revision, can_undo, can_redo) = {
            let state = self.lock();
            (
                state.doc.clone(),
                state.saved_name.clone(),
                state.is_dirty(),
                state.revision,
                state.can_undo(),
                state.can_redo(),
            )
        };
        let game_data = self.game_data.poe1()?;
        let data = game_data.atlas_tree(Some(&tree.tree_version), tree.variant.into())?;
        let active = tree.active().ok_or(AtlasError::InvalidActiveLoadout {
            index: tree.active_loadout,
            count: tree.loadouts.len(),
        })?;
        let points = planner::points(data, active);
        let totals = planner::stat_totals(data, active);
        Ok(AtlasSnapshot {
            tree,
            saved_name,
            is_dirty,
            revision,
            can_undo,
            can_redo,
            points,
            totals,
        })
    }

    fn with_active_loadout<T>(
        &self,
        read: impl FnOnce(&AtlasTreeData, &AtlasLoadout) -> T,
    ) -> Result<T, SessionError> {
        let doc = self.document();
        let game_data = self.game_data.poe1()?;
        let data = game_data.atlas_tree(Some(&doc.tree_version), doc.variant.into())?;
        let active = doc.active().ok_or(AtlasError::InvalidActiveLoadout {
            index: doc.active_loadout,
            count: doc.loadouts.len(),
        })?;
        Ok(read(data, active))
    }

    /// Returns the shortest unallocated path to `target` in the active loadout.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain the document's
    /// atlas tree version and variant.
    pub fn path_to(&self, target: u32) -> Result<Option<Vec<u32>>, SessionError> {
        self.with_active_loadout(|data, active| planner::path_to(data, active, target))
    }

    /// Returns the node IDs that [`Self::refund`] would remove in the active loadout.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain the document's
    /// atlas tree version and variant.
    pub fn refund_preview(&self, target: u32) -> Result<Vec<u32>, SessionError> {
        self.with_active_loadout(|data, active| planner::refund_preview(data, active, target))
    }

    /// Opens a fresh unsaved atlas tree for the default `PoE 1` tree version and `variant`.
    ///
    /// Clears undo/redo history and resets `saved_name` to `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or lacks the default atlas tree.
    pub fn new_tree(&self, variant: AtlasVariant) -> Result<(), SessionError> {
        self.new_tree_for_version(None, variant)
    }

    /// Opens a fresh unsaved atlas tree for `version` (or the default `PoE 1` version when `None`)
    /// and `variant`.
    ///
    /// # Errors
    ///
    /// Returns an error if `PoE 1` game data is not loaded or does not contain the requested
    /// version and variant.
    pub fn new_tree_for_version(
        &self,
        version: Option<&str>,
        variant: AtlasVariant,
    ) -> Result<(), SessionError> {
        let game_data = self.game_data.poe1()?;
        let data = game_data.atlas_tree(version, variant.into())?;
        let doc = AtlasTree::new(Game::Poe1, data.tree.tree_version.clone(), variant);
        self.lock().replace_document(doc, None, true);
        Ok(())
    }

    /// Loads a saved atlas tree from the library at `path`.
    ///
    /// Resolves the tree version from the saved document; returns an error without modifying the
    /// currently open session if the file is invalid or the loaded game data does not contain that
    /// version and variant.
    ///
    /// # Errors
    ///
    /// Returns an error if reading or validating the file fails, `PoE 1` game data is not loaded,
    /// or the document's atlas tree version is not available in the loaded data.
    pub fn load(&self, path: &str) -> Result<(), SessionError> {
        let doc = self.library.load_atlas_tree(path)?;
        let game_data = self.game_data.poe1()?;
        let _ = game_data.atlas_tree(Some(&doc.tree_version), doc.variant.into())?;
        self.lock()
            .replace_document(doc, Some(path.to_owned()), true);
        Ok(())
    }

    /// Saves the open atlas tree to its current [`Self::saved_name`].
    ///
    /// Returns `Ok(None)` when the document has no saved name yet (use [`Self::save_as`]).
    ///
    /// # Errors
    ///
    /// Returns an error if validation or writing to the library fails.
    pub fn save(&self) -> Result<Option<SavedAtlasList>, SessionError> {
        let (doc, saved_name, generation) = {
            let state = self.lock();
            let Some(name) = state.saved_name.clone() else {
                return Ok(None);
            };
            (state.doc.clone(), name, state.generation)
        };
        let list = self.library.save_atlas_tree(&saved_name, &doc)?;
        let mut state = self.lock();
        if state.generation == generation {
            state.saved_name = Some(saved_name);
            state.clean = Some(doc);
        }
        Ok(Some(list))
    }

    /// Saves the open atlas tree to `path`, updating [`Self::saved_name`] and clearing the dirty
    /// flag.
    ///
    /// Overwrites when `path` matches the open document's own saved name, and creates a new file
    /// otherwise (failing if another saved atlas tree already uses `path`).
    ///
    /// # Errors
    ///
    /// Returns an error if validation fails, `path` is invalid or already taken by another file,
    /// or writing to the library fails.
    pub fn save_as(&self, path: &str) -> Result<(String, SavedAtlasList), SessionError> {
        let normalized = match path.rsplit_once('/') {
            Some((folder, name)) => format!("{folder}/{}", name.trim()),
            None => path.trim().to_owned(),
        };
        let (doc, own_path, generation) = {
            let state = self.lock();
            let own = state
                .saved_name
                .as_deref()
                .filter(|own| *own == path || *own == normalized)
                .map(str::to_owned);
            (state.doc.clone(), own, state.generation)
        };
        let (saved_path, list) = match own_path {
            Some(own) => {
                let list = self.library.save_atlas_tree(&own, &doc)?;
                (own, list)
            }
            None => self.library.save_new_atlas_tree(path, &doc)?,
        };
        let mut state = self.lock();
        if state.generation == generation {
            state.saved_name = Some(saved_path.clone());
            state.clean = Some(doc);
        }
        Ok((saved_path, list))
    }

    /// Restores the atlas document from before the last edit.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no edit to undo.
    pub fn undo(&self) -> Result<(), SessionError> {
        self.lock().swap_history(true)
    }

    /// Re-applies the last undone edit.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no undone edit to redo.
    pub fn redo(&self) -> Result<(), SessionError> {
        self.lock().swap_history(false)
    }
}

impl Sessions {
    /// Opens a new [`AtlasSession`] sharing this process's library, asset store, and loaded game
    /// data.
    #[must_use]
    pub fn atlas_session(&self) -> AtlasSession {
        AtlasSession::from_sessions(self)
    }
}

impl BuildSession {
    /// Opens a new [`AtlasSession`] sharing this session's library, asset store, and loaded game
    /// data.
    #[must_use]
    pub fn atlas_session(&self) -> AtlasSession {
        AtlasSession::from_parts(
            self.library.clone(),
            self.assets.clone(),
            self.game_data.clone(),
        )
    }
}
