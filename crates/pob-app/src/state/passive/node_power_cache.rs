//! Bounded cache of node power results for the current build state.

use super::node_power_types::{NodePowerBatch, NodePowerCacheKey};
use super::weapon_sets::validate_weapon_set;
use crate::evaluate::active_spec;
use crate::state::EvalCache;
use crate::state::edit::not_found;
use crate::{AppError, AppState, NodePowerResult, PowerStat};

/// Node power results by key, least recently used first.
pub(in crate::state) type NodePowerCache =
    EvalCache<NodePowerCacheKey, NodePowerResult, { PowerStat::ALL.len() }>;

impl AppState {
    /// Key of the current build state for `weapon_set`.
    fn node_power_key(&self, weapon_set: u32) -> Result<NodePowerCacheKey, AppError> {
        let doc = self.active_build_ref()?;
        validate_weapon_set(doc.game, weapon_set)?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
        Ok(NodePowerCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            tree_version: bundle
                .tree_for_version(spec.tree_version.as_deref())
                .tree_version
                .clone(),
            weapon_set,
        })
    }

    /// Returns the cached node power of `stat` for the current build, or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, it has no passive
    /// spec, or `weapon_set` is invalid.
    pub fn cached_node_power(
        &mut self,
        stat: PowerStat,
        weapon_set: u32,
    ) -> Result<Option<NodePowerResult>, AppError> {
        let key = self.node_power_key(weapon_set)?;
        Ok(self.node_power_cache.get(&key, stat.index()))
    }

    /// Caches `batch`. A batch of an older build state is ignored.
    pub fn store_node_power(&mut self, batch: &NodePowerBatch) {
        if self.is_current(batch.key.build_generation, batch.key.revision) {
            self.node_power_cache.put(batch.key.clone(), &batch.results);
        }
    }

    /// Returns the cached node power of `stat`, or computes and caches it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, it has no passive
    /// spec, `weapon_set` is invalid, or the baseline calculation fails.
    pub fn compute_node_power(
        &mut self,
        stat: PowerStat,
        weapon_set: u32,
    ) -> Result<NodePowerResult, AppError> {
        if let Some(hit) = self.cached_node_power(stat, weapon_set)? {
            return Ok(hit);
        }
        let batch = self
            .node_power_snapshot()?
            .compute_batch(stat, weapon_set)?;
        self.store_node_power(&batch);
        Ok(batch.into_result(stat))
    }
}
