//! Tauri commands that list base items, unique items, and `PoE` 2 runes.

use pob_app::{BaseItemOption, RareItemOption, RuneOption, UniqueItemOption};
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

    pub(crate) fn list_rares(&self, game: Game) -> Result<Vec<RareItemOption>, String> {
        Ok(self.lock()?.list_rares(game))
    }

    pub(crate) fn list_viscera(&self, game: Game) -> Result<Vec<RareItemOption>, String> {
        Ok(self.lock()?.list_viscera(game))
    }

    /// The best change of `stat` for each item of `texts`, outside the session lock.
    pub(crate) fn rank_items(
        &self,
        stat: &str,
        texts: Vec<String>,
        slot: Option<&str>,
    ) -> Result<Vec<Option<f64>>, String> {
        let snapshot = self
            .lock()?
            .item_ranking_snapshot(stat, texts, slot)
            .map_err(|err| err.to_string())?;
        snapshot.compute().map_err(|err| err.to_string())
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

#[tauri::command]
pub(crate) async fn list_rares(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<RareItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_rares(game)).await
}

#[tauri::command]
pub(crate) async fn list_viscera(
    game: Game,
    state: State<'_, DesktopState>,
) -> Result<Vec<RareItemOption>, String> {
    run_blocking(state, move |desktop| desktop.list_viscera(game)).await
}

#[tauri::command]
pub(crate) async fn rank_items(
    stat: String,
    texts: Vec<String>,
    slot: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<Vec<Option<f64>>, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_items(&stat, texts, slot.as_deref())
    })
    .await
}

#[cfg(test)]
mod tests;
