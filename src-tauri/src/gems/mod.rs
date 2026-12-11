//! Tauri commands for the skill gem browser: the gem list, gem tooltips, and the support gem
//! ranking.

#[cfg(test)]
pub(crate) mod tests;

use pob_app::{
    GemOption, GemPick, GemTooltip, MonsterLibrary, MonsterOption, SupportRankStat,
    SupportRankingResult,
};
use pob_core::Game;
use tauri::State;

use crate::{DesktopState, run_blocking};

impl DesktopState {
    /// Lists the gems of a game. The list is empty when no data is loaded.
    pub(crate) fn list_gems(&self, game: Game) -> Result<Vec<GemOption>, String> {
        Ok(self.lock()?.list_gems(game))
    }

    /// Lists the monsters of a library. The list is empty when no data is loaded.
    pub(crate) fn list_monsters(
        &self,
        game: Game,
        library: MonsterLibrary,
    ) -> Result<Vec<MonsterOption>, String> {
        Ok(self.lock()?.list_monsters(game, library))
    }

    /// Returns the hover tooltip data of a gem of `game` at gem `level` and `quality`.
    pub(crate) fn gem_tooltip(
        &self,
        game: Game,
        pick: &GemPick<'_>,
        level: u32,
        quality: u32,
    ) -> Result<GemTooltip, String> {
        self.lock()?
            .gem_tooltip(game, pick, level, quality)
            .map_err(|err| err.to_string())
    }

    /// Returns the cached support gem ranking, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result.
    pub(crate) fn rank_support_gems(
        &self,
        group_index: usize,
        stat: SupportRankStat,
        level: Option<u32>,
        quality: Option<u32>,
    ) -> Result<SupportRankingResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_support_ranking(group_index, stat, level, quality)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state
                .support_ranking_snapshot(group_index, level, quality)
                .map_err(|err| err.to_string())?
        };
        let batch = snapshot
            .compute_batch(stat)
            .map_err(|err| err.to_string())?;
        self.lock()?.store_support_ranking(&batch);
        Ok(batch.into_result(stat))
    }
}

#[tauri::command]
pub(crate) async fn list_gems(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<GemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_gems(game)).await
}

#[tauri::command]
pub(crate) async fn list_monsters(
    game: Game,
    library: MonsterLibrary,
    state: State<'_, DesktopState>,
) -> Result<Vec<MonsterOption>, String> {
    run_blocking(state, move |desktop| desktop.list_monsters(game, library)).await
}

#[tauri::command]
pub(crate) async fn get_gem_tooltip(
    game: Game,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    level: u32,
    quality: u32,
    state: State<'_, DesktopState>,
) -> Result<GemTooltip, String> {
    run_blocking(state, move |desktop| {
        let pick = GemPick {
            name: &name_spec,
            gem_id: gem_id.as_deref(),
            skill_id: skill_id.as_deref(),
        };
        desktop.gem_tooltip(game, &pick, level, quality)
    })
    .await
}

#[tauri::command]
pub(crate) async fn rank_support_gems(
    group_index: usize,
    stat: SupportRankStat,
    level: Option<u32>,
    quality: Option<u32>,
    state: State<'_, DesktopState>,
) -> Result<SupportRankingResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_support_gems(group_index, stat, level, quality)
    })
    .await
}
