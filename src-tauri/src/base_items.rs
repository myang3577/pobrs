//! Tauri commands that list base items, unique items, and `PoE` 2 runes.

use pob_app::{BaseItemOption, ItemRankStat, RuneOption, UniqueItemOption, UniqueRankingResult};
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

    /// Ranks catalog uniques for `slot` outside the session lock.
    pub(crate) fn rank_uniques_for_slot(
        &self,
        slot: &str,
        stat: ItemRankStat,
        item_type: Option<&str>,
        query: Option<&str>,
    ) -> Result<UniqueRankingResult, String> {
        let snapshot = self
            .lock()?
            .unique_ranking_snapshot(slot, item_type, query)
            .map_err(|err| err.to_string())?;
        snapshot.compute(stat).map_err(|err| err.to_string())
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
pub(crate) async fn rank_uniques_for_slot(
    slot: String,
    stat: ItemRankStat,
    item_type: Option<String>,
    query: Option<String>,
    state: State<'_, DesktopState>,
) -> Result<UniqueRankingResult, String> {
    run_blocking(state, move |desktop| {
        desktop.rank_uniques_for_slot(&slot, stat, item_type.as_deref(), query.as_deref())
    })
    .await
}
