use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_workbench::edit::party::PartyEdit;
use tauri::State;

#[tauri::command]
pub(crate) async fn edit_party(
    edit: PartyEdit,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.edit_party(edit)).await
}
