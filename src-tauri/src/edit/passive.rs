use pob_workbench::{BuildView, Workbench};

use crate::run_blocking;
use pob_app::{
    AnointRankResult, ApplyTimelessSeedRequest, CancelToken, NodeDiffPreview, NodePowerRequest,
    NodePowerResult, PowerStat, TimelessFallbackWeightsRequest, TimelessFinderCatalog,
    TimelessModFilter, TimelessSeedSearchRequest, TimelessSeedSearchResult, TreeSpecDiff,
};
use tauri::State;

#[tauri::command]
pub(crate) async fn toggle_passive_node(
    node_id: u32,
    weapon_set: u32,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.toggle_passive_node(node_id, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_node_toggle(
    node_id: u32,
    weapon_set: u32,
    state: State<'_, Workbench>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_node_toggle(node_id, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn allocate_passive_nodes(
    node_ids: Vec<u32>,
    weapon_set: u32,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.allocate_passive_nodes(&node_ids, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_nodes_allocation(
    node_ids: Vec<u32>,
    weapon_set: u32,
    state: State<'_, Workbench>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_nodes_allocation(&node_ids, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn compute_node_power(
    request: NodePowerRequest,
    state: State<'_, Workbench>,
) -> Result<NodePowerResult, String> {
    run_blocking(state, move |desktop| {
        desktop.compute_node_power(&request, &CancelToken::new())
    })
    .await
}

#[tauri::command]
pub(crate) async fn reset_tree(state: State<'_, Workbench>) -> Result<BuildView, String> {
    run_blocking(state, Workbench::reset_tree).await
}

#[tauri::command]
pub(crate) async fn rank_anoints(
    stat: PowerStat,
    anoint: usize,
    query: Option<String>,
    state: State<'_, Workbench>,
) -> Result<AnointRankResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_anoints(stat, anoint, query.as_deref(), &CancelToken::new())
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_active_tree_url(state: State<'_, Workbench>) -> Result<String, String> {
    run_blocking(state, Workbench::export_active_tree_url).await
}

#[tauri::command]
pub(crate) async fn import_tree_url(
    url: String,
    title: String,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.import_tree_url(&url, title)).await
}

#[tauri::command]
pub(crate) async fn compare_tree_specs(
    base_spec_index: u32,
    target_spec_index: u32,
    state: State<'_, Workbench>,
) -> Result<TreeSpecDiff, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_tree_specs(base_spec_index, target_spec_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn timeless_finder_catalog(
    jewel_type: u8,
    state: State<'_, Workbench>,
) -> Result<TimelessFinderCatalog, String> {
    run_blocking(state, move |desktop| {
        desktop.timeless_finder_catalog(jewel_type)
    })
    .await
}

#[tauri::command]
pub(crate) async fn find_timeless_seeds(
    request: TimelessSeedSearchRequest,
    state: State<'_, Workbench>,
) -> Result<TimelessSeedSearchResult, String> {
    run_blocking(state, move |desktop| {
        desktop.find_timeless_seeds(&request, &CancelToken::new())
    })
    .await
}

#[tauri::command]
pub(crate) async fn timeless_fallback_weights(
    request: TimelessFallbackWeightsRequest,
    state: State<'_, Workbench>,
) -> Result<Vec<TimelessModFilter>, String> {
    run_blocking(state, move |desktop| {
        desktop.timeless_fallback_weights(&request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn apply_timeless_seed(
    request: ApplyTimelessSeedRequest,
    state: State<'_, Workbench>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.apply_timeless_seed(&request)).await
}
