//! The price of an item on the currency exchange in the game.

use pob_build::CancelToken;
use pob_trade::{CurrencyPrice, TradeClient, TradeError};

use crate::{SessionError, Sessions};

/// A stack of items that the currency exchange can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExchangeItem<'a> {
    /// The name of the item, for example `Divine Orb` or `Uncut Skill Gem (Level 19)`.
    pub name: &'a str,
    /// Number of items in the stack.
    pub count: u32,
}

/// The average price of an item in one hour of the currency exchange.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExchangePrice {
    /// The price of one item.
    pub one: CurrencyPrice,
    /// The price of the stack. A large stack can be in another currency than one item.
    pub stack: CurrencyPrice,
}

/// Why the currency exchange gave no answer about an item.
#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    /// The names of the items did not load.
    #[error(transparent)]
    Names(#[from] SessionError),
    /// The prices did not load.
    #[error(transparent)]
    Prices(#[from] TradeError),
}

impl Sessions {
    /// The price of `item` in `league` in the last full hour of the currency exchange. `client` is
    /// the trade client of the game, which keeps the prices of the hour. `None` when the exchange
    /// does not have the item, or had no trade of it. The call blocks until the answer comes.
    ///
    /// # Errors
    ///
    /// Returns an error if the trade data of the game or the prices of the exchange do not load.
    pub fn exchange_price(
        &self,
        client: &TradeClient,
        league: &str,
        item: ExchangeItem<'_>,
        cancel: &CancelToken,
    ) -> Result<Option<ExchangePrice>, ExchangeError> {
        let game = client.game();
        let loaded = self.game_data();
        let trade = loaded.trade(game, self.assets().data_dir(game).as_deref())?;
        // Two items can have the same name.
        let base_types: Vec<&str> = trade
            .currency_names
            .iter()
            .filter(|(_, name)| *name == item.name)
            .map(|(id, _)| id.as_str())
            .collect();
        if base_types.is_empty() {
            return Ok(None);
        }
        let hour = client.exchange_hour(cancel)?;
        Ok(base_types.iter().find_map(|base_type| {
            Some(ExchangePrice {
                one: hour.price(league, base_type, 1)?,
                stack: hour.price(league, base_type, item.count)?,
            })
        }))
    }
}
