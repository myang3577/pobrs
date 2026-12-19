//! Bounded cache of node power results for the current build state.

use super::types::NodePowerCacheKey;
use super::{NodePowerRequest, NodePowerResult, NodePowerSnapshot};
use crate::build_state::EvalCache;
use crate::{BuildError, BuildState, CancelToken};

/// Node power results by key, least recently used first.
pub(in crate::build_state) type NodePowerCache = EvalCache<NodePowerCacheKey, NodePowerResult, 1>;

impl BuildState {
    /// Key of `request` for the current build state.
    fn node_power_key(&self, request: &NodePowerRequest) -> Result<NodePowerCacheKey, BuildError> {
        Ok(NodePowerCacheKey {
            build_generation: self.build_generation,
            revision: self.revision,
            tree_version: self.active_tree_version()?,
            attribute: self.path_attribute(),
            request: request.clone(),
        })
    }

    /// Returns the cached node power of `request` for the current build, or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or it has no
    /// passive spec.
    pub fn cached_node_power(
        &mut self,
        request: &NodePowerRequest,
    ) -> Result<Option<NodePowerResult>, BuildError> {
        let key = self.node_power_key(request)?;
        Ok(self.node_power_cache.get(&key, 0))
    }

    /// Caches `result`, calculated from `snapshot`. A result of an older build state is ignored.
    ///
    /// # Errors
    ///
    /// Returns an error if the build of `snapshot` has no passive spec.
    pub fn store_node_power(
        &mut self,
        snapshot: &NodePowerSnapshot,
        result: &NodePowerResult,
    ) -> Result<(), BuildError> {
        let key = snapshot.key(&result.request)?;
        if self.is_current(key.build_generation, key.revision) {
            self.node_power_cache.put(key, &[Some(result.clone())]);
        }
        Ok(())
    }

    /// Returns the cached node power of `request`, or computes and caches it.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, it has no passive
    /// spec, the weapon set is invalid, or the baseline calculation fails.
    pub fn compute_node_power(
        &mut self,
        request: &NodePowerRequest,
    ) -> Result<NodePowerResult, BuildError> {
        if let Some(hit) = self.cached_node_power(request)? {
            return Ok(hit);
        }
        let snapshot = self.node_power_snapshot()?;
        let result = snapshot.compute(request, &CancelToken::new())?;
        self.store_node_power(&snapshot, &result)?;
        Ok(result)
    }
}
