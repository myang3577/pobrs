use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_core::Game;
use pob_workbench::library::shared_item_sets::SharedItemSetEdit;
use pob_workbench::library::shared_item_sets::SharedItemSetView;
use tauri::State;

#[tauri::command]
pub(crate) async fn list_shared_item_sets(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemSetView>, String> {
    run_blocking(state, move |desktop| desktop.list_shared_item_sets(game)).await
}

#[tauri::command]
pub(crate) async fn share_item_set(
    id: u32,
    position: usize,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemSetView>, String> {
    run_blocking(state, move |desktop| desktop.share_item_set(id, position)).await
}

#[tauri::command]
pub(crate) async fn add_shared_item_set(
    id: u32,
    position: usize,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_shared_item_set(id, position)
    })
    .await
}

#[tauri::command]
pub(crate) async fn edit_shared_item_set(
    edit: SharedItemSetEdit,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemSetView>, String> {
    run_blocking(state, move |desktop| desktop.edit_shared_item_set(edit)).await
}
