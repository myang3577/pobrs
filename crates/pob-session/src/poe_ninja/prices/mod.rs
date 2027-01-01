//! The price of an item on poe.ninja: one price, its change in 7 days, and the page of the item.
//! Only the documented economy endpoints are used, and a request holds nothing about the user.
//!
//! The rules of poe.ninja ask for few requests. So a file loads only when a price needs it,
//! one request runs at a time, a file stays on the disk and is used without a request while it is
//! new, and an error stops all requests for some time.

mod cache;
mod item;
mod overview;
mod source;
mod unique;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use pob_core::Game;
use pob_trade::{CurrencyPrice, TradeClock};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub use self::item::{ListedItem, NinjaItem};
pub use self::source::{NinjaAnswer, PoeNinjaSource};
pub use self::unique::DataUnique;
pub(crate) use self::unique::unique_kind;

use self::cache::{FileCache, Kept};
use self::item::PriceFile;
use self::overview::{League, Line, parse_leagues, parse_lines};
use crate::import::TransferError;

/// Seconds without a request after an error of poe.ninja.
const RETRY_WAIT: i64 = 30 * 60;

/// Seconds that a file is used without a request. poe.ninja makes new prices about every 15
/// minutes for `PoE` 1 and every hour for `PoE` 2.
const fn max_age(game: Game) -> i64 {
    match game {
        Game::Poe1 => 30 * 60,
        Game::Poe2 => 60 * 60,
    }
}

/// The price of an item on poe.ninja.
#[derive(Debug, Clone, PartialEq)]
pub struct NinjaPrice {
    /// The price of one item.
    pub price: CurrencyPrice,
    /// The change of the price on each of the last 7 days since the first of them, in percent. A
    /// day without a price is `None`. Empty when poe.ninja has no earlier price.
    pub trend: Vec<Option<f64>>,
    /// The address of the page of the item.
    pub page: String,
}

impl NinjaPrice {
    /// The change of the price in the last 7 days, in percent. `None` when poe.ninja has no earlier
    /// price.
    #[must_use]
    pub fn change(&self) -> Option<f64> {
        self.trend.iter().rev().find_map(|change| *change)
    }
}

