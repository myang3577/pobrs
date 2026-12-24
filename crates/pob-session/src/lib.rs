//! Build sessions, views, edits, and local build storage.

pub mod assets;
mod base_items;
pub mod crafting;
pub mod edit;
mod error;
pub mod gems;
pub mod import;
pub mod library;
pub mod poe_ninja;
pub mod sessions;
pub mod settings;
pub mod views;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pob_build::{BuildError, BuildState, GameData, UnifiedCalcOutput, active_spec};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;

use assets::AssetStore;
pub use error::SessionError;
pub use import::BuildImportSummary;
use library::Library;
use sessions::ChangeListeners;
pub use sessions::atlas::{self, AtlasSession, AtlasSnapshot, KeptAtlasTree};
pub use sessions::{
    ChangeSource, SessionChange, SessionEntry, SessionId, SessionIdError, SessionKind, Sessions,
};
use settings::data_load::LoadedGameData;
use settings::store::SettingsStore;
use views::DisplayItemView;
pub use views::{BuildView, SessionView};

/// The open build of each game, of which one is active, and the stores that they use. Clones share
/// the same builds.
#[derive(Debug, Clone)]
pub struct BuildSession {
    state: Arc<Mutex<BuildState>>,
    /// Item view metadata of the last view of the active build.
    item_views: Arc<Mutex<views::ItemViewCache>>,
    /// The build generation that this handle is for. Each lock fails when another build replaced
    /// it. `None` for a handle of whichever build is active.
    generation: Option<u64>,
    id: SessionId,
    library: Library,
    settings: SettingsStore,
    assets: AssetStore,
    game_data: LoadedGameData,
    atlas: AtlasSession,
    changes: Arc<ChangeListeners>,
}

/// The version of the active build of a session. Each build replacement increases `generation`.
/// Each change of the build (an edit, also of the notes, undo, redo, build replacement, or game
/// data load) increases `revision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildRevision {
    /// Count of active build replacements.
    pub generation: u64,
    /// Count of active build changes.
    pub revision: u64,
}

impl BuildRevision {
    /// The version of the active build of `state`.
    fn of(state: &BuildState) -> Self {
        Self {
            generation: state.build_generation(),
            revision: state.edit_count(),
        }
    }
}

impl BuildSession {
    /// Creates the session `id` of `state`. The library updates its saved build name when the
    /// saved build is renamed or deleted. [`Self::notify_change`] sends to `changes`.
    fn new(
        state: BuildState,
        id: SessionId,
        library: Library,
        settings: SettingsStore,
        assets: AssetStore,
        game_data: LoadedGameData,
        changes: Arc<ChangeListeners>,
    ) -> Self {
        let initial_game = state.active_game();
        let state = Arc::new(Mutex::new(state));
        library.add_open_build(&state);
        let atlas = AtlasSession::from_parts(
            library.clone(),
            assets.clone(),
            game_data.clone(),
            initial_game,
        );
        Self {
            state,
            item_views: Arc::default(),
            generation: None,
            id,
            library,
            settings,
            assets,
            game_data,
            atlas,
            changes,
        }
    }

    /// ID of the session.
    #[must_use]
    pub const fn id(&self) -> SessionId {
        self.id
    }

    /// Tells each receiver of [`Sessions::changes`] that `source` changed the build of the
    /// session.
    pub fn notify_change(&self, source: ChangeSource) {
        self.changes.send(&SessionChange::Build {
            id: self.id,
            source,
        });
    }

    /// A handle of this session for only the build of `generation`. When another build replaced
    /// that build, each call of the handle fails with [`SessionError::BuildReplaced`] before it
    /// reads or changes the build. The check runs under the session lock, so a replacement cannot
    /// come between the check and the call.
    #[must_use]
    pub fn for_generation(&self, generation: u64) -> Self {
        Self {
            generation: Some(generation),
            ..self.clone()
        }
    }

    /// The build library that all sessions share.
    #[must_use]
    pub const fn library(&self) -> &Library {
        &self.library
    }

    /// The asset store that all sessions share.
    #[must_use]
    pub const fn assets(&self) -> &AssetStore {
        &self.assets
    }

