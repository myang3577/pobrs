//! Tauri commands for the skill gem browser: the gem list, gem tooltips, the level of a chosen
//! gem, and the gem ranking.

#[cfg(test)]
pub(crate) mod tests;

use pob_app::{
    GemOption, GemPick, GemRankStat, GemRankingResult, GemTooltip, GroupGemStates, MonsterLibrary,
    MonsterLibraryCatalog,
};
use pob_core::Game;
use serde::Deserialize;
use tauri::State;

use crate::{DesktopState, run_blocking};

/// Position of a gem in the active skill set.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct GemSocket {
    group_index: usize,
    gem_index: usize,
}

/// The gem to show in a tooltip.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GemTooltipRequest {
    game: Game,
    name_spec: String,
    gem_id: Option<String>,
    skill_id: Option<String>,
    level: u32,
    quality: u32,
    /// The gem in the active build, for its bonuses.
    socket: Option<GemSocket>,
}

impl DesktopState {
    /// Lists the gems of a game. The list is empty when no data is loaded.
    pub(crate) fn list_gems(&self, game: Game) -> Result<Vec<GemOption>, String> {
        Ok(self.lock()?.list_gems(game))
    }

    /// Lists the monsters of a library and its per-gem-level base stat tables.
    pub(crate) fn list_monsters(
        &self,
        game: Game,
        library: MonsterLibrary,
    ) -> Result<MonsterLibraryCatalog, String> {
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

    /// Returns the hover tooltip data of a gem of the active build.
    pub(crate) fn socketed_gem_tooltip(&self, socket: GemSocket) -> Result<GemTooltip, String> {
        self.lock()?
            .socketed_gem_tooltip(socket.group_index, socket.gem_index)
            .map_err(|err| err.to_string())
    }

    /// Returns the cached gem ranking, or computes and caches it. The state lock is held
    /// only to read the cache, copy the build, and store the result.
    pub(crate) fn rank_gems(
        &self,
        group_index: usize,
        gem_index: usize,
        stat: GemRankStat,
    ) -> Result<GemRankingResult, String> {
        let snapshot = {
            let mut state = self.lock()?;
            if let Some(hit) = state
                .cached_gem_ranking(group_index, gem_index, stat)
                .map_err(|err| err.to_string())?
            {
                return Ok(hit);
            }
            state
                .gem_ranking_snapshot(group_index, gem_index)
                .map_err(|err| err.to_string())?
        };
        let batch = snapshot
            .compute_batch(stat)
            .map_err(|err| err.to_string())?;
        self.lock()?.store_gem_ranking(&batch);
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
) -> Result<MonsterLibraryCatalog, String> {
    run_blocking(state, move |desktop| desktop.list_monsters(game, library)).await
}

#[tauri::command]
pub(crate) async fn get_gem_tooltip(
    request: GemTooltipRequest,
    state: State<'_, DesktopState>,
) -> Result<GemTooltip, String> {
    run_blocking(state, move |desktop| {
        if let Some(socket) = request.socket {
            return desktop.socketed_gem_tooltip(socket);
        }
        let pick = GemPick {
            name: &request.name_spec,
            gem_id: request.gem_id.as_deref(),
            skill_id: request.skill_id.as_deref(),
        };
        desktop.gem_tooltip(request.game, &pick, request.level, request.quality)
    })
    .await
}

#[tauri::command]
pub(crate) async fn get_chosen_gem_level(
    gem_id: String,
    state: State<'_, DesktopState>,
) -> Result<u32, String> {
    run_blocking(state, move |desktop| {
        let app = desktop.lock()?;
        app.chosen_gem_level(&gem_id).map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn get_skill_group_gem_states(
    group_index: usize,
    state: State<'_, DesktopState>,
) -> Result<GroupGemStates, String> {
    run_blocking(state, move |desktop| {
        let app = desktop.lock()?;
        app.skill_group_gem_states(group_index)
            .map_err(|err| err.to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn rank_gems(
    group_index: usize,
    gem_index: usize,
    stat: GemRankStat,
    state: State<'_, DesktopState>,
) -> Result<GemRankingResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_gems(group_index, gem_index, stat)
    })
    .await
}
