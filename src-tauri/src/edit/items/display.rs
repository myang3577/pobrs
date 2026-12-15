//! Tauri commands of the display item of the Items tab.

use pob_app::AppState;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn open_build_item(&self, item_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.open_build_item(item_id))
    }

    pub(crate) fn open_item_text(&self, raw_text: &str) -> Result<BuildView, String> {
        self.edit(|state| state.open_item_text(raw_text))
    }

    pub(crate) fn set_display_item_text(&self, raw_text: &str) -> Result<BuildView, String> {
        self.edit(|state| state.set_display_item_text(raw_text))
    }

    pub(crate) fn close_display_item(&self) -> Result<BuildView, String> {
        self.edit(|state| {
            state.close_display_item();
            Ok(())
        })
    }

    pub(crate) fn save_display_item(&self) -> Result<BuildView, String> {
        self.edit(AppState::save_display_item)
    }
}

/// Shows a copy of build item `item_id` in the Items tab.
#[tauri::command]
pub(crate) async fn open_build_item(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.open_build_item(item_id)).await
}

/// Shows the new item `raw_text` in the Items tab.
#[tauri::command]
pub(crate) async fn open_item_text(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.open_item_text(&raw_text)).await
}

/// Replaces the text of the display item.
#[tauri::command]
pub(crate) async fn set_display_item_text(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_display_item_text(&raw_text)
    })
    .await
}

/// Hides the display item without a change to the build.
#[tauri::command]
pub(crate) async fn close_display_item(
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::close_display_item).await
}

/// Writes the display item to the build and hides it.
#[tauri::command]
pub(crate) async fn save_display_item(state: State<'_, DesktopState>) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::save_display_item).await
}
