use pob_workbench::{BuildImportSummary, Workbench};

use crate::run_blocking;
use pob_app::{BuildInputKind, ImportTarget};
use tauri::State;

#[tauri::command]
pub(crate) async fn import_build(
    input: String,
    target: ImportTarget,
    import_link: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildImportSummary, String> {
    run_blocking(state, move |desktop| {
        desktop.import_build_to(&input, target, import_link.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn check_build_input(
    input: String,
    state: State<'_, Workbench>,
) -> Result<BuildInputKind, String> {
    run_blocking(state, move |desktop| desktop.check_build_input(&input)).await
}
