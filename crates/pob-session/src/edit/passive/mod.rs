//! Passive tree allocation, previews, anoint ranking, tree URLs, and spec
//! comparison, and timeless jewel search.

use pob_build::{
    AnointRankResult, ApplyTimelessSeedRequest, CancelToken, NodeDiffPreview, NodePowerRequest,
    NodePowerResult, PowerStat, TimelessFallbackWeightsRequest, TimelessFinderCatalog,
    TimelessModFilter, TimelessSeedSearchRequest, TimelessSeedSearchResult,
    TimelessSeedSearchSnapshot, TreeSpecDiff,
};

use crate::SessionError;
use crate::views::tree::cluster::{ClusterGraphView, cluster_graph_view};
use crate::{BuildSession, BuildView};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod timeless_tests;

impl BuildSession {
    /// Allocates or removes a passive node for the specified weapon set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn toggle_passive_node(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.toggle_passive_node(node_id, weapon_set))
    }

    /// Calculates the stat changes from toggling a passive node.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_node_toggle(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, SessionError> {
        self.lock()?
            .preview_node_toggle(node_id, weapon_set)
            .map_err(SessionError::from)
    }

    /// Allocates a path of passive nodes for the specified weapon set.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn allocate_passive_nodes(
        &self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.allocate_passive_nodes(node_ids, weapon_set))
    }

    /// Calculates the stat changes from allocating a passive path.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_nodes_allocation(
        &self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, SessionError> {
        self.lock()?
            .preview_nodes_allocation(node_ids, weapon_set)
            .map_err(SessionError::from)
    }

    /// Returns the cached node power heatmap, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result. The calculation stops
    /// before the next node when `cancel` is canceled.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` stops it.
    pub fn compute_node_power(
        &self,
        request: &NodePowerRequest,
        cancel: &CancelToken,
    ) -> Result<NodePowerResult, SessionError> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state.cached_node_power(request)? {
                return Ok(hit);
            }
            state.node_power_snapshot()?
        };
        let result = snapshot.compute(request, cancel)?;
        self.lock()?.store_node_power(&snapshot, &result)?;
        Ok(result)
    }

    /// Clears the active tree spec's passive allocations.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn reset_tree(&self) -> Result<BuildView, SessionError> {
        self.edit(pob_build::BuildState::reset_tree)
    }

    /// Returns the cached anoint ranking, or computes and caches it. The state lock is held only
    /// to read the cache, copy the build, and store the result.
    ///
    /// # Errors
    ///
    /// Returns an error if build data is unavailable, calculation fails, or ranking is canceled.
    pub fn rank_anoints(
        &self,
        stat: PowerStat,
        anoint: usize,
        query: Option<&str>,
        cancel: &CancelToken,
    ) -> Result<AnointRankResult, SessionError> {
        let snapshot = {
            if cancel.is_canceled() {
                return Err(pob_build::BuildError::Canceled.into());
            }
            let mut state = self.lock()?;
            if let Some(hit) = state.cached_anoint_ranking(stat, anoint, query)? {
                return Ok(hit);
            }
            state.anoint_ranking_snapshot(anoint)?
        };
        let batch = snapshot.compute_batch(stat, cancel)?;
        let mut state = self.lock()?;
        if cancel.is_canceled() {
            return Err(pob_build::BuildError::Canceled.into());
        }
        state.store_anoint_ranking(&batch);
        drop(state);
        Ok(batch.into_result(stat).filtered(query))
    }

    /// Encodes the active passive tree as a shareable tree URL.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn export_active_tree_url(&self) -> Result<String, SessionError> {
        self.lock()?
            .export_active_tree_url()
            .map_err(SessionError::from)
    }

    /// Adds a tree spec from a tree URL.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn import_tree_url(&self, url: &str, title: String) -> Result<BuildView, SessionError> {
        self.edit(|state| state.import_tree_url(url, title))
    }

    /// Compares passive allocations in two tree specs.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compare_tree_specs(
        &self,
        base_spec_index: u32,
        target_spec_index: u32,
    ) -> Result<TreeSpecDiff, SessionError> {
        self.lock()?
            .compare_tree_specs(base_spec_index, target_spec_index)
            .map_err(SessionError::from)
    }

    /// Returns the positioned `PoE` 1 cluster jewel subgraph for passive tree spec
    /// `spec_index` (1-based).
    ///
    /// # Errors
    ///
    /// Returns an error if the session lock fails or the active tree cannot be resolved.
    pub fn spec_cluster_graph(&self, spec_index: u32) -> Result<ClusterGraphView, SessionError> {
        let state = self.lock()?;
        let Some(doc) = state.active_build() else {
            return Ok(ClusterGraphView::default());
        };
        let mut preview = doc.clone();
        preview.active_spec = spec_index;
        let tree = state.active_tree()?;
        let game_data = state.game_data_shared(doc.game);
        Ok(cluster_graph_view(&preview, tree, game_data.as_deref()))
    }

    /// Lists the jewels and passives available in the Timeless Jewel finder.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn timeless_finder_catalog(
        &self,
        jewel_type: u8,
    ) -> Result<TimelessFinderCatalog, SessionError> {
        self.lock()?
            .timeless_finder_catalog(jewel_type)
            .map_err(SessionError::from)
    }

    /// Captures the build inputs needed to search Timeless Jewel seeds.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn timeless_search_snapshot(
        &self,
        request: &TimelessSeedSearchRequest,
    ) -> Result<TimelessSeedSearchSnapshot, SessionError> {
        self.lock()?
            .timeless_search_snapshot(request)
            .map_err(SessionError::from)
    }

    /// Finds Timeless Jewel seeds that match the selected passives and weights. The search stops
    /// before the next seed when `cancel` is canceled.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` stops it.
    pub fn find_timeless_seeds(
        &self,
        request: &TimelessSeedSearchRequest,
        cancel: &CancelToken,
    ) -> Result<TimelessSeedSearchResult, SessionError> {
        let snapshot = self.timeless_search_snapshot(request)?;
        snapshot.run(cancel).map_err(SessionError::from)
    }

    /// Copies the build under the lock and measures the Legion passives outside it.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn timeless_fallback_weights(
        &self,
        request: &TimelessFallbackWeightsRequest,
    ) -> Result<Vec<TimelessModFilter>, SessionError> {
        let snapshot = self.lock()?.timeless_fallback_snapshot(request)?;
        snapshot.run().map_err(SessionError::from)
    }

    /// Applies a Timeless Jewel result to a socket in the active tree.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn apply_timeless_seed(
        &self,
        request: &ApplyTimelessSeedRequest,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.apply_timeless_seed(request))
    }
}
