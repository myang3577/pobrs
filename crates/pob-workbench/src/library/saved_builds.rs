//! Builds saved on this computer.

use crate::WorkbenchError;

use std::sync::Arc;

use pob_build::{
    GameData, SavedBuildList, SavedKind, active_spec, allocation_counts, evaluate_shown_build,
};
use pob_core::build_xml::BuildDocument;

use crate::views::{self, SessionView};
use crate::{BuildView, Workbench};

impl Workbench {
    /// Lists saved builds and their folders.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_saved_builds(&self) -> Result<SavedBuildList, WorkbenchError> {
        self.builds.list().map_err(WorkbenchError::from)
    }

    /// Saves the active build at `path`. Returns the list of saved builds.
    ///
    /// Only the saved file of the active build may be overwritten.
    ///
    /// The exported document becomes the clean state, so an edit made while the file is written
    /// stays unsaved. A build that replaced the active build in that time keeps its own state.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn save_build(&self, path: &str) -> Result<SavedBuildList, WorkbenchError> {
        let (snapshot, own_path) = {
            let state = self.lock()?;
            let snapshot = state.save_snapshot()?;
            let own_path = state
                .active_build_name()
                .filter(|own| *own == path || *own == path.trim())
                .map(str::to_owned);
            (snapshot, own_path)
        };
        let path = match own_path {
            Some(own) => self.builds.save(&own, &snapshot.xml).map(|()| own),
            None => self.builds.save_new(path, &snapshot.xml),
        }?;
        let mut state = self.lock()?;
        state.mark_saved_snapshot(&path, &snapshot);
        self.remember_last_build(&state);
        drop(state);
        self.list_saved_builds()
    }

    /// Saves the active build at its own path. Returns `false` when it has no saved build yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn save_active_build(&self) -> Result<bool, WorkbenchError> {
        let path = self.lock()?.active_build_name().map(str::to_owned);
        path.map_or(Ok(false), |path| self.save_build(&path).map(|_| true))
    }

    /// Makes a saved build the active build. It clears the undo history.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn load_saved_build(&self, name: &str) -> Result<BuildView, WorkbenchError> {
        let xml = self.builds.load(name)?;
        let mut state = self.lock()?;
        let import = state.import_build(&xml)?;
        state.mark_saved(name);
        self.remember_last_build(&state);
        self.view_with_output(&state, import.output)
            .map_err(WorkbenchError::from)
    }

    /// Creates a folder of saved builds.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn create_saved_folder(&self, path: &str) -> Result<SavedBuildList, WorkbenchError> {
        self.builds.create_folder(path)?;
        self.list_saved_builds()
    }

    /// Renames or moves a saved build or folder. The active build keeps its saved build.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn rename_saved(
        &self,
        kind: SavedKind,
        from: &str,
        to: &str,
    ) -> Result<SavedBuildList, WorkbenchError> {
        let to = match kind {
            SavedKind::Build => self.builds.rename(from, to),
            SavedKind::Folder => self.builds.rename_folder(from, to),
        }?;
        let mut state = self.lock()?;
        state.rename_saved(kind, from, &to);
        self.remember_last_build(&state);
        drop(state);
        self.list_saved_builds()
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
    ) -> Result<SavedBuildList, WorkbenchError> {
        match kind {
            SavedKind::Build => self.builds.copy(from, to),
            SavedKind::Folder => self.builds.copy_folder(from, to),
        }?;
        self.list_saved_builds()
    }

    /// Deletes a saved build, or a folder with all its builds.
    ///
    /// When this deletes the saved build of the active build, the active build has no saved name
    /// and becomes unsaved.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn delete_saved(
        &self,
        kind: SavedKind,
        path: &str,
    ) -> Result<SavedBuildList, WorkbenchError> {
        match kind {
            SavedKind::Build => self.builds.delete(path),
            SavedKind::Folder => self.builds.delete_folder(path),
        }?;
        let mut state = self.lock()?;
        state.forget_saved(kind, path);
        self.remember_last_build(&state);
        drop(state);
        self.list_saved_builds()
    }
}

/// Calculates a build that is not the active build and builds its UI view.
pub(crate) fn evaluated_view(
    doc: &BuildDocument,
    game_data: &Arc<GameData>,
) -> Result<BuildView, WorkbenchError> {
    let output = evaluate_shown_build(doc, game_data)?;
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let tree = game_data.tree_for_version(spec_version)?;
    let counts = allocation_counts(doc, Some(tree), Some(&game_data.constants), Some(&output));
    // A separate cache keeps the item metadata of the active build for its next view.
    views::build_view(
        doc,
        Some(tree),
        Some(game_data),
        Some(output),
        counts,
        SessionView::default(),
        &mut views::ItemViewCache::default(),
    )
    .map_err(WorkbenchError::from)
}
