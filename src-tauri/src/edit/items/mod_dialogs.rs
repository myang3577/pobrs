//! Tauri commands for the Enchant Item, Corrupt Item / Corrupted Item, and Add Implicit dialogs.

use pob_app::{
    AddImplicitRequest, CorruptItemRequest, ImplicitSourceId, ItemAffixPreviews,
    ItemCorruptOptions, ItemEnchantmentCatalog, ItemImplicitOptions,
};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

#[tauri::command]
pub(crate) async fn item_enchantments(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<ItemEnchantmentCatalog, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .item_enchantments(item_id)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn enchant_item(
    item_id: u32,
    slot: usize,
    line: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|state| state.enchant_item(item_id, slot, line.as_deref()))
    })
    .await
}

#[tauri::command]
pub(crate) async fn enchant_item_previews(
    item_id: u32,
    slot: usize,
    lines: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .enchant_item_previews(item_id, slot, &lines)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn item_corrupt_options(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<ItemCorruptOptions, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .item_corrupt_options(item_id)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn corrupt_item(
    item_id: u32,
    request: CorruptItemRequest,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|state| state.corrupt_item(item_id, &request))
    })
    .await
}

#[tauri::command]
pub(crate) async fn corrupt_mod_previews(
    item_id: u32,
    source: String,
    affix_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .corrupt_mod_previews(item_id, &source, &affix_ids)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn corrupt_item_preview(
    item_id: u32,
    request: CorruptItemRequest,
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .corrupt_item_preview(item_id, &request)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn item_implicit_options(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<ItemImplicitOptions, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .item_implicit_options(item_id)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn add_item_implicit(
    item_id: u32,
    request: AddImplicitRequest,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.edit(|state| state.add_item_implicit(item_id, &request))
    })
    .await
}

#[tauri::command]
pub(crate) async fn implicit_mod_previews(
    item_id: u32,
    source: ImplicitSourceId,
    mod_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .implicit_mod_previews(item_id, source, &mod_ids)
            .map_err(|err| err.to_string())
    })
    .await
}
