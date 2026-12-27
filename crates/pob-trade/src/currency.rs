//! The value of each currency in Divine Orbs, from the currency exchange of the last hour
//! (`TradeQuery:PullCXData`).

mod exchange;
mod price;

use std::collections::{BTreeMap, HashMap};

use pob_build::CancelToken;
use serde_json::Value;

use self::price::{CHAOS, DIVINE};
use crate::urls::Realm;
use crate::{TradeClient, TradeError};

pub use self::exchange::ExchangeHour;
pub use self::price::{CurrencyPrice, PriceCurrency};

/// The currency exchange API of the site.
const EXCHANGE_URL: &str = "https://web.poecdn.com/api/currency-exchange";
const HOUR: i64 = 60 * 60;

/// The start of the last full hour before `now`, in seconds since the Unix epoch.
const fn last_full_hour(now: i64) -> i64 {
    (now.div_euclid(HOUR) - 1) * HOUR
}

/// The address of the exchange data of `realm` for the hour that starts at `start`.
fn exchange_url(realm: Realm, start: i64) -> String {
    match realm {
        Realm::Pc => format!("{EXCHANGE_URL}/{start}"),
        realm => format!("{EXCHANGE_URL}/{}/{start}", realm.id()),
    }
}

/// The value in Divine Orbs of one item of each currency, by league and short trade ID.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurrencyRates {
    leagues: BTreeMap<String, BTreeMap<String, f64>>,
}

impl CurrencyRates {
    /// The value in Divine Orbs of `amount` items of `currency` in `league`
    /// (`ConvertCurrencyToDivs`), or `None` if the exchange has no rate for it.
    #[must_use]
    pub fn to_divines(&self, league: &str, currency: &str, amount: f64) -> Option<f64> {
        Some(amount * self.leagues.get(league)?.get(currency)?)
    }

    /// The rates of `league`, by short trade ID.
    #[must_use]
    pub fn league(&self, league: &str) -> Option<&BTreeMap<String, f64>> {
        self.leagues.get(league)
    }
}

/// One rate of a currency in a general currency, with the stock that the market has.
struct Rate<'a> {
    currency: &'a str,
    price: f64,
    stock: f64,
}

fn number(value: &Value, key: &str) -> Option<f64> {
    value.get(key)?.as_f64()
}

fn is_general(id: &str) -> bool {
    id == DIVINE || id == CHAOS
}

/// The league, the short ID, and the rate of one market of the exchange answer. A market that
/// is not priced in a general currency has no rate.
fn market_rate<'a>(
    entry: &'a Value,
    short_ids: &HashMap<&str, &'a str>,
) -> Option<(&'a str, &'a str, Rate<'a>)> {
    let league = entry.get("league").and_then(Value::as_str)?;
    let pair = entry.get("market_pair").and_then(Value::as_array)?;
    let (Some(from), Some(to)) = (pair.first()?.as_str(), pair.get(1)?.as_str()) else {
        return None;
    };
    // Price each currency in a Chaos Orb or a Divine Orb.
    let (from, to) = if is_general(from) && to != DIVINE {
        (to, from)
    } else {
        (from, to)
    };
    let (from_short, to_short) = (*short_ids.get(from)?, *short_ids.get(to)?);
    let ratios = entry.get("lowest_ratio")?;
    let (from_ratio, to_ratio) = (number(ratios, from)?, number(ratios, to)?);
    if !is_general(to) || from_ratio == 0.0 {
        return None;
    }
    let stock = entry
        .get("highest_stock")
        .and_then(|stock| number(stock, from))
        .unwrap_or(0.0);
    let rate = Rate {
        currency: to_short,
        price: to_ratio / from_ratio,
        stock,
    };
    Some((league, from_short, rate))
}

/// The value in Divine Orbs of each currency of one league, or `None` if it has none.
fn divine_values(rates: &BTreeMap<&str, Rate<'_>>) -> Option<BTreeMap<String, f64>> {
    let mut values: BTreeMap<String, f64> = rates
        .iter()
        .filter_map(|(&from, rate)| {
            let value = if rate.currency == "divine" {
                rate.price
            } else {
                rate.price * rates.get(rate.currency)?.price
            };
            Some((from.to_owned(), value))
        })
        .collect();
    if values.is_empty() {
        return None;
    }
    values.insert("divine".to_owned(), 1.0);
    Some(values)
}

/// The rates of the exchange answer `markets`. `short_ids` maps a base type to its short trade ID.
fn parse_rates(markets: &Value, short_ids: &HashMap<&str, &str>) -> CurrencyRates {
    let mut leagues: BTreeMap<&str, BTreeMap<&str, Rate<'_>>> = BTreeMap::new();
    let entries = markets.get("markets").and_then(Value::as_array);
    for entry in entries.into_iter().flatten() {
        let Some((league, from, rate)) = market_rate(entry, short_ids) else {
            continue;
        };
        // Keep the market with the most stock.
        let rates = leagues.entry(league).or_default();
        if rates
            .get(from)
            .is_none_or(|current| current.stock < rate.stock)
        {
            rates.insert(from, rate);
        }
    }
    let leagues = leagues
        .into_iter()
        .filter_map(|(league, rates)| Some((league.to_owned(), divine_values(&rates)?)))
        .collect();
    CurrencyRates { leagues }
}

/// Short trade IDs of base types: the static data of the trade site has the short ID of each
/// currency name.
fn short_ids<'a>(
    static_data: &'a Value,
    currency_names: &'a BTreeMap<String, String>,
) -> HashMap<&'a str, &'a str> {
    let by_name: HashMap<&str, &str> = currency_names
        .iter()
        .map(|(id, name)| (name.as_str(), id.as_str()))
        .collect();
    let entries = static_data
        .pointer("/result/0/entries")
        .and_then(Value::as_array);
    entries
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let short = entry
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| *id != "sep")?;
            let base = by_name.get(entry.get("text").and_then(Value::as_str)?)?;
            Some((*base, short))
        })
        .collect()
}

impl TradeClient {
    /// The currency rates of each league of `realm` in the last full hour.
    /// `currency_names` has the name of each currency base type of the game.
    ///
    /// # Errors
    ///
    /// Returns an error if a request fails or an answer is not the expected JSON.
    pub fn currency_rates(
        &self,
        realm: Realm,
        currency_names: &BTreeMap<String, String>,
        cancel: &CancelToken,
    ) -> Result<CurrencyRates, TradeError> {
        let static_data = self.get_json(self.api_url("data/static"), cancel)?;
        let markets = self.get_json(exchange_url(realm, last_full_hour(self.now())), cancel)?;
        Ok(parse_rates(
            &markets,
            &short_ids(&static_data, currency_names),
        ))
    }
}

#[cfg(test)]
mod exchange_tests;
#[cfg(test)]
mod tests;
