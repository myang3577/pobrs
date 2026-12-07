//! Tauri commands for passive tree allocation, previews, anoint ranking, tree URLs, and spec
//! comparison, and timeless jewel search.

use pob_app::{
    AnointRankResult, AppError, ApplyTimelessSeedRequest, NodeDiffPreview, NodePowerResult,
    PowerStat, TimelessFinderCatalog, TimelessSeedSearchRequest, TimelessSeedSearchResult,
    TimelessSeedSearchSnapshot, TreeSpecDiff,
};
use tauri::State;

use crate::{BuildView, DesktopState, run_blocking, view_with_output};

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

    pub(crate) fn preview_mastery_effect(
        &self,
        node_id: u32,
        effect_id: u32,
    ) -> Result<NodeDiffPreview, String> {
        self.lock()?
            .preview_mastery_effect(node_id, effect_id)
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
        stat: PowerStat,
        weapon_set: u32,
    ) -> Result<NodePowerResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_node_power(stat, weapon_set)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state.node_power_snapshot().map_err(|err| err.to_string())?
        };
        let batch = snapshot
            .compute_batch(stat, weapon_set)
            .map_err(|err| err.to_string())?;
        self.lock()?.store_node_power(&batch);
        Ok(batch.into_result(stat))
    }

    pub(crate) fn set_mastery_effect(
        &self,
        node_id: u32,
        effect_id: Option<u32>,
    ) -> Result<BuildView, String> {
        self.edit(|state| state.set_mastery_effect(node_id, effect_id))
    }

    pub(crate) fn reset_tree(&self) -> Result<BuildView, String> {
        self.edit(pob_app::AppState::reset_tree)
    }

    /// Returns the cached anoint ranking, or computes and caches it. The state lock is held only
    /// to read the cache, copy the build, and store the result.
    pub(crate) fn rank_anoints(
        &self,
        stat: PowerStat,
        query: Option<&str>,
    ) -> Result<AnointRankResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_anoint_ranking(stat, query)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state
                .anoint_ranking_snapshot()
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

    pub(crate) fn import_tree_url(&self, url: &str) -> Result<BuildView, String> {
        let mut state = self.lock()?;
        let output = state.import_tree_url(url).map_err(|err| err.to_string())?;
        view_with_output(&state, Some(output)).ok_or_else(|| AppError::NoActiveBuild.to_string())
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
pub(crate) async fn preview_mastery_effect(
    node_id: u32,
    effect_id: u32,
    state: State<'_, DesktopState>,
) -> Result<NodeDiffPreview, String> {
    run_blocking(state, move |desktop| {
        desktop.preview_mastery_effect(node_id, effect_id)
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
    stat: PowerStat,
    weapon_set: u32,
    state: State<'_, DesktopState>,
) -> Result<NodePowerResult, String> {
    run_blocking(state, move |desktop| {
        desktop.compute_node_power(stat, weapon_set)
    })
    .await
}

#[tauri::command]
pub(crate) async fn set_mastery_effect(
    node_id: u32,
    effect_id: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| {
        desktop.set_mastery_effect(node_id, effect_id)
    })
    .await
}

#[tauri::command]
pub(crate) async fn reset_tree(state: State<'_, DesktopState>) -> Result<BuildView, String> {
    run_blocking(state, DesktopState::reset_tree).await
}

#[tauri::command]
pub(crate) async fn rank_anoints(
    stat: PowerStat,
    query: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<AnointRankResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_anoints(stat, query.as_deref())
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
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.import_tree_url(&url)).await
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
pub(crate) async fn apply_timeless_seed(
    request: ApplyTimelessSeedRequest,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.apply_timeless_seed(&request)).await
}
