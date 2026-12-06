//! Bounded cache of node power results for the current build state.

use super::node_power::{NodePowerBatch, NodePowerCacheKey, PowerSlots};
use super::weapon_sets::validate_weapon_set;
use crate::evaluate::active_spec;
use crate::state::edit::not_found;
use crate::{AppError, AppState, NodePowerResult, PowerStat};

/// Most cache buckets. One bucket holds the results of one key.
pub(super) const NODE_POWER_CACHE_CAPACITY: usize = 8;

/// Node power results by key, least recently used first.
#[derive(Debug)]
pub(in crate::state) struct NodePowerCache {
    entries: Vec<(NodePowerCacheKey, PowerSlots)>,
}

impl NodePowerCache {
    pub(in crate::state) const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub(in crate::state) fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns a cached result and makes its bucket the most recently used.
    pub(super) fn get(
        &mut self,
        key: &NodePowerCacheKey,
        stat: PowerStat,
    ) -> Option<NodePowerResult> {
        let position = self
            .entries
            .iter()
            .position(|(known, slots)| known == key && slots[stat.index()].is_some())?;
        let entry = self.entries.remove(position);
        let result = entry.1[stat.index()].clone();
        self.entries.push(entry);
        result
    }

    /// Adds the calculated stats of `results` to the bucket of `key`. The least recently used
    /// bucket goes when the cache is full.
    pub(super) fn put(&mut self, key: NodePowerCacheKey, results: &PowerSlots) {
        let mut slots = self
            .entries
            .iter()
            .position(|(known, _)| *known == key)
            .map_or_else(PowerSlots::default, |position| {
                self.entries.remove(position).1
            });
        for (slot, result) in slots.iter_mut().zip(results) {
            if result.is_some() {
                slot.clone_from(result);
            }
        }
        if self.entries.len() >= NODE_POWER_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push((key, slots));
    }
}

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
        Ok(self.node_power_cache.get(&key, stat))
    }

    /// Caches `batch`. A batch of an older build state is ignored.
    pub fn store_node_power(&mut self, batch: &NodePowerBatch) {
        if batch.key.build_generation == self.build_generation
            && batch.key.revision == self.revision
        {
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
