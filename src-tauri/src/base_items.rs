//! Tauri commands that list base items, unique items, and `PoE` 2 runes.

use pob_app::{BaseItemOption, RuneOption, UniqueItemOption};
use pob_core::Game;
use tauri::State;

use crate::{DesktopState, run_blocking};

impl DesktopState {
    /// Lists the visible base items of a game. The list is empty when no data is loaded.
    pub(crate) fn list_base_items(&self, game: Game) -> Result<Vec<BaseItemOption>, String> {
        Ok(self.lock()?.list_base_items(game))
    }

    /// Lists the unique items of a game. The list is empty when no data is loaded.
    pub(crate) fn list_uniques(&self, game: Game) -> Result<Vec<UniqueItemOption>, String> {
        Ok(self.lock()?.list_uniques(game))
    }

    /// Lists the `PoE` 2 runes and soul cores. Empty for `PoE` 1 or when no data is loaded.
    pub(crate) fn list_runes(&self, game: Game) -> Result<Vec<RuneOption>, String> {
        Ok(self.lock()?.list_runes(game))
    }
}

#[tauri::command]
pub(crate) async fn list_base_items(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<BaseItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_base_items(game)).await
}

#[tauri::command]
pub(crate) async fn list_uniques(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<UniqueItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_uniques(game)).await
}

#[tauri::command]
pub(crate) async fn list_runes(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<RuneOption>, String> {
    run_blocking(state, move |desktop| desktop.list_runes(game)).await
}
