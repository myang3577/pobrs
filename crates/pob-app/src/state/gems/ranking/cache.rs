//! Bounded cache of gem rankings for the current build state.

use super::{GemRankingBatch, GemRankingCacheKey, RANK_STAT_COUNT};
use crate::state::EvalCache;
use crate::{AppError, AppState, CancelToken, GemRankStat, GemRankingResult};

/// Gem rankings by key, least recently used first.
pub(in crate::state) type GemRankingCache =
    EvalCache<GemRankingCacheKey, GemRankingResult, RANK_STAT_COUNT>;

impl AppState {
    /// Returns the cached gem ranking of `stat` for the current build, or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, or the skill group
    /// or the gem slot does not exist.
    pub fn cached_gem_ranking(
        &mut self,
        group_index: usize,
        gem_index: usize,
        stat: GemRankStat,
    ) -> Result<Option<GemRankingResult>, AppError> {
        let key = self.gem_ranking_key(group_index, gem_index)?;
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
    /// [`AppState::gem_ranking_snapshot`] for the gem slot.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group or
    /// the gem slot does not exist, the baseline calculation fails, or `cancel` stops it.
    pub fn rank_gems(
        &mut self,
        group_index: usize,
        gem_index: usize,
        stat: GemRankStat,
        cancel: &CancelToken,
    ) -> Result<GemRankingResult, AppError> {
        if let Some(hit) = self.cached_gem_ranking(group_index, gem_index, stat)? {
            return Ok(hit);
        }
        let batch = self
            .gem_ranking_snapshot(group_index, gem_index)?
            .compute_batch(stat, cancel)?;
        self.store_gem_ranking(&batch);
        Ok(batch.into_result(stat))
    }
}
