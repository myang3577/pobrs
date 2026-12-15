//! Tauri commands for builds saved on this computer.

use std::sync::Arc;

use pob_app::{
    GameBundle, SavedBuildList, SavedKind, active_spec, allocation_counts, evaluate_shown_build,
};
use pob_core::build_xml::BuildDocument;
use tauri::State;

use crate::build_view::{self, SessionView};
use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn list_saved_builds(&self) -> Result<SavedBuildList, String> {
        self.builds.list().map_err(|err| err.to_string())
    }

    /// Saves the active build at `path`. Returns the list of saved builds.
    ///
    /// It replaces the saved build of the active build. Like upstream, it does not replace
    /// another saved build.
    ///
    /// The exported document becomes the clean state, so an edit made while the file is written
    /// stays unsaved. A build that replaced the active build in that time keeps its own state.
    pub(crate) fn save_build(&self, path: &str) -> Result<SavedBuildList, String> {
        let (snapshot, own_path) = {
            let state = self.lock()?;
            let snapshot = state.save_snapshot().map_err(|err| err.to_string())?;
            let own_path = state
                .active_build_name()
                .filter(|own| *own == path || *own == path.trim())
                .map(str::to_owned);
            (snapshot, own_path)
        };
        let path = match own_path {
            Some(own) => self.builds.save(&own, &snapshot.xml).map(|()| own),
            None => self.builds.save_new(path, &snapshot.xml),
        }
        .map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        state.mark_saved_snapshot(&path, &snapshot);
        self.remember_last_build(&state);
        drop(state);
        self.list_saved_builds()
    }

    /// Saves the active build at its own path. Returns `false` when it has no saved build yet.
    pub(crate) fn save_active_build(&self) -> Result<bool, String> {
        let path = self.lock()?.active_build_name().map(str::to_owned);
        path.map_or(Ok(false), |path| self.save_build(&path).map(|_| true))
    }

    /// Makes a saved build the active build. It clears the undo history.
    pub(crate) fn load_saved_build(&self, name: &str) -> Result<BuildView, String> {
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        let import = state.import_build(&xml).map_err(|err| err.to_string())?;
        state.mark_saved(name);
        self.remember_last_build(&state);
        self.view_with_output(&state, import.output)
            .map_err(|err| err.to_string())
    }

    /// Creates a folder of saved builds.
    pub(crate) fn create_saved_folder(&self, path: &str) -> Result<SavedBuildList, String> {
        self.builds
            .create_folder(path)
            .map_err(|err| err.to_string())?;
        self.list_saved_builds()
    }

    /// Renames or moves a saved build or folder. The active build keeps its saved build.
    pub(crate) fn rename_saved(
        &self,
        kind: SavedKind,
        from: &str,
        to: &str,
    ) -> Result<SavedBuildList, String> {
        let to = match kind {
            SavedKind::Build => self.builds.rename(from, to),
            SavedKind::Folder => self.builds.rename_folder(from, to),
        }
        .map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        state.rename_saved(kind, from, &to);
        self.remember_last_build(&state);
        drop(state);
        self.list_saved_builds()
    }

    /// Copies a saved build or folder.
    pub(crate) fn copy_saved(
        &self,
        kind: SavedKind,
        from: &str,
        to: &str,
    ) -> Result<SavedBuildList, String> {
        match kind {
            SavedKind::Build => self.builds.copy(from, to),
            SavedKind::Folder => self.builds.copy_folder(from, to),
        }
        .map_err(|err| err.to_string())?;
        self.list_saved_builds()
    }

    /// Deletes a saved build, or a folder with all its builds.
    ///
    /// When this deletes the saved build of the active build, the active build has no saved name
    /// and becomes unsaved.
    pub(crate) fn delete_saved(
        &self,
        kind: SavedKind,
        path: &str,
    ) -> Result<SavedBuildList, String> {
        match kind {
            SavedKind::Build => self.builds.delete(path),
            SavedKind::Folder => self.builds.delete_folder(path),
        }
        .map_err(|err| err.to_string())?;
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
    bundle: &Arc<GameBundle>,
) -> Result<BuildView, String> {
    let output = evaluate_shown_build(doc, bundle).map_err(|err| err.to_string())?;
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let tree = bundle
        .tree_for_version(spec_version)
        .map_err(|err| err.to_string())?;
    let counts = allocation_counts(doc, Some(tree), Some(&bundle.constants), Some(&output));
    // A separate cache keeps the item metadata of the active build for its next view.
    build_view::build_view(
        doc,
        Some(tree),
        Some(bundle),
        Some(output),
        counts,
        SessionView::default(),
        &mut build_view::ItemViewCache::default(),
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) async fn list_saved_builds(
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, DesktopState::list_saved_builds).await
}

#[tauri::command]
pub(crate) async fn save_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.save_build(&name)).await
}

#[tauri::command]
pub(crate) async fn load_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.load_saved_build(&name)).await
}

#[tauri::command]
pub(crate) async fn create_saved_folder(
    path: String,
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.create_saved_folder(&path)).await
}

#[tauri::command]
pub(crate) async fn rename_saved(
    kind: SavedKind,
    from: String,
    to: String,
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.rename_saved(kind, &from, &to)).await
}

#[tauri::command]
pub(crate) async fn copy_saved(
    kind: SavedKind,
    from: String,
    to: String,
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.copy_saved(kind, &from, &to)).await
}

#[tauri::command]
pub(crate) async fn delete_saved(
    kind: SavedKind,
    path: String,
    state: State<'_, DesktopState>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.delete_saved(kind, &path)).await
}
