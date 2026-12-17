use pob_workbench::Workbench;

use crate::run_blocking;
use pob_app::{BaseItemOption, CancelToken, RareItemOption, RuneOption, UniqueItemOption};
use pob_core::Game;
use tauri::State;

#[tauri::command]
pub(crate) async fn list_base_items(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<BaseItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_base_items(game)).await
}

#[tauri::command]
pub(crate) async fn list_uniques(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<UniqueItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_uniques(game)).await
}

#[tauri::command]
pub(crate) async fn list_runes(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<RuneOption>, String> {
    run_blocking(state, move |desktop| desktop.list_runes(game)).await
}

#[tauri::command]
pub(crate) async fn list_rares(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<RareItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_rares(game)).await
}

#[tauri::command]
pub(crate) async fn list_viscera(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<RareItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_viscera(game)).await
}

#[tauri::command]
pub(crate) async fn rank_items(
    stat: String,
    texts: Vec<String>,
    slot: Option<String>,
    state: State<'_, Workbench>,
) -> Result<Vec<Option<f64>>, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_items(&stat, texts, slot.as_deref(), &CancelToken::new())
    })
    .await
}
