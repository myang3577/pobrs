//! Tauri commands for non-mutating item equip previews and item/jewel pool CRUD.

use pob_app::ItemDiffPreview;
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn preview_equip_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, String> {
        self.lock()?
            .preview_equip_item(slot, raw_text)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn preview_update_item_text(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, String> {
        self.lock()?
            .preview_update_item_text(slot, raw_text)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn add_item(&self, raw_text: &str) -> Result<BuildView, String> {
        self.edit(|state| state.add_item(raw_text))
    }

    pub(crate) fn update_item_by_id(
        &self,
        item_id: u32,
        raw_text: &str,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.update_item_by_id(item_id, raw_text))
    }

    pub(crate) fn delete_item(&self, item_id: u32) -> Result<BuildView, String> {
        self.edit(|state| state.delete_item(item_id))
    }
}

#[tauri::command]
pub(crate) async fn preview_equip_item(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_equip_item(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_update_item_text(
    slot: String,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<ItemDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_update_item_text(&slot, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_item(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_item(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn update_item_by_id(
    item_id: u32,
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.update_item_by_id(item_id, &raw_text)
    })
    .await
}

#[tauri::command]
pub(crate) async fn delete_item(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.delete_item(item_id)).await
}
