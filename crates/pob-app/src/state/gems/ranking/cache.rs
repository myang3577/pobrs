//! Bounded cache of gem rankings for the current build state.

use super::{GemRankingBatch, GemRankingCacheKey, RANK_STAT_COUNT};
use crate::state::EvalCache;
use crate::{AppError, AppState, GemRankStat, GemRankingResult};

/// Gem rankings by key, least recently used first.
pub(in crate::state) type GemRankingCache =
    EvalCache<GemRankingCacheKey, GemRankingResult, RANK_STAT_COUNT>;

impl AppState {
    /// Returns the cached gem ranking of `stat` for the current build, or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group
    /// does not exist, or an override is out of range.
    pub fn cached_gem_ranking(
        &mut self,
        group_index: usize,
        stat: GemRankStat,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<Option<GemRankingResult>, AppError> {
        let key = self.gem_ranking_key(group_index, level_override, quality_override)?;
        Ok(self.gem_ranking_cache.get(&key, stat.index()))
    }

    /// Caches `batch`. A batch of an older build state is ignored.
    pub fn store_gem_ranking(&mut self, batch: &GemRankingBatch) {
        if self.is_current(batch.key.build_generation, batch.key.revision) {
            self.gem_ranking_cache
                .put(batch.key.clone(), &batch.results);
        }
    }

    /// Returns the cached gem ranking of `stat`, or computes and caches it. See
    /// [`AppState::gem_ranking_snapshot`] for the overrides.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group
    /// does not exist, an override is out of range, or the baseline calculation fails.
    pub fn rank_gems(
        &mut self,
        group_index: usize,
        stat: GemRankStat,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<GemRankingResult, AppError> {
        if let Some(hit) =
            self.cached_gem_ranking(group_index, stat, level_override, quality_override)?
        {
            return Ok(hit);
        }
        let batch = self
            .gem_ranking_snapshot(group_index, level_override, quality_override)?
            .compute_batch(stat)?;
        self.store_gem_ranking(&batch);
        Ok(batch.into_result(stat))
    }
}