    /// Returns the version of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn revision(&self) -> Result<BuildRevision, SessionError> {
        Ok(BuildRevision::of(&*self.lock()?))
    }

    /// Gives the loaded game data to the build. A blank startup build of a game gets the data of
    /// that game. An unavailable session keeps its data.
    fn load_game_data(&self, games: &[Arc<GameData>]) {
        let Ok(mut state) = self.lock() else {
            return;
        };
        for game_data in games {
            state.load_game_data(Arc::clone(game_data));
            state.refresh_blank_build(game_data.game);
        }
    }

    /// The list entry of this session, which has ID `id`. `focused` tells whether its window is
    /// the last active window. The entry reads a poisoned session, because a list must show every
    /// session.
    fn entry(&self, id: SessionId, focused: bool) -> SessionEntry {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let doc = state.active_build();
        SessionEntry {
            id,
            kind: id.kind(),
            focused,
            game: state.active_game(),
            build_name: state.active_build_name().map(str::to_owned),
            class_name: doc.and_then(|doc| doc.meta.class_name.clone()),
            ascendancy: doc.and_then(|doc| doc.meta.ascend_class_name.clone()),
            level: doc.map(|doc| doc.meta.level),
            is_dirty: state.is_dirty(),
            revision: BuildRevision::of(&state),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, BuildState>, SessionError> {
        // An edit that panics returns the build to its state from before the edit, so a
        // poisoned lock holds the last good build.
        let state = self.state.lock().unwrap_or_else(|poisoned| {
            self.state.clear_poison();
            poisoned.into_inner()
        });
        if self
            .generation
            .is_some_and(|generation| generation != state.build_generation())
        {
            return Err(SessionError::BuildReplaced);
        }
        Ok(state)
    }

    /// Imports a build as the new active build. A build for another game version opens
    /// converted to the live version.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or the session cannot import it.
    pub fn import_build(&self, input: &str) -> Result<BuildImportSummary, SessionError> {
        self.import_build_to(
            input,
            pob_build::ImportTarget::New,
            None,
            pob_build::OldVersion::Convert,
        )
    }

    /// Imports a build like [`Self::import_build`], if the active build is still at the version
    /// `expected`. The check and the import run under one session lock, so an edit that the caller
    /// did not see cannot be lost.
    ///
    /// # Errors
    ///
    /// Returns [`SessionError::BuildChanged`] if the build is not at `expected`, or an error of
    /// [`Self::import_build`].
    pub fn import_build_at(
        &self,
        input: &str,
        expected: BuildRevision,
    ) -> Result<BuildImportSummary, SessionError> {
        let mut state = self.lock()?;
        let current = BuildRevision::of(&state);
        if current != expected {
            return Err(SessionError::BuildChanged { expected, current });
        }
        self.import_locked(
            &mut state,
            input,
            pob_build::ImportTarget::New,
            None,
            pob_build::OldVersion::Convert,
        )
    }

    /// Builds the UI view of the active build using an already-calculated output. `state` is
    /// the locked session of `self`.
    pub(crate) fn view_with_output(
        &self,
        state: &BuildState,
        output: Option<UnifiedCalcOutput>,
    ) -> Result<BuildView, BuildError> {
        let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
        let counts = state.allocation_counts(output.as_ref())?;
        // Each cache entry is checked against its item before use, so a poisoned cache is valid.
        let mut item_views = self
            .item_views
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let game_data = state.game_data_shared(doc.game);
        let mut view = views::build_view(
            doc,
            state.active_tree()?,
            game_data.as_ref(),
            output,
            counts,
            SessionView::of(state),
            &mut item_views,
        )?;
        DisplayItemView::show(&mut view, state.display_item(), doc, game_data.as_ref());
        Ok(view)
    }

    /// Calculates the active build, if the game data is loaded, and builds its UI view. `state`
    /// is the locked session of `self`.
    pub(crate) fn view_of(&self, state: &BuildState) -> Result<Option<BuildView>, SessionError> {
        if state.active_build().is_none() {
            return Ok(None);
        }
        let output = state.evaluate_active_build()?;
        Ok(Some(self.view_with_output(state, output)?))
    }

    /// Returns the current build view and calculates its stats when game data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session cannot be read or the build cannot be calculated.
    pub fn build_view(&self) -> Result<Option<BuildView>, SessionError> {
        self.view_of(&*self.lock()?)
    }

    /// Reads the requested game's data and the tree version selected for that game.
    ///
    /// The reader runs after the session lock is released. Returns `None` when the game data
    /// is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the selected tree version is missing.
    pub fn with_game_tree<T>(
        &self,
        game: Game,
        read: impl FnOnce(&GameData, &PassiveTreeData) -> T,
    ) -> Result<Option<T>, SessionError> {
        let (game_data, version) = {
            let state = self.lock()?;
            let Some(game_data) = state.game_data_shared(game) else {
                return Ok(None);
            };
            let version = state
                .active_build()
                .filter(|doc| doc.game == game)
                .and_then(active_spec)
                .and_then(|spec| spec.tree_version.clone());
            (game_data, version)
        };
        let tree = game_data.tree_for_version(version.as_deref())?;
        Ok(Some(read(&game_data, tree)))
    }

    /// Returns the active game, which is the game of the active build.
    #[must_use]
    pub fn active_game(&self) -> Game {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .active_game()
    }

    /// Returns whether the active build has unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.lock().is_ok_and(|state| state.is_dirty())
    }

    /// Returns whether the active build has an undo step available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.lock().is_ok_and(|state| state.can_undo())
    }

    /// Returns whether the active build has a redo step available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.lock().is_ok_and(|state| state.can_redo())
    }
}

#[cfg(test)]
mod tests;
