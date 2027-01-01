//! One search of the trade site for the price of an item.

use std::rc::Rc;
use std::time::{Duration, Instant};

use async_channel::Sender;
use gpui::{App, AppContext, Global, Task};
use pob_build::CancelToken;
use pob_trade::{Realm, TradeClient, TradeError, TradeListing, TradeWatch};
use serde_json::Value;

use super::RELATED_RESULT_AGE;

/// The number of listings that a search fetches: one request.
const FETCHED: usize = 10;

/// The listings of a search, the cheapest first.
#[derive(Clone)]
pub(super) struct Found {
    /// The number of items that match.
    pub(super) total: u64,
    pub(super) listings: Rc<[TradeListing]>,
    /// Whether the search had a filter.
    pub(super) has_filters: bool,
}

/// Why a search has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SearchFailure {
    /// The site refused the search.
    Blocked,
    /// The site allows the search only to a player who is logged in.
    Login,
    /// The site did not answer.
    Offline,
    /// The app does not know the current league, because the list did not load.
    NoLeague,
    /// A filter that is on has a value that is not a number.
    NotANumber,
    /// Each other error.
    Other(String),
}

impl From<TradeError> for SearchFailure {
    fn from(error: TradeError) -> Self {
        match error {
            TradeError::Blocked => Self::Blocked,
            TradeError::LoginRequired => Self::Login,
            TradeError::Request(_) => Self::Offline,
            error => Self::Other(error.to_string()),
        }
    }
}

/// The last answers of the trade site.
#[derive(Default)]
struct RecentSearches(Vec<(Search, Instant, Found)>);

impl Global for RecentSearches {}

/// A search of the trade site.
#[derive(Clone)]
pub(super) struct Search {
    pub(super) client: TradeClient,
    pub(super) realm: Realm,
    pub(super) league: String,
    pub(super) body: Value,
    pub(super) has_filters: bool,
}

impl Search {
    fn is_same(&self, other: &Self) -> bool {
        (self.realm, &self.league, &self.body) == (other.realm, &other.league, &other.body)
    }

    /// The answer of the same search less than `age` ago.
    pub(super) fn recent(&self, age: Duration, cx: &App) -> Option<Found> {
        let now = cx.background_executor().now();
        let mut answers = cx.try_global::<RecentSearches>()?.0.iter();
        let (_, _, found) = answers
            .find(|(search, time, _)| now.duration_since(*time) < age && self.is_same(search))?;
        Some(found.clone())
    }

    /// Keeps the answer `found` for the same search a short time later.
    pub(super) fn keep(self, found: &Found, cx: &mut App) {
        let now = cx.background_executor().now();
        let answers = &mut cx.default_global::<RecentSearches>().0;
        answers.retain(|(search, time, _)| {
            now.duration_since(*time) < RELATED_RESULT_AGE && !self.is_same(search)
        });
        answers.push((self, now, found.clone()));
    }

    /// Starts the search. `waits` gets the seconds of each wait for a rate limit, and closes at the
    /// end.
    pub(super) fn start(
        &self,
        waits: Sender<i64>,
        cancel: CancelToken,
        cx: &App,
    ) -> Task<Result<Found, SearchFailure>> {
        let search = self.clone();
        let answer = cx.background_spawn(async move {
            let on_wait = move |seconds: i64| {
                let _ = waits.try_send(seconds);
            };
            let watch = TradeWatch {
                cancel: &cancel,
                on_wait: &on_wait,
            };
            let Self {
                client,
                realm,
                league,
                body,
                ..
            } = &search;
            let result = client.search(*realm, league, body, watch)?;
            if result.result.is_empty() {
                return Ok((0, Vec::new()));
            }
            let listings = client.fetch(&result.result, &result.id, FETCHED, watch)?;
            Ok::<_, TradeError>((result.total, listings))
        });
        let has_filters = self.has_filters;
        cx.foreground_executor().spawn(async move {
            let (total, listings) = answer.await?;
            Ok(Found {
                total,
                listings: listings.into(),
                has_filters,
            })
        })
    }
}
