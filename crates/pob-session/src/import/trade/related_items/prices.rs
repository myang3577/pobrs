//! The prices of the items of a group.

use pob_build::CancelToken;
use pob_trade::{CurrencyPrice, TradeClient};

use super::{PriceSource, RelatedItem};
use crate::Sessions;
use crate::import::trade::ExchangeItem;
use crate::poe_ninja::prices::{ListedItem, PoeNinjaPrices};

/// Where the prices of a group come from.
#[derive(Clone, Copy)]
pub struct RelatedPriceSites<'a> {
    /// The trade client of the game, which has the prices of the currency exchange.
    pub exchange: &'a TradeClient,
    /// The prices of poe.ninja.
    pub ninja: &'a PoeNinjaPrices,
    /// The league.
    pub league: &'a str,
}

impl Sessions {
    /// Calls `found` with the index and the price of each of `items`. An item without a price gets
    /// `None`. The first error of a site ends the requests to it, so that a site that does not
    /// answer gets one request and not one for each item. The call blocks until the last price.
    pub fn related_prices(
        &self,
        sites: RelatedPriceSites<'_>,
        items: &[RelatedItem],
        cancel: &CancelToken,
        mut found: impl FnMut(usize, Option<CurrencyPrice>),
    ) {
        let RelatedPriceSites {
            exchange,
            ninja,
            league,
        } = sites;
        let mut exchange_answers = true;
        let mut ninja_answers = true;
        for (index, item) in items.iter().enumerate() {
            if cancel.is_canceled() {
                return;
            }
            let price = match item.source {
                PriceSource::Exchange if exchange_answers => {
                    let item = ExchangeItem {
                        name: item.name,
                        count: 1,
                    };
                    let price = self.exchange_price(exchange, league, item, cancel);
                    exchange_answers = price.is_ok();
                    price.ok().flatten().map(|price| price.one)
                }
                PriceSource::Ninja(kind) if ninja_answers => {
                    let listed = ListedItem {
                        kind,
                        name: item.name,
                        variant: item.variant,
                    };
                    let price = ninja.lowest_price(exchange.game(), league, &listed);
                    ninja_answers = price.is_ok();
                    price.ok().flatten()
                }
                _ => None,
            };
            found(index, price);
        }
    }
}
