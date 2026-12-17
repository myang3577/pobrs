use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use tauri::State;

/// Shows a copy of build item `item_id` in the Items tab.
#[tauri::command]
pub(crate) async fn open_build_item(
    item_id: u32,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.open_build_item(item_id)).await
}

/// Shows the new item `raw_text` in the Items tab.
#[tauri::command]
pub(crate) async fn open_item_text(
    raw_text: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.open_item_text(&raw_text)).await
}

/// Replaces the text of the display item.
#[tauri::command]
pub(crate) async fn set_display_item_text(
    raw_text: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_display_item_text(&raw_text)
    })
    .await
}

/// Hides the display item without a change to the build.
#[tauri::command]
pub(crate) async fn close_display_item(state: State<'_, Workbench>) -> Result<BuildView, String> {
    run_blocking(state, Workbench::close_display_item).await
}

/// Writes the display item to the build and hides it.
#[tauri::command]
pub(crate) async fn save_display_item(state: State<'_, Workbench>) -> Result<BuildView, String> {
    run_blocking(state, Workbench::save_display_item).await
}
