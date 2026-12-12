//! Tauri commands for passive tree allocation, previews, anoint ranking, tree URLs, and spec
//! comparison, and timeless jewel search.

use pob_app::{
    AnointRankResult, ApplyTimelessSeedRequest, NodeDiffPreview, NodePowerRequest, NodePowerResult,
    PowerStat, TimelessFallbackWeightsRequest, TimelessFinderCatalog, TimelessModFilter,
    TimelessSeedSearchRequest, TimelessSeedSearchResult, TimelessSeedSearchSnapshot, TreeSpecDiff,
};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking};

impl DesktopState {
    pub(crate) fn toggle_passive_node(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.toggle_passive_node(node_id, weapon_set))
    }

    pub(crate) fn preview_node_toggle(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_node_toggle(node_id, weapon_set)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn allocate_passive_nodes(
        &self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.allocate_passive_nodes(node_ids, weapon_set))
    }

    pub(crate) fn preview_nodes_allocation(
        &self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_nodes_allocation(node_ids, weapon_set)
            .map_err(|err| err.to_string())
    }

    /// Returns the cached node power heatmap, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result.
    pub(crate) fn compute_node_power(
        &self,
        request: &NodePowerRequest,
    ) -> Result<NodePowerResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_node_power(request)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state.node_power_snapshot().map_err(|err| err.to_string())?
        };
        let result = snapshot.compute(request).map_err(|err| err.to_string())?;
        self.lock()?
            .store_node_power(&snapshot, &result)
            .map_err(|err| err.to_string())?;
        Ok(result)
    }

    pub(crate) fn reset_tree(&self) -> Result<BuildView, String> {
        self.edit(pob_app::AppState::reset_tree)
    }

    /// Returns the cached anoint ranking, or computes and caches it. The state lock is held only
    /// to read the cache, copy the build, and store the result.
    pub(crate) fn rank_anoints(
        &self,
        stat: PowerStat,
        anoint: usize,
        query: Option<&str>,
    ) -> Result<AnointRankResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_anoint_ranking(stat, anoint, query)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state
                .anoint_ranking_snapshot(anoint)
                .map_err(|err| err.to_string())?
        };
        let batch = snapshot
            .compute_batch(stat)
            .map_err(|err| err.to_string())?;
        self.lock()?.store_anoint_ranking(&batch);
        Ok(batch.into_result(stat).filtered(query))
    }

    pub(crate) fn export_active_tree_url(&self) -> Result<String, String> {
        self.lock()?
            .export_active_tree_url()
            .map_err(|err| err.to_string())
    }

    pub(crate) fn import_tree_url(&self, url: &str, title: String) -> Result<BuildView, String> {
        self.edit(|state| state.import_tree_url(url, title))
    }

    pub(crate) fn compare_tree_specs(
        &self,
        base_spec_index: u32,
        target_spec_index: u32,
    ) -> Result<TreeSpecDiff, String> {
        self.lock()?
            .compare_tree_specs(base_spec_index, target_spec_index)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn timeless_finder_catalog(
        &self,
        jewel_type: u8,
    ) -> Result<TimelessFinderCatalog, String> {
        self.lock()?
            .timeless_finder_catalog(jewel_type)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn timeless_search_snapshot(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchSnapshot, String> {
        self.lock()?
            .timeless_search_snapshot(request)
            .map_err(|err| err.to_string())
    }

    pub(crate) fn find_timeless_seeds(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchResult, String> {
        let snapshot = self.timeless_search_snapshot(request)?;
        snapshot.run().map_err(|err| err.to_string())
    }

    /// Copies the build under the lock and measures the Legion passives outside it.
    pub(crate) fn timeless_fallback_weights(
        &self,
        request: &TimelessFallbackWeightsRequest,
    ) -> Result<Vec<TimelessModFilter>, String> {
        let snapshot = self
            .lock()?
            .timeless_fallback_snapshot(request)
            .map_err(|err| err.to_string())?;
        snapshot.run().map_err(|err| err.to_string())
    }

    pub(crate) fn apply_timeless_seed(
        &self,
        request: &ApplyTimelessSeedRequest,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.apply_timeless_seed(request))
    }
}

#[tauri::command]
pub(crate) async fn toggle_passive_node(
    node_id: u32,
    weapon_set: u32,
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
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
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_nodes_allocation(&node_ids, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn compute_node_power(
    request: NodePowerRequest,
    state: State<'_, DesktopState>,
) -> Result<NodePowerResult, String> {
    run_blocking(state, move |desktop| desktop.compute_node_power(&request)).await
}

#[tauri::command]
pub(crate) async fn reset_tree(state: State<'_, DesktopState>) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::reset_tree).await
}

#[tauri::command]
pub(crate) async fn rank_anoints(
    stat: PowerStat,
    anoint: usize,
    query: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<AnointRankResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_anoints(stat, anoint, query.as_deref())
    })
    .await
}

#[tauri::command]
pub(crate) async fn export_active_tree_url(
    state: State<'_, DesktopState>,
) -> Result<String, String> {
    run_blocking(state, DesktopState::export_active_tree_url).await
}

#[tauri::command]
pub(crate) async fn import_tree_url(
    url: String,
    title: String,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.import_tree_url(&url, title)).await
}

#[tauri::command]
pub(crate) async fn compare_tree_specs(
    base_spec_index: u32,
    target_spec_index: u32,
    state: State<'_, DesktopState>,
) -> Result<TreeSpecDiff, String> {
    run_blocking(state, move |desktop| {
        desktop.compare_tree_specs(base_spec_index, target_spec_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn timeless_finder_catalog(
    jewel_type: u8,
    state: State<'_, DesktopState>,
) -> Result<TimelessFinderCatalog, String> {
    run_blocking(state, move |desktop| {
        desktop.timeless_finder_catalog(jewel_type)
    })
    .await
}

#[tauri::command]
pub(crate) async fn find_timeless_seeds(
    request: TimelessSeedSearchRequest,
    state: State<'_, DesktopState>,
) -> Result<TimelessSeedSearchResult, String> {
    run_blocking(state, move |desktop| desktop.find_timeless_seeds(&request)).await
}

#[tauri::command]
pub(crate) async fn timeless_fallback_weights(
    request: TimelessFallbackWeightsRequest,
    state: State<'_, DesktopState>,
) -> Result<Vec<TimelessModFilter>, String> {
    run_blocking(state, move |desktop| {
        desktop.timeless_fallback_weights(&request)
    })
    .await
}

#[tauri::command]
pub(crate) async fn apply_timeless_seed(
    request: ApplyTimelessSeedRequest,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.apply_timeless_seed(&request)).await
}