/// Why poe.ninja gave no answer about an item.
#[derive(Debug, thiserror::Error)]
pub enum NinjaPriceError {
    /// The request failed.
    #[error("couldn't load prices from poe.ninja: {0}")]
    Transfer(#[from] TransferError),
    /// The answer is not the JSON that the request expects.
    #[error("couldn't parse the prices from poe.ninja: {0}")]
    Format(#[from] serde_json::Error),
    /// An earlier request failed, and the app does not ask poe.ninja again yet.
    #[error("poe.ninja didn't answer an earlier request")]
    Paused,
}

/// Gets the prices of poe.ninja and keeps them on the disk.
pub struct PoeNinjaPrices {
    source: Arc<dyn PoeNinjaSource>,
    clock: Arc<dyn TradeClock>,
    dir: PathBuf,
    /// The lock is held during a request, so that only one runs at a time.
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// No request before this time.
    retry_at: i64,
    leagues: FileCache<Vec<League>>,
    lines: FileCache<Vec<Line>>,
}

/// One file of poe.ninja.
struct Download<T> {
    url: String,
    path: PathBuf,
    parse: fn(Game, &str) -> Result<T, serde_json::Error>,
}

/// The prices of one type of items in a league.
struct LeagueLines {
    /// The league as poe.ninja names it.
    league: League,
    lines: Arc<Vec<Line>>,
}

impl PoeNinjaPrices {
    /// The prices that `source` gets. They are kept in the folder `poe-ninja` of `app_data_dir`,
    /// the folder of the app for data that it can get again.
    #[must_use]
    pub fn new(
        source: Arc<dyn PoeNinjaSource>,
        clock: Arc<dyn TradeClock>,
        app_data_dir: &Path,
    ) -> Self {
        Self {
            source,
            clock,
            dir: app_data_dir.join("poe-ninja"),
            state: Mutex::default(),
        }
    }

    /// The price of `item` in `league`, a league name of the trade site. `None` when poe.ninja has
    /// no price of exactly this item. The call blocks until the answer comes.
    ///
    /// # Errors
    ///
    /// Returns an error if a request fails now or failed in the last 30 minutes.
    pub fn price(
        &self,
        game: Game,
        league: &str,
        item: &NinjaItem<'_>,
    ) -> Result<Option<NinjaPrice>, NinjaPriceError> {
        let Some(file) = item.file(game) else {
            return Ok(None);
        };
        let Some(LeagueLines { league, lines }) = self.lines(game, league, file.kind)? else {
            return Ok(None);
        };
        let mut found = lines.iter().filter(|line| item.matches(line));
        // Two lines with an unknown difference can have very different prices.
        let (Some(line), None) = (found.next(), found.next()) else {
            return Ok(None);
        };
        if item.has_unknown_variant() && line.variant.is_some() {
            return Ok(None);
        }
        let price = CurrencyPrice::readable(game, line.small, line.divines);
        Ok(price.map(|price| NinjaPrice {
            price,
            trend: line.trend.clone(),
            page: page(game, &league, file, line),
        }))
    }

    /// The lowest price in `league` of the items that `listed` can be. `None` when poe.ninja has no
    /// price of them. The call blocks until the answer comes.
    ///
    /// # Errors
    ///
    /// Returns an error if a request fails now or failed in the last 30 minutes.
    pub fn lowest_price(
        &self,
        game: Game,
        league: &str,
        listed: &ListedItem<'_>,
    ) -> Result<Option<CurrencyPrice>, NinjaPriceError> {
        let Some(LeagueLines { lines, .. }) = self.lines(game, league, listed.kind)? else {
            return Ok(None);
        };
        let matching = lines.iter().filter(|line| listed.matches(line));
        let priced = matching.filter_map(|line| Some((line.small.or(line.divines)?, line)));
        let lowest = priced.min_by(|(one, _), (other, _)| one.total_cmp(other));
        Ok(lowest.and_then(|(_, line)| CurrencyPrice::readable(game, line.small, line.divines)))
    }

    /// The prices of the type `kind` in `league`. `None` when poe.ninja does not have the league.
    fn lines(
        &self,
        game: Game,
        league: &str,
        kind: &str,
    ) -> Result<Option<LeagueLines>, NinjaPriceError> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let State {
            retry_at,
            leagues,
            lines,
        } = &mut *state;
        // A request for a league that poe.ninja does not have is an error, which would stop all
        // requests.
        let known = self.load(game, &self.leagues_download(game), leagues, retry_at)?;
        let Some(league) = known.iter().find(|known| known.is(league)) else {
            return Ok(None);
        };
        let download = self.lines_download(game, league, kind);
        let lines = self.load(game, &download, lines, retry_at)?;
        Ok(Some(LeagueLines {
            league: league.clone(),
            lines,
        }))
    }

    fn leagues_download(&self, game: Game) -> Download<Vec<League>> {
        Download {
            url: format!("https://poe.ninja/{game}/api/economy/leagues"),
            path: self.dir.join(game.to_string()).join("leagues.json"),
            parse: |_, json| parse_leagues(json),
        }
    }

    fn lines_download(&self, game: Game, league: &League, kind: &str) -> Download<Vec<Line>> {
        // The encoded ID is also a safe name of a folder.
        let league = utf8_percent_encode(&league.id, NON_ALPHANUMERIC).to_string();
        Download {
            url: format!(
                "https://poe.ninja/{game}/api/economy/stash/current/item/overview\
                 ?league={league}&type={kind}"
            ),
            path: self
                .dir
                .join(game.to_string())
                .join(league)
                .join(format!("{kind}.json")),
            parse: parse_lines,
        }
    }

    /// The data of `download`: the kept file while it is new, else the answer of poe.ninja.
    fn load<T: Serialize + DeserializeOwned>(
        &self,
        game: Game,
        download: &Download<T>,
        cache: &mut FileCache<T>,
        retry_at: &mut i64,
    ) -> Result<Arc<T>, NinjaPriceError> {
        let now = self.clock.now();
        let kept = cache.read(&download.path);
        if let Some(kept) = &kept
            && (0..max_age(game)).contains(&(now - kept.checked))
        {
            return Ok(Arc::clone(&kept.data));
        }
        if now < *retry_at {
            return Err(NinjaPriceError::Paused);
        }
        let loaded = self.request(game, download, kept, now).inspect_err(|_| {
            *retry_at = now + RETRY_WAIT;
        })?;
        let data = Arc::clone(&loaded.data);
        cache.write(&download.path, loaded);
        Ok(data)
    }

    fn request<T>(
        &self,
        game: Game,
        download: &Download<T>,
        kept: Option<Kept<T>>,
        now: i64,
    ) -> Result<Kept<T>, NinjaPriceError> {
        let etag = kept.as_ref().and_then(|kept| kept.etag.as_deref());
        let answer = self.source.get(&download.url, etag)?;
        match (answer.status, kept) {
            (200, _) => Ok(Kept {
                etag: answer.etag,
                checked: now,
                data: Arc::new((download.parse)(game, &answer.body)?),
            }),
            (304, Some(kept)) => Ok(Kept {
                checked: now,
                ..kept
            }),
            (status, _) => Err(TransferError::Status(status).into()),
        }
    }
}

/// The page of `line` on poe.ninja.
fn page(game: Game, league: &League, file: PriceFile, line: &Line) -> String {
    format!(
        "https://poe.ninja/{game}/economy/{}/{}/{}",
        league.page_name(),
        file.page,
        utf8_percent_encode(&line.details_id, overview::PATH_SEGMENT)
    )
}

#[cfg(test)]
mod tests;
