//! The skill gem browser: the gem list, gem tooltips, the level of a chosen
//! gem, and the gem ranking.

#[cfg(test)]
pub(crate) mod tests;

use crate::WorkbenchError;
use pob_app::{
    CancelToken, GemOption, GemPick, GemRankStat, GemRankingResult, GemTooltip, GroupGemStates,
    MonsterLibrary, MonsterLibraryCatalog,
};

use pob_core::Game;
use serde::Deserialize;

use crate::Workbench;

/// Position of a gem in the active skill set.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct GemSocket {
    /// Socket group index.
    pub group_index: usize,
    /// Gem index within the socket group.
    pub gem_index: usize,
}

impl Workbench {
    /// Lists the gems of a game. The list is empty when no data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn list_gems(&self, game: Game) -> Result<Vec<GemOption>, WorkbenchError> {
        Ok(self.lock()?.list_gems(game))
    }

    /// Lists the monsters of a library and its per-gem-level base stat tables.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn list_monsters(
        &self,
        game: Game,
        library: MonsterLibrary,
    ) -> Result<MonsterLibraryCatalog, WorkbenchError> {
        Ok(self.lock()?.list_monsters(game, library))
    }

    /// Returns the hover tooltip data of a gem of `game` at gem `level` and `quality`.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn gem_tooltip(
        &self,
        game: Game,
        pick: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<GemTooltip, WorkbenchError> {
        self.lock()?
            .gem_tooltip(game, pick, level, quality)
            .map_err(WorkbenchError::from)
    }

    /// Returns the hover tooltip data of a gem of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn socketed_gem_tooltip(&self, socket: GemSocket) -> Result<GemTooltip, WorkbenchError> {
        self.lock()?
            .socketed_gem_tooltip(socket.group_index, socket.gem_index)
            .map_err(WorkbenchError::from)
    }

    /// Returns the cached gem ranking, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result. The calculation stops
    /// before the next candidate when `cancel` is cancelled.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` stops it.
    pub fn rank_gems(
        &self,
        group_index: usize,
        gem_index: usize,
        stat: GemRankStat,
        cancel: &CancelToken,
    ) -> Result<GemRankingResult, WorkbenchError> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state.cached_gem_ranking(group_index, gem_index, stat)? {
                return Ok(hit);
            }
            state.gem_ranking_snapshot(group_index, gem_index)?
        };
        let batch = snapshot.compute_batch(stat, cancel)?;
        self.lock()?.store_gem_ranking(&batch);
        Ok(batch.into_result(stat))
    }
}

impl Workbench {
    /// Returns the default level for the selected gem.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn chosen_gem_level(&self, gem_id: &str) -> Result<u32, WorkbenchError> {
        let app = self.lock()?;
        app.chosen_gem_level(gem_id).map_err(WorkbenchError::from)
    }

    /// Returns gem states and skill effects for a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn skill_group_gem_states(
        &self,
        group_index: usize,
    ) -> Result<GroupGemStates, WorkbenchError> {
        let app = self.lock()?;
        app.skill_group_gem_states(group_index)
            .map_err(WorkbenchError::from)
    }
}
