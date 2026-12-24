//! The prices page: what currency and base items cost in one league.
//!
//! A price that the user sets wins over the one of the currency exchange. An item without a price
//! has an unknown cost, never a cost of 0.

#[cfg(test)]
mod tests;
mod used;

use std::collections::{BTreeMap, BTreeSet};

use pob_build::CancelToken;
use pob_craft::method::Cost;
use pob_craft::plan::Prices;
use pob_trade::{Realm, TradeClient, TradeError};
use serde::{Deserialize, Serialize};

use super::bench::DIVINE_ORB;
use super::{CraftingGame, text};
pub use used::items_for;

/// `BaseItemTypes.Id` of the Chaos Orb of both games.
const CHAOS_ORB: &str = "Metadata/Items/Currency/CurrencyRerollRare";

/// The orb that prices count in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceUnit {
    /// Divine Orbs.
    #[default]
    Divine,
    /// Chaos Orbs.
    Chaos,
}

impl PriceUnit {
    /// Both units.
    pub const ALL: [Self; 2] = [Self::Divine, Self::Chaos];

    /// The name of the orb.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Divine => "Divine Orb",
            Self::Chaos => "Chaos Orb",
        }
    }

    /// `BaseItemTypes.Id` of the orb, for its art.
    #[must_use]
    pub const fn base_id(self) -> &'static str {
        match self {
            Self::Divine => DIVINE_ORB,
            Self::Chaos => CHAOS_ORB,
        }
    }

    /// `amount` with the name of the orb: `2.5 Divine Orbs`. An unknown amount is `Unknown`.
    #[must_use]
    pub fn text(self, amount: Option<f64>) -> String {
        amount.map_or_else(
            || "Unknown".to_owned(),
            |amount| {
                let number = text::number(amount);
                let plural = if number == "1" { "" } else { "s" };
                format!("{number} {}{plural}", self.name())
            },
        )
    }
}

/// A price that the user set.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UserPrice {
    /// Number of orbs.
    pub amount: f64,
    /// The orb.
    pub unit: PriceUnit,
}

/// Where a price comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceSource {
    /// The user set it.
    User,
    /// The currency exchange of the trade site.
    Exchange,
    /// It is the orb that prices count in.
    Unit,
}

/// The price of an item for the list of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceRow {
    /// `BaseItemTypes.Id`.
    pub base_id: String,
    /// Item name.
    pub name: String,
    /// The price in the unit of the table, and where it comes from. `None` when it is unknown.
    pub price: Option<(f64, PriceSource)>,
    /// The text of the price.
    pub text: String,
}

/// The price of several items.
#[derive(Debug, Clone, PartialEq)]
pub struct Total {
    /// The sum in the unit of the table, or `None` when a price is missing.
    pub amount: Option<f64>,
    /// `BaseItemTypes.Id` of the items without a price.
    pub missing: BTreeSet<String>,
}

/// The prices of one league.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PriceTable {
    /// The unit that the table gives prices in.
    pub unit: PriceUnit,
    user: BTreeMap<String, UserPrice>,
    /// Prices of the currency exchange in Divine Orbs.
    exchange: BTreeMap<String, f64>,
}

const fn is_price(amount: f64) -> bool {
    amount.is_finite() && amount >= 0.0
}

impl PriceTable {
    /// The price that the user set for an item.
    #[must_use]
    pub fn user_price(&self, base_id: &str) -> Option<UserPrice> {
        self.user.get(base_id).copied()
    }

    /// Sets the price of an item, or removes it so that the exchange price counts again. `false`
    /// when the amount is not a price.
    pub fn set_user_price(&mut self, base_id: &str, price: Option<UserPrice>) -> bool {
        match price {
            Some(price) if is_price(price.amount) => {
                self.user.insert(base_id.to_owned(), price);
                true
            }
            Some(_) => false,
            None => {
                self.user.remove(base_id);
                true
            }
        }
    }

    /// Replaces the prices of the currency exchange ([`fetch_exchange_prices`]).
    pub fn set_exchange_prices(&mut self, prices: BTreeMap<String, f64>) {
        self.exchange = prices;
        self.exchange.retain(|_, amount| is_price(*amount));
    }

