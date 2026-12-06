//! Bounded cache of support gem rankings for the current build state.

use super::support_ranking::{SupportRankingBatch, SupportRankingCacheKey};
use crate::state::EvalCache;
use crate::{AppError, AppState, SupportRankStat, SupportRankingResult};

/// Support rankings by key, least recently used first.
pub(in crate::state) type SupportRankingCache =
    EvalCache<SupportRankingCacheKey, SupportRankingResult, 5>;

impl AppState {
    /// Returns the cached support ranking of `stat` for the current build, or `None` on a miss.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group
    /// does not exist, or an override is out of range.
    pub fn cached_support_ranking(
        &mut self,
        group_index: usize,
        stat: SupportRankStat,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<Option<SupportRankingResult>, AppError> {
        let key = self.support_ranking_key(group_index, level_override, quality_override)?;
        Ok(self.support_ranking_cache.get(&key, stat.index()))
    }

    /// Caches `batch`. A batch of an older build state is ignored.
    pub fn store_support_ranking(&mut self, batch: &SupportRankingBatch) {
        if self.is_current(batch.key.build_generation, batch.key.revision) {
            self.support_ranking_cache
                .put(batch.key.clone(), &batch.results);
        }
    }

    /// Returns the cached support ranking of `stat`, or computes and caches it. See
    /// [`AppState::support_ranking_snapshot`] for the overrides.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the skill group
    /// does not exist, an override is out of range, or the baseline calculation fails.
    pub fn rank_support_gems(
        &mut self,
        group_index: usize,
        stat: SupportRankStat,
        level_override: Option<u32>,
        quality_override: Option<u32>,
    ) -> Result<SupportRankingResult, AppError> {
        if let Some(hit) =
            self.cached_support_ranking(group_index, stat, level_override, quality_override)?
        {
            return Ok(hit);
        }
        let batch = self
            .support_ranking_snapshot(group_index, level_override, quality_override)?
            .compute_batch(stat)?;
        self.store_support_ranking(&batch);
        Ok(batch.into_result(stat))
    }
}
