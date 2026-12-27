//! The average prices of the currency exchange in the game, from the trades of one hour.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, PoisonError};

use pob_build::CancelToken;
use pob_core::Game;
use serde_json::Value;

use super::price::{CHAOS, CurrencyPrice, DIVINE, EXALTED, PriceCurrency};
use super::{HOUR, exchange_url, last_full_hour, number};
use crate::urls::Realm;
use crate::{TradeClient, TradeError};

/// The currencies whose markets give the price of an item. The first is the small currency.
const fn quote_currencies(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &[CHAOS, DIVINE],
        Game::Poe2 => &[EXALTED, DIVINE, CHAOS],
    }
}

/// The prices of the currency exchange in one hour, for each league.
#[derive(Debug, Clone, PartialEq)]
pub struct ExchangeHour {
    game: Game,
    start: i64,
    /// The value of each traded item in the small currency of the game, by league and base type
    /// ID in lower case.
    leagues: BTreeMap<String, HashMap<String, f64>>,
}

impl ExchangeHour {
    /// The start of the hour, in seconds since the Unix epoch.
    #[must_use]
    pub const fn start(&self) -> i64 {
        self.start
    }

    /// The price of `count` items of `base_type` in `league`. `None` when no trade of the hour
    /// gives the price. The case of the ID does not matter.
    #[must_use]
    pub fn price(&self, league: &str, base_type: &str, count: u32) -> Option<CurrencyPrice> {
        let values = self.leagues.get(league)?;
        let value = |id: &str| values.get(&id.to_ascii_lowercase()).copied();
        let small = value(base_type)? * f64::from(count);
        let divines = value(DIVINE).map(|divine| small / divine);
        // An orb has no price in itself.
        let is = |id: &str| base_type.eq_ignore_ascii_case(id);
        if is(PriceCurrency::small(self.game).base_type()) {
            CurrencyPrice::readable(self.game, None, divines)
        } else if is(DIVINE) {
            CurrencyPrice::readable(self.game, Some(small), None)
        } else {
            CurrencyPrice::readable(self.game, Some(small), divines)
        }
    }

    fn parse(game: Game, start: i64, answer: &Value) -> Option<Self> {
        let mut leagues: BTreeMap<&str, Vec<Market<'_>>> = BTreeMap::new();
        for entry in answer.get("markets")?.as_array()? {
            if let Some((league, market)) = Market::parse(entry) {
                leagues.entry(league).or_default().push(market);
            }
        }
        let leagues = leagues
            .into_iter()
            .map(|(league, markets)| (league.to_owned(), values(game, &markets)))
            .collect();
        Some(Self {
            game,
            start,
            leagues,
        })
    }
}

/// The trades between two items in one hour.
struct Market<'a> {
    items: [&'a str; 2],
    /// How many of each item changed hands.
    volumes: [f64; 2],
}

impl<'a> Market<'a> {
    /// The league and the market of an entry of the answer. `None` for a market without a trade.
    fn parse(entry: &'a Value) -> Option<(&'a str, Self)> {
        let league = entry.get("league")?.as_str()?;
        let pair = entry.get("market_pair")?.as_array()?;
        let items = [pair.first()?.as_str()?, pair.get(1)?.as_str()?];
        let traded = entry.get("volume_traded")?;
        let volumes = [number(traded, items[0])?, number(traded, items[1])?];
        let has_trade = volumes.iter().all(|volume| *volume > 0.0);
        has_trade.then_some((league, Self { items, volumes }))
    }

    /// The trades of the market from the view of each of its items.
    fn trades(&self) -> [Trades<'a>; 2] {
        [(0, 1), (1, 0)].map(|(item, quote)| Trades {
            item: self.items[item],
            count: self.volumes[item],
            quote: self.items[quote],
            paid: self.volumes[quote],
        })
    }
}

/// The trades of `count` of `item` for `paid` of `quote`.
struct Trades<'a> {
    item: &'a str,
    count: f64,
    quote: &'a str,
    paid: f64,
}

/// The value of each item of `markets` in the small currency of `game`, by base type ID in lower
/// case. It is the average of all trades for a quote currency, so a market with many trades counts
/// more than one with few.
fn values(game: Game, markets: &[Market<'_>]) -> HashMap<String, f64> {
    let quotes = quote_currencies(game);
    let small = PriceCurrency::small(game).base_type();
    let mut rates = HashMap::from([(small, 1.0)]);
    for trades in markets.iter().flat_map(Market::trades) {
        if trades.quote == small && quotes.contains(&trades.item) {
            rates.insert(trades.item, trades.paid / trades.count);
        }
    }
    let mut totals: HashMap<&str, (f64, f64)> = HashMap::new();
    for trades in markets.iter().flat_map(Market::trades) {
        if let Some(rate) = rates.get(trades.quote)
            && !rates.contains_key(trades.item)
        {
            let (value, count) = totals.entry(trades.item).or_default();
            *value += trades.paid * rate;
            *count += trades.count;
        }
    }
    let averages = totals
        .into_iter()
        .map(|(item, (value, count))| (item, value / count));
    rates
        .into_iter()
        .chain(averages)
        .map(|(item, value)| (item.to_ascii_lowercase(), value))
        .collect()
}

impl TradeClient {
    /// The prices of the currency exchange of the game in the last full hour. The client and its
    /// clones fetch an hour one time, and a second caller waits for the first. At the start of an
    /// hour, the site can have no trades of the last one yet. The answer is then the hour before.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails or the answer is not the expected JSON.
    pub fn exchange_hour(&self, cancel: &CancelToken) -> Result<Arc<ExchangeHour>, TradeError> {
        let mut kept = self.exchange.lock().unwrap_or_else(PoisonError::into_inner);
        let start = last_full_hour(self.now());
        if let Some(hour) = kept.as_ref().filter(|hour| hour.start == start) {
            return Ok(Arc::clone(hour));
        }
        let mut hour = self.fetch_hour(start, cancel)?;
        if hour.leagues.is_empty() {
            let before = start - HOUR;
            if let Some(hour) = kept.as_ref().filter(|hour| hour.start == before) {
                return Ok(Arc::clone(hour));
            }
            hour = self.fetch_hour(before, cancel)?;
        }
        let hour = Arc::new(hour);
        *kept = Some(Arc::clone(&hour));
        Ok(hour)
    }

    /// Requests the hour that starts at `start`.
    fn fetch_hour(&self, start: i64, cancel: &CancelToken) -> Result<ExchangeHour, TradeError> {
        let game = self.game();
        let answer = self.get_json(exchange_url(Realm::of_game(game)[0], start), cancel)?;
        ExchangeHour::parse(game, start, &answer).ok_or(TradeError::BadAnswer)
    }
}
