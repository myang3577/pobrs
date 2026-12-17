use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_app::{
    AddImplicitRequest, CorruptItemRequest, ImplicitSourceId, ItemAffixPreviews,
    ItemCorruptOptions, ItemEnchantmentCatalog, ItemImplicitOptions,
};
use tauri::State;

#[tauri::command]
pub(crate) async fn item_enchantments(
    item_id: u32,
    state: State<'_, Workbench>,
) -> Result<ItemEnchantmentCatalog, String> {
    run_blocking(state, move |desktop| desktop.item_enchantments(item_id)).await
}

#[tauri::command]
pub(crate) async fn enchant_item(
    item_id: u32,
    slot: usize,
    line: Option<String>,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.enchant_item(item_id, slot, line.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn enchant_item_previews(
    item_id: u32,
    slot: usize,
    lines: Vec<String>,
    state: State<'_, Workbench>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop.enchant_item_previews(item_id, slot, &lines)
    })
    .await
}

#[tauri::command]
pub(crate) async fn item_corrupt_options(
    item_id: u32,
    state: State<'_, Workbench>,
) -> Result<ItemCorruptOptions, String> {
    run_blocking(state, move |desktop| desktop.item_corrupt_options(item_id)).await
}

#[tauri::command]
pub(crate) async fn corrupt_item(
    item_id: u32,
    request: CorruptItemRequest,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.corrupt_item(item_id, &request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn corrupt_mod_previews(
    item_id: u32,
    source: String,
    affix_ids: Vec<String>,
    state: State<'_, Workbench>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop.corrupt_mod_previews(item_id, &source, &affix_ids)
    })
    .await
}

#[tauri::command]
pub(crate) async fn corrupt_item_preview(
    item_id: u32,
    request: CorruptItemRequest,
    state: State<'_, Workbench>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| {
        desktop.corrupt_item_preview(item_id, &request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn item_implicit_options(
    item_id: u32,
    state: State<'_, Workbench>,
) -> Result<ItemImplicitOptions, String> {
    run_blocking(state, move |desktop| desktop.item_implicit_options(item_id)).await
}

#[tauri::command]
pub(crate) async fn add_item_implicit(
    item_id: u32,
    request: AddImplicitRequest,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.add_item_implicit(item_id, &request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn implicit_mod_previews(
    item_id: u32,
    source: ImplicitSourceId,
    mod_ids: Vec<String>,
    state: State<'_, Workbench>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop.implicit_mod_previews(item_id, source, &mod_ids)
    })
    .await
}
