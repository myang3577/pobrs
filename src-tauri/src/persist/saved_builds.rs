use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_app::{SavedBuildList, SavedKind};
use tauri::State;

#[tauri::command]
pub(crate) async fn list_saved_builds(
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, Workbench::list_saved_builds).await
}

#[tauri::command]
pub(crate) async fn save_build(
    name: String,
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.save_build(&name)).await
}

#[tauri::command]
pub(crate) async fn load_saved_build(
    name: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.load_saved_build(&name)).await
}

#[tauri::command]
pub(crate) async fn create_saved_folder(
    path: String,
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.create_saved_folder(&path)).await
}

#[tauri::command]
pub(crate) async fn rename_saved(
    kind: SavedKind,
    from: String,
    to: String,
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.rename_saved(kind, &from, &to)).await
}

#[tauri::command]
pub(crate) async fn copy_saved(
    kind: SavedKind,
    from: String,
    to: String,
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.copy_saved(kind, &from, &to)).await
}

#[tauri::command]
pub(crate) async fn delete_saved(
    kind: SavedKind,
    path: String,
    state: State<'_, Workbench>,
) -> Result<SavedBuildList, String> {
    run_blocking(state, move |desktop| desktop.delete_saved(kind, &path)).await
}
