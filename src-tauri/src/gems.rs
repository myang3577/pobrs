//! Tauri command that lists gems for the skill gem browser.

use pob_app::GemOption;
use pob_core::Game;
use tauri::State;

use crate::{DesktopState, run_blocking};

impl DesktopState {
    /// Lists the gems of a game. The list is empty when no data is loaded.
    pub(crate) fn list_gems(&self, game: Game) -> Result<Vec<GemOption>, String> {
        Ok(self.lock()?.list_gems(game))
    }
}

#[tauri::command]
pub(crate) async fn list_gems(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<GemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_gems(game)).await
}
