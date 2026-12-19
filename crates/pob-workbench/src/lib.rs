//! Desktop session, views, edits, and local build storage.

pub mod assets;
mod base_items;
pub mod bundled_data;
pub mod edit;
mod error;
pub mod gems;
pub mod import;
pub mod library;
pub mod settings;
pub mod views;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use pob_build::{
    BuildError, BuildState, GameData, SavedBuildsStore, SharedItemsStore, UnifiedCalcOutput,
    active_spec,
};
use pob_core::Game;
use pob_data_gen::tree::PassiveTreeData;

pub use error::WorkbenchError;
pub use import::BuildImportSummary;
use settings::store::SettingsStore;
use views::DisplayItemView;
pub use views::{BuildView, SessionView};

/// Desktop session and its local build library. Clones share the same session and stores.
#[derive(Debug, Clone)]
pub struct Workbench {
    session: Arc<Mutex<BuildState>>,
    /// Item view metadata of the last view of the active build.
    item_views: Arc<Mutex<views::ItemViewCache>>,
    builds: SavedBuildsStore,
    shared_items: SharedItemsStore,
    shared_item_sets: PathBuf,
    settings: SettingsStore,
    assets: assets::AssetStore,
}

impl Workbench {
    /// Creates a new desktop state initialized to Path of Exile 1 with a clean Level 1 build.
    /// Saved builds live in `builds_dir`, and shared items next to it. Settings live in the file
    /// `settings_path`.
    #[must_use]
    pub fn new(builds_dir: PathBuf, settings_path: PathBuf) -> Self {
        let mut session = BuildState::new();
        let _ = session.new_build(Game::Poe1);
        Self {
            session: Arc::new(Mutex::new(session)),
            item_views: Arc::default(),
            shared_items: SharedItemsStore::new(builds_dir.with_file_name("shared-items")),
            shared_item_sets: builds_dir.with_file_name("shared-item-sets"),
            builds: SavedBuildsStore::new(builds_dir),
            settings: SettingsStore::open(settings_path),
            assets: assets::AssetStore::default(),
        }
    }

    /// Directory where saved builds and folders live on disk.
    #[must_use]
    pub fn builds_dir(&self) -> &std::path::Path {
        self.builds.dir()
    }

    fn lock(&self) -> Result<MutexGuard<'_, BuildState>, WorkbenchError> {
        self.session
            .lock()
            .map_err(|_| WorkbenchError::SessionUnavailable)
    }

    /// Imports a build into a new session build.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is invalid or the session cannot import it.
    pub fn import_build(&self, input: &str) -> Result<BuildImportSummary, WorkbenchError> {
        self.import_build_to(input, pob_build::ImportTarget::New, None)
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
    pub(crate) fn view_of(&self, state: &BuildState) -> Result<Option<BuildView>, WorkbenchError> {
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
    pub fn build_view(&self) -> Result<Option<BuildView>, WorkbenchError> {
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
    ) -> Result<Option<T>, WorkbenchError> {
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
mod base_items_tests;
#[cfg(test)]
mod tests;