    /// The price of an item in the unit of the table.
    #[must_use]
    pub fn price(&self, base_id: &str) -> Option<(f64, PriceSource)> {
        if base_id == self.unit.base_id() {
            return Some((1.0, PriceSource::Unit));
        }
        if let Some(own) = self.user.get(base_id) {
            let amount = self.convert(own.amount, own.unit)?;
            return Some((amount, PriceSource::User));
        }
        // The rate between the orbs can come from the price of either.
        let divines = if base_id == CHAOS_ORB {
            self.chaos_in_divines()?
        } else if base_id == DIVINE_ORB {
            1.0
        } else {
            *self.exchange.get(base_id)?
        };
        let amount = self.convert(divines, PriceUnit::Divine)?;
        Some((amount, PriceSource::Exchange))
    }

    /// The value of a Chaos Orb in Divine Orbs.
    fn chaos_in_divines(&self) -> Option<f64> {
        let user = |base_id: &str, unit| {
            let price = self.user.get(base_id).filter(|price| price.unit == unit);
            price.map(|price| price.amount)
        };
        user(CHAOS_ORB, PriceUnit::Divine)
            .or_else(|| user(DIVINE_ORB, PriceUnit::Chaos).map(|chaos| 1.0 / chaos))
            .or_else(|| self.exchange.get(CHAOS_ORB).copied())
            .filter(|rate| rate.is_finite() && *rate > 0.0)
    }

    fn convert(&self, amount: f64, from: PriceUnit) -> Option<f64> {
        match (from, self.unit) {
            (PriceUnit::Divine, PriceUnit::Chaos) => Some(amount / self.chaos_in_divines()?),
            (PriceUnit::Chaos, PriceUnit::Divine) => Some(amount * self.chaos_in_divines()?),
            _ => Some(amount),
        }
    }

    /// Every known price in the unit of the table, for the engine.
    #[must_use]
    pub fn prices(&self) -> Prices {
        let known = self.user.keys().chain(self.exchange.keys());
        let orbs = PriceUnit::ALL.map(|unit| unit.base_id().to_owned());
        Prices(
            known
                .chain(&orbs)
                .filter_map(|base_id| Some((base_id.clone(), self.price(base_id)?.0)))
                .collect(),
        )
    }

    /// The price of all items of `cost`.
    #[must_use]
    pub fn total(&self, cost: &[Cost]) -> Total {
        let mut total = Total {
            amount: Some(0.0),
            missing: BTreeSet::new(),
        };
        for line in cost {
            let price = self.price(&line.base_id);
            if price.is_none() {
                total.missing.insert(line.base_id.clone());
            }
            total.amount = total
                .amount
                .zip(price)
                .map(|(sum, (price, _))| sum + price * f64::from(line.count));
        }
        total
    }

    /// The items `only` ([`items_for`]) by name, with the words of `search` in their names. `None`
    /// has the items that methods use and the other items with a price of the user.
    #[must_use]
    pub fn rows(
        &self,
        game: &CraftingGame,
        search: &str,
        only: Option<&BTreeSet<String>>,
    ) -> Vec<PriceRow> {
        let ids: BTreeSet<&String> = only.map_or_else(
            || game.item_names().keys().chain(self.user.keys()).collect(),
            |only| only.iter().collect(),
        );
        let mut rows: Vec<PriceRow> = ids
            .into_iter()
            .map(|base_id| (base_id, game.item_name(base_id)))
            .filter(|(_, name)| text::has_words(name, search))
            .map(|(base_id, name)| {
                let price = self.price(base_id);
                PriceRow {
                    base_id: base_id.clone(),
                    name: name.to_owned(),
                    price,
                    text: self.unit.text(price.map(|(amount, _)| amount)),
                }
            })
            .collect();
        rows.sort_by(|a, b| (&a.name, &a.base_id).cmp(&(&b.name, &b.base_id)));
        rows
    }
}

/// Reads the prices of `league` in Divine Orbs from the currency exchange, by `BaseItemTypes.Id`.
/// It waits for the trade site, so call it on a background thread, and only when the user asks
/// for it. The result is for [`PriceTable::set_exchange_prices`].
///
/// # Errors
///
/// Returns an error if a request fails.
pub fn fetch_exchange_prices(
    client: &TradeClient,
    game: &CraftingGame,
    realm: Realm,
    league: &str,
    cancel: &CancelToken,
) -> Result<BTreeMap<String, f64>, TradeError> {
    let rates = client.currency_rates(realm, game.item_names(), cancel)?;
    Ok(rates.by_base_type(league))
}
