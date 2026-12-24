//! Atlas passive tree editing session with undo/redo, dirty tracking, and library persistence.

mod edits;
mod import;
#[cfg(test)]
mod poe2_tests;
mod state;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex, MutexGuard};

use pob_build::atlas::planner::{self, AtlasPoints, AtlasStatTotals, AtlasTreePoints};
use pob_build::atlas::{AtlasError, AtlasLoadout, AtlasTree, AtlasVariant};
use pob_build::{BuildError, GameData};
use pob_core::Game;
use pob_data_gen::default_atlas_tree_version;
use pob_data_gen::tree::AtlasTreeData;

pub(crate) use state::AtlasState;
use state::{OpenTree, SaveSnapshot};

use crate::assets::AssetStore;
use crate::library::{Library, SavedAtlasEntry, SavedAtlasList};
use crate::settings::data_load::LoadedGameData;
use crate::{BuildSession, SessionError, Sessions};

/// Fallback atlas tree version for `game` when constructing a session before game data loads.
fn default_atlas_version(game: Game) -> &'static str {
    default_atlas_tree_version(game).unwrap_or(match game {
        Game::Poe1 => "3_30",
        Game::Poe2 => "1_0",
    })
}

/// Source of [`GameData`] for an [`AtlasSession`].
#[derive(Debug, Clone)]
enum AtlasDataSource {
    /// Shared startup game-data loader used by [`Sessions`] and [`BuildSession`].
    Loaded(LoadedGameData),
    /// Fixed [`GameData`] supplied directly by a caller or test.
    Fixed(Arc<GameData>),
}

impl AtlasDataSource {
    fn for_game(&self, game: Game) -> Result<Arc<GameData>, SessionError> {
        match self {
            Self::Loaded(loaded) => loaded
                .games()
                .iter()
                .find(|data| data.game == game)
                .cloned()
                .ok_or_else(|| BuildError::GameDataNotLoaded(game).into()),
            Self::Fixed(data) if data.game == game => Ok(Arc::clone(data)),
            Self::Fixed(_) => Err(BuildError::GameDataNotLoaded(game).into()),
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
    /// Total active loadout point usage vs budget across all trees.
    pub points: AtlasPoints,
    /// Active loadout point usage vs budget per tree (main first, then sub-trees in data order).
    pub tree_points: Vec<AtlasTreePoints>,
    /// Active loadout Atlas Master keystone usage vs budget (`0 / 0` for `PoE 1`).
    pub master_points: AtlasPoints,
    /// Active loadout aggregated stat totals and allocated keystones.
    pub totals: AtlasStatTotals,
}

/// The open atlas tree of the game that is not active.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAtlasTree {
    /// Game of the tree.
    pub game: Game,
    /// Saved library path, or `None` for an unsaved tree.
    pub name: Option<String>,
    /// Whether the tree differs from its last saved or opened clean state.
    pub is_dirty: bool,
}

/// An Atlas passive tree editing session with an open tree for each game, of which one is active.
/// Clones share the same open trees.
#[derive(Debug, Clone)]
pub struct AtlasSession {
    state: Arc<Mutex<AtlasState>>,
    library: Library,
    assets: AssetStore,
    game_data: AtlasDataSource,
}

impl AtlasSession {
    /// Creates an atlas session backed by an explicit [`GameData`] instance.
    #[must_use]
    pub fn new(library: Library, assets: AssetStore, game_data: Arc<GameData>) -> Self {
        let initial_game = game_data.game;
        Self::with_source(
            library,
            assets,
            AtlasDataSource::Fixed(game_data),
            initial_game,
        )
    }

    /// Creates an atlas session sharing the library, assets, and loaded game data of `sessions`.
    #[must_use]
    pub fn from_sessions(sessions: &Sessions) -> Self {
        Self::from_parts(
            sessions.library().clone(),
            sessions.assets().clone(),
            sessions.game_data().clone(),
            Game::Poe1,
        )
    }

    pub(crate) fn from_parts(
        library: Library,
        assets: AssetStore,
        game_data: LoadedGameData,
        initial_game: Game,
    ) -> Self {
        Self::with_source(
            library,
            assets,
            AtlasDataSource::Loaded(game_data),
            initial_game,
        )
    }

    fn with_source(
        library: Library,
        assets: AssetStore,
        game_data: AtlasDataSource,
        initial_game: Game,
    ) -> Self {
        let doc = AtlasTree::new(
            initial_game,
            default_atlas_version(initial_game),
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

    /// The active game, which is the game of the open atlas document.
    #[must_use]
    pub fn game(&self) -> Game {
        self.lock().open.doc.game
    }

    /// Returns whether the open atlas document has unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.lock().open.is_dirty()
    }

    /// Returns the saved library path of the open atlas document, if any.
    #[must_use]
    pub fn saved_name(&self) -> Option<String> {
        self.lock().open.saved_name.clone()
    }

    /// Returns whether an undo step is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.lock().open.can_undo()
    }

    /// Returns whether a redo step is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.lock().open.can_redo()
    }

