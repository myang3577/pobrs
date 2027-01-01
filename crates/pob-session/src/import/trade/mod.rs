//! The trade search of the active build: weighted searches, listing ratings, items from
//! listings, the searches of similar items (`TradeQuery.lua`, `CompareBuySimilar.lua`), and the
//! prices of the currency exchange.
//!
//! The calculations run outside the session lock. The requests to the trade site are in
//! `pob_trade`; [`TradeHttps`] sends them.

mod exchange;
#[cfg(test)]
mod exchange_tests;
pub(crate) mod matching;
pub mod price_check;
pub mod related_items;
mod similar;
#[cfg(test)]
mod tests;
mod transport;

use std::sync::Arc;

use pob_build::CancelToken;
use pob_build::trade::{
    TradeData, TradeListingRating, TradeQuery, TradeQueryOptions, TradeResultMods, TradeStatWeight,
    TradeTarget,
};
use pob_core::Game;

pub use self::exchange::{ExchangeError, ExchangeItem, ExchangePrice};
pub use self::similar::{
    SimilarChoices, SimilarDefence, SimilarItem, SimilarKind, SimilarMod, SimilarRange,
};
pub use self::transport::TradeHttps;
use crate::{BuildSession, BuildView, SessionError};

impl BuildSession {
    /// The trade search data of `game`. It loads from the game data directory on first use.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded or its trade data cannot be read.
    pub fn trade_data(&self, game: Game) -> Result<Arc<TradeData>, SessionError> {
        self.game_data
            .trade(game, self.assets.data_dir(game).as_deref())
    }

    /// The weighted search for `target` with `options`, outside the session lock.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the trade data cannot be read, or the search
    /// cannot be made (see `TradeQuerySnapshot::compute`).
    pub fn trade_query(
        &self,
        target: TradeTarget,
        options: TradeQueryOptions,
        cancel: &CancelToken,
    ) -> Result<TradeQuery, SessionError> {
        let trade = self.trade_data(self.lock()?.active_game())?;
        let snapshot = self.lock()?.trade_query_snapshot(trade, target, options)?;
        snapshot.compute(cancel).map_err(SessionError::from)
    }

    /// Rates the items `texts` of the listings of a search for `target`, outside the session
    /// lock. A listing that does not fit has no rating.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or the calculation of the build fails.
    pub fn rate_trade_listings(
        &self,
        target: TradeTarget,
        weights: Vec<TradeStatWeight>,
        result_mods: TradeResultMods,
        texts: Vec<String>,
        cancel: &CancelToken,
    ) -> Result<Vec<Option<TradeListingRating>>, SessionError> {
        let snapshot = self
            .lock()?
            .trade_listing_snapshot(target, weights, result_mods, texts)?;
        snapshot.compute(cancel).map_err(SessionError::from)
    }

    /// Adds the item of a listing of a search for `target` to the build and equips it, as one
    /// edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_trade_item(
        &self,
        raw_text: &str,
        target: &TradeTarget,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.add_trade_item(raw_text, target))
    }

    /// The search of items like `raw_text` in `slot`, or in the slot of its base (Buy Similar).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, its game data is not loaded, or the trade data
    /// cannot be read.
    pub fn similar_item(
        &self,
        raw_text: &str,
        slot: Option<&str>,
    ) -> Result<SimilarItem, SessionError> {
        let (game, card, category, uniques) = {
            let state = self.lock()?;
            let game = state.active_game();
            let card = state.item_card(raw_text)?;
            let category = state.trade_item_category(raw_text, slot);
            let uniques: Vec<String> = state.game_data(game).map_or_else(Vec::new, |data| {
                data.data
                    .uniques
                    .iter()
                    .map(|unique| unique.name.clone())
                    .collect()
            });
            (game, card, category, uniques)
        };
        let index = self
            .game_data
            .trade_stats(game, self.assets.data_dir(game).as_deref())?;
        Ok(SimilarItem::new(
            game, raw_text, &card, category, &uniques, &index,
        ))
    }
}
