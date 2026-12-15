//! Tauri commands for structured item affix pool queries and affix crafting.

use pob_app::{
    AffixQuery, AffixSlotPatch, ApplyAffixRequest, CrucibleNode, ItemAffixPool, ItemAffixPreviews,
};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// Makes the handler of the given commands and of the affix and Crucible crafting commands.
macro_rules! with_affix_commands {
    ($($command:tt)*) => {
        edit::tree_specs::with_tree_spec_commands![
            $($command)*
            edit::items::affixes::available_item_affixes,
            edit::items::affixes::crucible_nodes,
            edit::items::affixes::crucible_preview,
            edit::items::affixes::crucible_mod_previews,
            edit::items::affixes::apply_item_affix,
            edit::items::affixes::set_item_affix_slot,
            edit::items::affixes::item_affix_previews,
            edit::items::mod_dialogs::item_enchantments,
            edit::items::mod_dialogs::enchant_item,
            edit::items::mod_dialogs::enchant_item_previews,
            edit::items::mod_dialogs::item_corrupt_options,
            edit::items::mod_dialogs::corrupt_item,
            edit::items::mod_dialogs::corrupt_mod_previews,
            edit::items::mod_dialogs::corrupt_item_preview,
            edit::items::mod_dialogs::item_implicit_options,
            edit::items::mod_dialogs::add_item_implicit,
            edit::items::mod_dialogs::implicit_mod_previews,
        ]
    };
}
pub(crate) use with_affix_commands;

impl DesktopState {
    pub(crate) fn available_item_affixes(
        &self,
        item_id: u32,
        query: &AffixQuery,
    ) -> Result<ItemAffixPool, String> {
        self.lock()?
            .available_item_affixes(item_id, query)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn apply_item_affix(
        &self,
        item_id: u32,
        request: &ApplyAffixRequest,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.apply_item_affix(item_id, request))
    }

    pub(crate) fn set_item_affix_slot(
        &self,
        item_id: u32,
        patch: &AffixSlotPatch,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_item_affix_slot(item_id, patch))
    }

    pub(crate) fn item_affix_previews(
        &self,
        item_id: u32,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, String> {
        self.lock()?
            .item_affix_previews(item_id, affix_ids)
            .map_err(|err| err.to_string())
    }
}

#[tauri::command]
pub(crate) async fn available_item_affixes(
    item_id: u32,
    query: AffixQuery,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPool, String> {
    run_blocking(state, move |desktop| {
        desktop.available_item_affixes(item_id, &query)
    })
    .await
}

#[tauri::command]
pub(crate) async fn apply_item_affix(
    item_id: u32,
    request: ApplyAffixRequest,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.apply_item_affix(item_id, &request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_item_affix_slot(
    item_id: u32,
    patch: AffixSlotPatch,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_item_affix_slot(item_id, &patch)
    })
    .await
}

#[tauri::command]
pub(crate) async fn item_affix_previews(
    item_id: u32,
    affix_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop.item_affix_previews(item_id, &affix_ids)
    })
    .await
}

#[tauri::command]
pub(crate) async fn crucible_nodes(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<Vec<CrucibleNode>, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .crucible_nodes(item_id)
            .map(|nodes| nodes.map_or_else(Vec::new, Vec::from))
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn crucible_preview(
    item_id: u32,
    selections: [String; 5],
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .crucible_preview(item_id, &selections)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn crucible_mod_previews(
    item_id: u32,
    mod_ids: Vec<String>,
    state: State<'_, DesktopState>,
) -> Result<ItemAffixPreviews, String> {
    run_blocking(state, move |desktop| {
        desktop
            .lock()?
            .crucible_mod_previews(item_id, &mod_ids)
            .map_err(|err| err.to_string())
    })
    .await
}
