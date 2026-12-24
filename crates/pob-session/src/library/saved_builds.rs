//! Builds saved on this computer.

use crate::SessionError;

use std::sync::{Arc, MutexGuard};

use pob_build::{
    BuildError, BuildState, DocumentStore, GameData, ImportTarget, OldVersion, SavedBuildList,
    SavedKind, active_spec, allocation_counts, build_input_game, evaluate_shown_build,
};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use crate::views::{self, SessionView};
use crate::{BuildSession, BuildView, Library};

impl Library {
    /// Lists saved builds and their folders.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_saved_builds(&self) -> Result<SavedBuildList, SessionError> {
        self.with_saved_builds(|builds| builds.list_builds().map_err(SessionError::from))
    }

    /// The game of the saved build at `path`, read before the build loads. `None` when the file
    /// cannot be read or is not a build.
    #[must_use]
    pub fn saved_build_game(&self, path: &str) -> Option<Game> {
        let xml = self.with_saved_builds(|builds| builds.load(path)).ok()?;
        build_input_game(&xml)
    }

    /// Creates a folder of saved builds.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn create_saved_folder(&self, path: &str) -> Result<SavedBuildList, SessionError> {
        self.with_saved_builds(|builds| {
            builds.create_folder(path)?;
            builds.list_builds().map_err(SessionError::from)
        })
    }

    /// Copies a saved build or folder.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn copy_saved(
        &self,
        kind: SavedKind,
        from: &str,
        to: &str,
    ) -> Result<SavedBuildList, SessionError> {
        self.with_saved_builds(|builds| {
            match kind {
                SavedKind::Build => builds.copy(from, to),
                SavedKind::Folder => builds.copy_folder(from, to),
            }?;
            builds.list_builds().map_err(SessionError::from)
        })
    }
}

impl BuildSession {
    /// Saves the active build at `path`. Returns the list of saved builds.
    ///
    /// Only the saved file of the active build may be overwritten.
    ///
    /// The exported document becomes the clean state, so an edit made while the file is written
    /// stays unsaved. A build that replaced the saved build in that time keeps its own state.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn save_build(&self, path: &str) -> Result<SavedBuildList, SessionError> {
        self.library.with_saved_builds(|builds| {
            let state = self.lock()?;
            let game = state.active_game();
            self.save_build_at(builds, state, game, path)
        })
    }

    fn save_build_at(
        &self,
        builds: &DocumentStore,
        state: MutexGuard<'_, BuildState>,
        game: Game,
        path: &str,
    ) -> Result<SavedBuildList, SessionError> {
        let snapshot = state.save_snapshot(game)?;
        let own_path = state
            .build_name(game)
            .filter(|own| *own == path || *own == path.trim())
            .map(str::to_owned);
        drop(state);
        let path = match own_path {
            Some(own) => builds.save(&own, &snapshot.xml).map(|()| own),
            None => builds.save_new(path, &snapshot.xml),
        }?;
        #[cfg(test)]
        super::saved_builds_tests::after_save_write();
        let mut state = self.lock()?;
        state.mark_saved_snapshot(&path, &snapshot);
        self.remember_last_build(&state);
        drop(state);
        builds.list_builds().map_err(SessionError::from)
    }

    /// Saves the active build at its own path. Returns `false` when it has no saved build yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn save_active_build(&self) -> Result<bool, SessionError> {
        self.library.with_saved_builds(|builds| {
            let state = self.lock()?;
            let Some(path) = state.active_build_name().map(str::to_owned) else {
                return Ok(false);
            };
            let game = state.active_game();
            self.save_build_at(builds, state, game, &path).map(|_| true)
        })
    }

    /// Saves the open build of the game that is not active at `path`, or at its own path with
    /// `None`. Returns `false` when it has no saved build yet and `path` is `None`.
    ///
    /// # Errors
    ///
    /// Returns an error if the other game has no open build or the operation fails.
    pub fn save_kept_build(&self, path: Option<&str>) -> Result<bool, SessionError> {
        self.library.with_saved_builds(|builds| {
            let state = self.lock()?;
            let kept = state.kept_build().ok_or(BuildError::NoActiveBuild)?;
            let Some(path) = path.map(str::to_owned).or(kept.name) else {
                return Ok(false);
            };
            self.save_build_at(builds, state, kept.game, &path)
                .map(|_| true)
        })
    }

    /// Makes a saved build the active build of its game and switches to that game. It clears the
    /// undo history. `old` tells what a build for another game version does.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn load_saved_build(&self, name: &str, old: OldVersion) -> Result<BuildView, SessionError> {
        self.library
            .with_saved_builds(|builds| self.load_saved_build_from(builds, name, old))
    }

    pub(crate) fn load_saved_build_from(
        &self,
        builds: &DocumentStore,
        name: &str,
        old: OldVersion,
    ) -> Result<BuildView, SessionError> {
        let xml = builds.load(name)?;
        let mut state = self.lock()?;
        let import = state.import_build_to(&xml, ImportTarget::New, None, old)?;
        state.mark_saved(name);
        self.remember_last_build(&state);
        self.view_with_output(&state, import.output)
            .map_err(SessionError::from)
    }

    /// Renames or moves a saved build or folder. The open builds of each session keep their saved
    /// builds.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn rename_saved(
        &self,
        kind: SavedKind,
        from: &str,
        to: &str,
    ) -> Result<SavedBuildList, SessionError> {
        self.library.with_saved_builds(|builds| {
            let to = match kind {
                SavedKind::Build => builds.rename(from, to),
                SavedKind::Folder => builds.rename_folder(from, to),
            }?;
            self.library
                .update_open_builds(|state| state.rename_saved(kind, from, &to));
            self.remember_last_build(&*self.lock()?);
            builds.list_builds().map_err(SessionError::from)
        })
    }

    /// Deletes a saved build, or a folder with all its builds.
    ///
    /// When this deletes the saved build of an open build of a session, that open build has no
    /// saved name and becomes unsaved.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn delete_saved(
        &self,
        kind: SavedKind,
        path: &str,
    ) -> Result<SavedBuildList, SessionError> {
        self.library.with_saved_builds(|builds| {
            match kind {
                SavedKind::Build => builds.delete(path),
                SavedKind::Folder => builds.delete_folder(path),
            }?;
            self.library
                .update_open_builds(|state| state.forget_saved(kind, path));
            self.remember_last_build(&*self.lock()?);
            builds.list_builds().map_err(SessionError::from)
        })
    }
}

/// Calculates a build that is not the active build and builds its UI view.
pub(crate) fn evaluated_view(
    doc: &BuildDocument,
    game_data: &Arc<GameData>,
) -> Result<BuildView, SessionError> {
    let output = evaluate_shown_build(doc, game_data)?;
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let tree = game_data.tree_for_version(spec_version)?;
    let counts = allocation_counts(doc, tree, &game_data.constants, Some(&output));
    // A separate cache keeps the item metadata of the active build for its next view.
    views::build_view(
        doc,
        Some(tree),
        Some(game_data),
        Some(output),
        Some(counts),
        SessionView::default(),
        &mut views::ItemViewCache::default(),
    )
    .map_err(SessionError::from)
}