    /// Returns a clone of the open [`AtlasTree`] document.
    #[must_use]
    pub fn document(&self) -> AtlasTree {
        self.lock().open.doc.clone()
    }

    /// Runs `read` with the [`AtlasTreeData`] for the open document's game, version, and variant.
    ///
    /// The session lock is released before calling `read`.
    ///
    /// # Errors
    ///
    /// Returns an error if game data for the document's game is not loaded or does not contain
    /// the document's atlas tree version and variant.
    pub fn with_tree_data<T>(
        &self,
        read: impl FnOnce(&AtlasTreeData) -> T,
    ) -> Result<T, SessionError> {
        let (game, version, variant) = {
            let state = self.lock();
            (
                state.open.doc.game,
                state.open.doc.tree_version.clone(),
                state.open.doc.variant,
            )
        };
        let game_data = self.game_data.for_game(game)?;
        let data = game_data.atlas_tree(Some(&version), variant.into())?;
        Ok(read(data))
    }

    /// Returns the combined point budget of the atlas tree `game`, `version`, and `variant`.
    ///
    /// # Errors
    ///
    /// Returns an error if game data for `game` is not loaded or does not contain that atlas tree
    /// version and variant.
    pub fn point_budget(
        &self,
        game: Game,
        version: &str,
        variant: AtlasVariant,
    ) -> Result<usize, SessionError> {
        let game_data = self.game_data.for_game(game)?;
        let data = game_data.atlas_tree(Some(version), variant.into())?;
        Ok(planner::total_budget(data))
    }

    /// Computes exact point usage and total budget for a saved atlas entry using loaded game data.
    ///
    /// Excludes free roots and `PoE 2` `free_allocate` nodes and sums budgets across all trees.
    ///
    /// # Errors
    ///
    /// Returns an error if the entry could not be parsed, game data for its game is not loaded,
    /// or its tree version and variant are unavailable.
    pub fn entry_points(&self, entry: &SavedAtlasEntry) -> Result<AtlasPoints, SessionError> {
        let (Some(game), Some(version), Some(variant)) =
            (entry.game, entry.tree_version.as_deref(), entry.variant)
        else {
            return Err(
                BuildError::InvalidInput("saved atlas entry is unreadable".to_owned()).into(),
            );
        };
        let game_data = self.game_data.for_game(game)?;
        let data = game_data.atlas_tree(Some(version), variant.into())?;
        entry.points_with_data(data).ok_or_else(|| {
            BuildError::InvalidInput("saved atlas entry is unreadable".to_owned()).into()
        })
    }

    /// Returns a consistent UI snapshot of the open atlas session, including total and per-tree
    /// point budgets, Master points, and aggregated stat totals.
    ///
    /// # Errors
    ///
    /// Returns an error if game data for the document's game is not loaded or does not contain
    /// the document's atlas tree version and variant.
    pub fn snapshot(&self) -> Result<AtlasSnapshot, SessionError> {
        let (tree, saved_name, is_dirty, revision, can_undo, can_redo) = {
            let state = self.lock();
            (
                state.open.doc.clone(),
                state.open.saved_name.clone(),
                state.open.is_dirty(),
                state.revision,
                state.open.can_undo(),
                state.open.can_redo(),
            )
        };
        let game_data = self.game_data.for_game(tree.game)?;
        let data = game_data.atlas_tree(Some(&tree.tree_version), tree.variant.into())?;
        let active = tree.active().ok_or(AtlasError::InvalidActiveLoadout {
            index: tree.active_loadout,
            count: tree.loadouts.len(),
        })?;
        let points = planner::points(data, active);
        let tree_points = planner::tree_points(data, active);
        let master_points = planner::master_points(data, active);
        let totals = planner::stat_totals(data, active);
        Ok(AtlasSnapshot {
            tree,
            saved_name,
            is_dirty,
            revision,
            can_undo,
            can_redo,
            points,
            tree_points,
            master_points,
            totals,
        })
    }

