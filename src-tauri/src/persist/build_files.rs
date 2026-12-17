use pob_workbench::Workbench;

use crate::BuildImportSummary;
use crate::run_blocking;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub(crate) async fn import_build_file(
    path: String,
    state: State<'_, Workbench>,
) -> Result<BuildImportSummary, String> {
    run_blocking(state, move |desktop| {
        desktop.import_build_file(Path::new(&path))
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_build_file(
    path: String,
    state: State<'_, Workbench>,
) -> Result<(), String> {
    run_blocking(state, move |desktop| {
        desktop.export_build_file(Path::new(&path))
    })
    .await
}
