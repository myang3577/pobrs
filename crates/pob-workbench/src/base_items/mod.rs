//! List base items, unique items, and `PoE` 2 runes.

use crate::WorkbenchError;

use pob_app::{BaseItemOption, CancelToken, RareItemOption, RuneOption, UniqueItemOption};
use pob_core::Game;

use crate::Workbench;

impl Workbench {
    /// Lists the visible base items of a game. The list is empty when no data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_base_items(&self, game: Game) -> Result<Vec<BaseItemOption>, WorkbenchError> {
        Ok(self.lock()?.list_base_items(game))
    }

    /// Lists the unique items of a game. The list is empty when no data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_uniques(&self, game: Game) -> Result<Vec<UniqueItemOption>, WorkbenchError> {
        Ok(self.lock()?.list_uniques(game))
    }

    /// Lists the `PoE` 2 runes and soul cores. Empty for `PoE` 1 or when no data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_runes(&self, game: Game) -> Result<Vec<RuneOption>, WorkbenchError> {
        Ok(self.lock()?.list_runes(game))
    }

    /// Lists the rare item templates for a game.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_rares(&self, game: Game) -> Result<Vec<RareItemOption>, WorkbenchError> {
        Ok(self.lock()?.list_rares(game))
    }

    /// Lists the Viscera item templates for a game.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_viscera(&self, game: Game) -> Result<Vec<RareItemOption>, WorkbenchError> {
        Ok(self.lock()?.list_viscera(game))
    }

    /// The best change of `stat` for each item of `texts`, outside the session lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable, the calculation fails, or
    /// `cancel` is cancelled.
    pub fn rank_items(
        &self,
        stat: &str,
        texts: Vec<String>,
        slot: Option<&str>,
        cancel: &CancelToken,
    ) -> Result<Vec<Option<f64>>, WorkbenchError> {
        let snapshot = self.lock()?.item_ranking_snapshot(stat, texts, slot)?;
        snapshot.compute(cancel).map_err(WorkbenchError::from)
    }
}

#[cfg(test)]
mod tests;
