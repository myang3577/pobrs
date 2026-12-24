//! The skill gem browser: the gem list, gem tooltips, the level of a chosen
//! gem, and the gem ranking.

#[cfg(test)]
pub(crate) mod tests;

use crate::SessionError;
use crate::edit::build_edits::{GroupRef, group_index, skill_group};
use pob_build::{
    BuildError, CancelToken, GemOption, GemPick, GemRankStat, GemRankingResult, GemTooltip,
    GroupGemStates, MonsterLibrary, MonsterLibraryCatalog, SupportGain,
};

use pob_core::Game;

use crate::BuildSession;

/// Position of a gem in the active skill set.
#[derive(Debug, Clone, Copy)]
pub struct GemSocket {
    /// Socket group index.
    pub group_index: usize,
    /// Gem index within the socket group.
    pub gem_index: usize,
}

impl BuildSession {
    /// Lists the gems of a game. The list is empty when no data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable.
    pub fn list_gems(&self, game: Game) -> Result<Vec<GemOption>, SessionError> {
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
    ) -> Result<MonsterLibraryCatalog, SessionError> {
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
    ) -> Result<GemTooltip, SessionError> {
        self.lock()?
            .gem_tooltip(game, pick, level, quality)
            .map_err(SessionError::from)
    }

    /// Returns the hover tooltip data of a gem of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn socketed_gem_tooltip(&self, socket: GemSocket) -> Result<GemTooltip, SessionError> {
        self.lock()?
            .socketed_gem_tooltip(socket.group_index, socket.gem_index)
            .map_err(SessionError::from)
    }

    /// Returns the cached gem ranking, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result. The calculation stops
    /// before the next candidate when `cancel` is canceled.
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
    ) -> Result<GemRankingResult, SessionError> {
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

    /// The damage that each support of a socket group adds to the skill of the group. The state
    /// lock is held only to copy the build. The calculation stops before the next support when
    /// `cancel` is canceled.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` stops it.
    pub fn support_gains(
        &self,
        group_index: usize,
        cancel: &CancelToken,
    ) -> Result<Vec<SupportGain>, SessionError> {
        let snapshot = self.lock()?.support_gain_snapshot(group_index)?;
        Ok(snapshot.compute(cancel)?)
    }

    /// Ranks the gems for a new gem slot after the last gem of the skill group `group`, as
    /// [`Self::rank_gems`] does.
    ///
    /// # Errors
    ///
    /// Returns an error if the group does not exist or has another label, the required build data
    /// is unavailable, the calculation fails, or `cancel` stops it.
    pub fn rank_added_gems(
        &self,
        group: &GroupRef,
        stat: GemRankStat,
        cancel: &CancelToken,
    ) -> Result<GemRankingResult, SessionError> {
        let (group_index, gem_count) = {
            let state = self.lock()?;
            let index = group_index(&state, group)?;
            let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
            let gems = skill_group(doc, index).map_or(0, |group| group.gems.len());
            (index, gems)
        };
        self.rank_gems(group_index, gem_count, stat, cancel)
    }
}

impl BuildSession {
    /// Returns the default level for the selected gem.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn chosen_gem_level(&self, gem_id: &str) -> Result<u32, SessionError> {
        let app = self.lock()?;
        app.chosen_gem_level(gem_id).map_err(SessionError::from)
    }

    /// Returns gem states and skill effects for a socket group.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn skill_group_gem_states(
        &self,
        group_index: usize,
    ) -> Result<GroupGemStates, SessionError> {
        let app = self.lock()?;
        app.skill_group_gem_states(group_index)
            .map_err(SessionError::from)
    }
}
