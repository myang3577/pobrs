use pob_workbench::Workbench;

use crate::run_blocking;
use pob_app::check_custom_mod_lines as check_lines;
use pob_app::{ConfigSectionView, ModBrowserEntry};
use pob_core::Game;
use tauri::State;

#[tauri::command]
pub(crate) async fn list_config_options(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<ConfigSectionView>, String> {
    run_blocking(state, move |desktop| desktop.list_config_options(game)).await
}

#[tauri::command]
pub(crate) async fn list_mod_browser_entries(
    game: Game,
    state: State<'_, Workbench>,
) -> Result<Vec<ModBrowserEntry>, String> {
    run_blocking(state, move |desktop| desktop.list_mod_browser_entries(game)).await
}

#[tauri::command]
pub(crate) async fn check_custom_mod_lines(
    game: Game,
    lines: Vec<String>,
) -> Result<Vec<bool>, String> {
    tauri::async_runtime::spawn_blocking(move || check_lines(game, &lines))
        .await
        .map_err(|err| format!("background task failed: {err}"))
}
