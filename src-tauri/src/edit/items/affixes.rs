//! Tauri commands for structured item affix pool queries, affix crafting, and `PoE` 1 Cluster
//! Jewel crafting.

use pob_app::{
    AffixQuery, ApplyAffixRequest, ClusterJewelAffixPool, ClusterJewelCatalog,
    ClusterJewelCraftSpec, CrucibleNode, ItemAffixPool, ItemAffixPreviews,
};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

/// Makes the handler of the given commands and of the affix, Crucible, and Cluster Jewel crafting
/// commands.
macro_rules! with_affix_commands {
    ($($command:tt)*) => {
        edit::tree_specs::with_tree_spec_commands![
            $($command)*
            edit::items::affixes::available_item_affixes,
            edit::items::affixes::crucible_nodes,
            edit::items::affixes::crucible_preview,
            edit::items::affixes::crucible_mod_previews,
            edit::items::affixes::apply_item_affix,
            edit::items::affixes::item_affix_previews,
            edit::items::affixes::cluster_jewel_catalog,
            edit::items::affixes::cluster_jewel_affixes,
            edit::items::affixes::craft_cluster_jewel,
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

    pub(crate) fn item_affix_previews(
        &self,
        item_id: u32,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, String> {
        self.lock()?
            .item_affix_previews(item_id, affix_ids)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn cluster_jewel_catalog(&self) -> Result<ClusterJewelCatalog, String> {
        self.lock()?
            .cluster_jewel_catalog()
            .map_err(|err| err.to_string())
    }

    pub(crate) fn cluster_jewel_affixes(
        &self,
        base_name: &str,
        skill_id: &str,
    ) -> Result<ClusterJewelAffixPool, String> {
        self.lock()?
            .cluster_jewel_affixes(base_name, skill_id)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn craft_cluster_jewel(
        &self,
        spec: &ClusterJewelCraftSpec,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.craft_cluster_jewel(spec))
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
pub(crate) async fn cluster_jewel_catalog(
    state: State<'_, DesktopState>,
) -> Result<ClusterJewelCatalog, String> {
    run_blocking(state, DesktopState::cluster_jewel_catalog).await
}

#[tauri::command]
pub(crate) async fn cluster_jewel_affixes(
    base_name: String,
    skill_id: String,
    state: State<'_, DesktopState>,
) -> Result<ClusterJewelAffixPool, String> {
    run_blocking(state, move |desktop| {
        desktop.cluster_jewel_affixes(&base_name, &skill_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn craft_cluster_jewel(
    spec: ClusterJewelCraftSpec,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.craft_cluster_jewel(&spec)).await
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
