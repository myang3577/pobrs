//! Tauri commands for passive tree node allocation, previews, and mastery selection.

use pob_app::{NodeDiffPreview, NodePowerResult, PowerStat};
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
