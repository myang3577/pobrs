use pob_workbench::Workbench;

use crate::run_blocking;
use pob_app::{
    CancelToken, GemOption, GemPick, GemRankStat, GemRankingResult, GemTooltip, GroupGemStates,
    MonsterLibrary, MonsterLibraryCatalog,
};
use pob_core::Game;
use pob_workbench::gems::GemSocket;
use serde::Deserialize;
use tauri::State;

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

#[tauri::command]
pub(crate) async fn list_gems(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<GemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_gems(game)).await
}

#[tauri::command]
pub(crate) async fn list_monsters(
    game: Game,
    library: MonsterLibrary,
    state: State<'_, Workbench>,
) -> Result<MonsterLibraryCatalog, String> {
    run_blocking(state, move |desktop| desktop.list_monsters(game, library)).await
}

#[tauri::command]
pub(crate) async fn get_gem_tooltip(
    request: GemTooltipRequest,
    state: State<'_, Workbench>,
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
    state: State<'_, Workbench>,
) -> Result<u32, String> {
    run_blocking(state, move |desktop| desktop.chosen_gem_level(&gem_id)).await
}

#[tauri::command]
pub(crate) async fn get_skill_group_gem_states(
    group_index: usize,
    state: State<'_, Workbench>,
) -> Result<GroupGemStates, String> {
    run_blocking(state, move |desktop| {
        desktop.skill_group_gem_states(group_index)
    })
    .await
}

#[tauri::command]
pub(crate) async fn rank_gems(
    group_index: usize,
    gem_index: usize,
    stat: GemRankStat,
    state: State<'_, Workbench>,
) -> Result<GemRankingResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_gems(group_index, gem_index, stat, &CancelToken::new())
    })
    .await
}
