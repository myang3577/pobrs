use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_workbench::library::SharedItemView;
use tauri::State;

#[tauri::command]
pub(crate) async fn list_shared_items(
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, Workbench::list_shared_items).await
}

#[tauri::command]
pub(crate) async fn share_item(
    item_id: u32,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.share_item(item_id)).await
}

#[tauri::command]
pub(crate) async fn share_item_text(
    raw_text: String,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.share_item_text(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn add_shared_item(
    id: u32,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_shared_item(id)).await
}

#[tauri::command]
pub(crate) async fn delete_shared_item(
    id: u32,
    state: State<'_, Workbench>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.delete_shared_item(id)).await
}