    fn with_active_loadout<T>(
        &self,
        read: impl FnOnce(&AtlasTreeData, &AtlasLoadout) -> T,
    ) -> Result<T, SessionError> {
        let doc = self.document();
        let game_data = self.game_data.for_game(doc.game)?;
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
    /// Returns an error if game data for the document's game is not loaded or does not contain
    /// the document's atlas tree version and variant.
    pub fn path_to(&self, target: u32) -> Result<Option<Vec<u32>>, SessionError> {
        self.with_active_loadout(|data, active| planner::path_to(data, active, target))
    }

    /// Returns the node IDs that [`Self::refund`] would remove in the active loadout.
    ///
    /// # Errors
    ///
    /// Returns an error if game data for the document's game is not loaded or does not contain
    /// the document's atlas tree version and variant.
    pub fn refund_preview(&self, target: u32) -> Result<Vec<u32>, SessionError> {
        self.with_active_loadout(|data, active| planner::refund_preview(data, active, target))
    }

    /// The open atlas tree of the game that is not active. `None` when that game has none, or only
    /// a new one that nothing changed.
    #[must_use]
    pub fn kept_tree(&self) -> Option<KeptAtlasTree> {
        self.lock().kept().map(|kept| KeptAtlasTree {
            game: kept.doc.game,
            name: kept.saved_name.clone(),
            is_dirty: kept.is_dirty(),
        })
    }

    /// Makes the open atlas tree of `game` active again as it was, or a new Standard tree of the
    /// default version when the game has none. The open tree of the other game stays.
    pub fn switch_game(&self, game: Game) {
        self.lock().switch_game(game, || {
            let version = self
                .game_data
                .for_game(game)
                .ok()
                .and_then(|data| {
                    let data = data.atlas_tree(None, AtlasVariant::Standard.into()).ok()?;
                    Some(data.tree.tree_version.clone())
                })
                .unwrap_or_else(|| default_atlas_version(game).to_owned());
            AtlasTree::new(game, version, AtlasVariant::Standard)
        });
    }

    /// Opens a fresh unsaved atlas tree for the default tree version of `game` and `variant`.
    ///
    /// Clears undo/redo history and resets `saved_name` to `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if `variant` is unsupported for `game`, game data for `game` is not
    /// loaded, or the default atlas tree is unavailable.
    pub fn new_tree(&self, game: Game, variant: AtlasVariant) -> Result<(), SessionError> {
        self.new_tree_for_version(game, None, variant)
    }

    /// Opens a fresh unsaved atlas tree for `game`, `version` (or the default version of `game`
    /// when `None`), and `variant`.
    ///
    /// # Errors
    ///
    /// Returns an error if `variant` is unsupported for `game`, game data for `game` is not
    /// loaded, or the requested version and variant are unavailable.
    pub fn new_tree_for_version(
        &self,
        game: Game,
        version: Option<&str>,
        variant: AtlasVariant,
    ) -> Result<(), SessionError> {
        if game == Game::Poe2 && variant != AtlasVariant::Standard {
            return Err(AtlasError::UnsupportedVariant { game, variant }.into());
        }
        let game_data = self.game_data.for_game(game)?;
        let data = game_data.atlas_tree(version, variant.into())?;
        let doc = AtlasTree::new(game, data.tree.tree_version.clone(), variant);
        self.lock().replace_document(doc, None, true);
        Ok(())
    }

    /// Loads a saved atlas tree from the library at `path` as the open tree of its game, and makes
    /// that game active. It validates every loadout against the resolved tree data without
    /// modifying the open session on error.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is unreadable or invalid, game data is not loaded, the tree
    /// version is unavailable, or any loadout references unknown nodes, choices, or Masters.
    pub fn load(&self, path: &str) -> Result<(), SessionError> {
        let doc = self.library.load_atlas_tree(path)?;
        let game_data = self.game_data.for_game(doc.game)?;
        let data = game_data.atlas_tree(Some(&doc.tree_version), doc.variant.into())?;
        for loadout in &doc.loadouts {
            planner::validate_loadout(data, loadout)?;
        }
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
        let snapshot = self.lock().open.save_snapshot();
        let Some(path) = snapshot.saved_name.clone() else {
            return Ok(None);
        };
        self.save_at(snapshot, &path).map(|(_, list)| Some(list))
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
        let snapshot = self.lock().open.save_snapshot();
        self.save_at(snapshot, path)
    }

    /// Saves the open atlas tree of the game that is not active at `path` as [`Self::save_as`]
    /// does, or at its own path with `None`. Returns `false` when it has no saved name yet and
    /// `path` is `None`, or when [`Self::kept_tree`] is `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if [`Self::save_as`] fails.
    pub fn save_kept(&self, path: Option<&str>) -> Result<bool, SessionError> {
        let Some(snapshot) = self.lock().kept().map(OpenTree::save_snapshot) else {
            return Ok(false);
        };
        let Some(path) = path
            .map(str::to_owned)
            .or_else(|| snapshot.saved_name.clone())
        else {
            return Ok(false);
        };
        self.save_at(snapshot, &path).map(|_| true)
    }

    fn save_at(
        &self,
        snapshot: SaveSnapshot,
        path: &str,
    ) -> Result<(String, SavedAtlasList), SessionError> {
        let SaveSnapshot {
            id,
            doc,
            saved_name,
        } = snapshot;
        let normalized = match path.rsplit_once('/') {
            Some((folder, name)) => format!("{folder}/{}", name.trim()),
            None => path.trim().to_owned(),
        };
        let own_path = saved_name.filter(|own| *own == path || *own == normalized);
        let (saved_path, list) = match own_path {
            Some(own) => {
                let list = self.library.save_atlas_tree(&own, &doc)?;
                (own, list)
            }
            None => self.library.save_new_atlas_tree(path, &doc)?,
        };
        self.lock().mark_saved(id, &saved_path, doc);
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
    /// Returns the [`AtlasSession`] owned by this build session (shared with its desktop window,
    /// when it has one).
    #[must_use]
    pub fn atlas_session(&self) -> AtlasSession {
        self.atlas.clone()
    }
}
