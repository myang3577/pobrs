//! Tauri commands for builds saved on this computer.

use tauri::State;

use crate::{BuildView, DesktopState, run_blocking, view_with_output};

impl DesktopState {
    pub(crate) fn list_saved_builds(&self) -> Result<Vec<String>, String> {
        self.builds.list().map_err(|err| err.to_string())
    }

    /// Saves the active build under `name`. Returns the names of all saved builds.
    pub(crate) fn save_build(&self, name: &str) -> Result<Vec<String>, String> {
        let xml = self
            .lock()?
            .export_build_xml()
            .map_err(|err| err.to_string())?;
        self.builds
            .save(name, &xml)
            .map_err(|err| err.to_string())?;
        self.list_saved_builds()
    }

    /// Makes a saved build the active build. It clears the undo history.
    pub(crate) fn load_saved_build(&self, name: &str) -> Result<BuildView, String> {
        let xml = self.builds.load(name).map_err(|err| err.to_string())?;
        let mut state = self.lock()?;
        let import = state.import_build(&xml).map_err(|err| err.to_string())?;
        view_with_output(&state, import.output)
            .ok_or_else(|| pob_app::AppError::NoActiveBuild.to_string())
    }

    /// Deletes a saved build. Returns the names of the remaining saved builds.
    pub(crate) fn delete_saved_build(&self, name: &str) -> Result<Vec<String>, String> {
        self.builds.delete(name).map_err(|err| err.to_string())?;
        self.list_saved_builds()
    }
}

#[tauri::command]
pub(crate) async fn list_saved_builds(
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, DesktopState::list_saved_builds).await
}

#[tauri::command]
pub(crate) async fn save_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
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
pub(crate) async fn delete_saved_build(
    name: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<String>, String> {
    run_blocking(state, move |desktop| desktop.delete_saved_build(&name)).await
}
