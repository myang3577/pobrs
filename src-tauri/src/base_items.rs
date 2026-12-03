//! Tauri command that lists base items for the item creator.

use pob_app::BaseItemOption;
use pob_core::Game;
use tauri::State;

use crate::{DesktopState, run_blocking};

impl DesktopState {
    /// Lists the visible base items of a game. The list is empty when no data is loaded.
    pub(crate) fn list_base_items(&self, game: Game) -> Result<Vec<BaseItemOption>, String> {
        Ok(self.lock()?.list_base_items(game))
    }
}

#[tauri::command]
pub(crate) async fn list_base_items(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<BaseItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_base_items(game)).await
}
