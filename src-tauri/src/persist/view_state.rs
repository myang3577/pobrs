use pob_workbench::Workbench;

use crate::run_blocking;
use pob_workbench::settings::view_state::ViewStateChange;
use pob_workbench::settings::view_state::ViewStateChanged;
use tauri::State;

#[tauri::command]
pub(crate) async fn set_view_state(
    change: ViewStateChange,
    state: State<'_, Workbench>,
) -> Result<ViewStateChanged, String> {
    run_blocking(state, move |desktop| desktop.set_view_state(change)).await
}
