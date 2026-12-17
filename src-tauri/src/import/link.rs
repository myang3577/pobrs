use pob_workbench::Workbench;

use crate::run_blocking;
use pob_workbench::import::link::BuildLinkView;
use tauri::State;

#[tauri::command]
pub(crate) async fn find_build_link(
    input: String,
    state: State<'_, Workbench>,
) -> Result<Option<BuildLinkView>, String> {
    run_blocking(state, move |desktop| desktop.find_build_link(&input)).await
}

#[tauri::command]
pub(crate) async fn download_build_link(
    input: String,
    state: State<'_, Workbench>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| desktop.download_build_link(&input)).await
}
