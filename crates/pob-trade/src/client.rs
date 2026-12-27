//! Requests of the trade API under its rate limits (`TradeQueryRequests:ProcessQueue`,
//! `PerformSearch`, `FetchResults`, and `FetchLeagues`).
//!
//! Each method blocks its thread until the answer comes. Clones of one [`CancelToken`] stop it.

mod leagues;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use pob_build::CancelToken;
use pob_core::Game;
use serde_json::{Value, json};

use crate::currency::ExchangeHour;
use crate::listing::parse_listing;
use crate::rate_limit::{BLOCKED, RateLimiter};
use crate::urls::{Realm, SITE, build_url, trade_path};
use crate::{TradeAnswer, TradeClock, TradeError, TradeListing, TradeRequest, TradeTransport};

pub use self::leagues::league_choices;

/// Listings of one fetch request.
const FETCH_BLOCK: usize = 10;
/// The longest wait after an answer with status 429, without a longer `Retry-After`.
const MAX_BACKOFF: i64 = 60;
/// The longest step of a wait, so that a cancel stops it soon.
const WAIT_STEP: Duration = Duration::from_millis(250);

/// The kind of a request, with its rate limit policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RequestKind {
    Search,
    Fetch,
}

impl RequestKind {
    const fn policy(self) -> &'static str {
        match self {
            Self::Search => "trade-search-request-limit",
            Self::Fetch => "trade-fetch-request-limit",
        }
    }
}

/// How the caller follows a request.
#[derive(Clone, Copy)]
pub struct TradeWatch<'a> {
    /// Stops the request.
    pub cancel: &'a CancelToken,
    /// Gets the seconds of each wait for a rate limit that is longer than 1 second, and 0 when the
    /// request continues after a wait.
    pub on_wait: &'a (dyn Fn(i64) + Sync),
}

/// The answer of a search: listing IDs, best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// ID of the search. The fetch requests and the search page need it.
    pub id: String,
    /// Number of items that match. The site returns at most 10 000 of them.
    pub total: u64,
    /// IDs of the listings.
    pub result: Vec<String>,
}

/// A client of the trade API of one game. Clones share the rate limits and the exchange prices.
#[derive(Clone)]
pub struct TradeClient {
    game: Game,
    transport: Arc<dyn TradeTransport>,
    clock: Arc<dyn TradeClock>,
    limiter: Arc<Mutex<RateLimiter>>,
    /// The prices of the last hour of the currency exchange that the client fetched.
    pub(super) exchange: Arc<Mutex<Option<Arc<ExchangeHour>>>>,
}

impl std::fmt::Debug for TradeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TradeClient")
            .field("game", &self.game)
            .finish_non_exhaustive()
    }
}

impl TradeClient {
    /// A client of the trade API of `game` that sends with `transport` and waits with `clock`.
    #[must_use]
    pub fn new(game: Game, transport: Arc<dyn TradeTransport>, clock: Arc<dyn TradeClock>) -> Self {
        Self {
            game,
            transport,
            clock,
            limiter: Arc::default(),
            exchange: Arc::default(),
        }
    }

    /// The game of the client.
    #[must_use]
    pub const fn game(&self) -> Game {
        self.game
    }

    fn limiter(&self) -> MutexGuard<'_, RateLimiter> {
        self.limiter.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The address `api/<trade>/<path>` of the API.
    pub(super) fn api_url(&self, path: &str) -> String {
        format!("{SITE}api/{}/{path}", trade_path(self.game))
    }

    /// Waits until `time`, and tells the caller about a wait of more than 1 second.
    fn wait_until(&self, time: i64, watch: TradeWatch<'_>) -> Result<(), TradeError> {
        let left = time - self.clock.now();
        if left > 1 && time != BLOCKED {
            (watch.on_wait)(left);
        }
        if left > 0 {
            if watch.cancel.is_canceled() {
                return Err(TradeError::Canceled);
            }
            self.clock.sleep(WAIT_STEP);
        }
        Ok(())
    }

    /// Sends `request` when the rate limits of `kind` allow it, and sends it again after an
    /// answer with status 429 (`ProcessQueue`). The wait after a 429 doubles from 2 seconds up to
    /// 60, or it is the `Retry-After` of the answer.
    pub(super) fn send(
        &self,
        kind: RequestKind,
        request: &TradeRequest,
        watch: TradeWatch<'_>,
    ) -> Result<TradeAnswer, TradeError> {
        let policy = kind.policy();
        let mut attempts = 0_u32;
        let mut retry_time = None;
        let mut waited = false;
        loop {
            if watch.cancel.is_canceled() {
                return Err(TradeError::Canceled);
            }
            if let Some(time) = retry_time.filter(|&time| self.clock.now() < time) {
                self.wait_until(time, watch)?;
                continue;
            }
            // One lock for the check and the count, so that other threads see this request.
            let acquired = self.limiter().try_acquire(policy, self.clock.now());
            let id = match acquired {
                Ok(id) => id,
                Err(next) => {
                    self.wait_until(next, watch)?;
                    waited = true;
                    continue;
                }
            };
            if waited {
                (watch.on_wait)(0);
            }
            let answer = self.transport.send(request);
            let mut limiter = self.limiter();
            limiter.finish_request(policy, id);
            let answer = answer?;
            let now = self.clock.now();
            limiter.update_from_headers(&answer.headers, policy, now);
            drop(limiter);
            if answer.status != 429 {
                return Ok(answer);
            }
            let retry_after = answer
                .header("retry-after")
                .and_then(|value| value.trim().parse::<i64>().ok())
                .unwrap_or(0);
            attempts += 1;
            let backoff = 2_i64.pow(attempts.min(6)).min(MAX_BACKOFF).max(retry_after);
            retry_time = Some(now + backoff);
            (watch.on_wait)(backoff);
            waited = true;
        }
    }

    /// Searches `league` of `realm` with the API body `body` (`PerformSearch`). A search that
    /// finds nothing returns no IDs.
    ///
    /// # Errors
    ///
    /// Returns an error if the site cannot be reached, reports an error, or sends an answer that
    /// is not a search.
    pub fn search(
        &self,
        realm: Realm,
        league: &str,
        body: &Value,
        watch: TradeWatch<'_>,
    ) -> Result<SearchResult, TradeError> {
        let request = TradeRequest {
            url: build_url(&self.api_url("search"), realm, league, None),
            body: Some(body.to_string()),
        };
        let answer = self.send(RequestKind::Search, &request, watch)?;
        // The site explains a rejected search in the body of a 400 answer.
        if answer.status != 400 {
            check_status(&answer)?;
        }
        let json = body_json(&answer)?;
        let ids: Vec<String> =
            json.get("result")
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |ids| {
                    ids.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                });
        if ids.is_empty()
            && let Some(error) = json.get("error")
        {
            return Err(api_error(error));
        }
        if !answer.is_success() {
            return Err(TradeError::Status(answer.status));
        }
        Ok(SearchResult {
            id: json
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            total: json.get("total").and_then(Value::as_u64).unwrap_or(0),
            result: ids,
        })
    }

    /// Fetches the first `max_items` listings of `ids` of the search `search_id`, 10 in each
    /// request (`FetchResults`).
    ///
    /// # Errors
    ///
    /// Returns an error if a request fails or an answer is not a fetch answer.
    pub fn fetch(
        &self,
        ids: &[String],
        search_id: &str,
        max_items: usize,
        watch: TradeWatch<'_>,
    ) -> Result<Vec<TradeListing>, TradeError> {
        let mut listings = Vec::new();
        for block in ids[..ids.len().min(max_items)].chunks(FETCH_BLOCK) {
            let request = TradeRequest {
                url: self.api_url(&format!("fetch/{}?query={search_id}", block.join(","))),
                body: None,
            };
            let json = success_json(&self.send(RequestKind::Fetch, &request, watch)?)?;
            listings.extend(
                result_list(&json)?
                    .iter()
                    .filter_map(|entry| parse_listing(self.game, entry)),
            );
        }
        Ok(listings)
    }

    /// The trade leagues of `realm`, also the private leagues (`FetchLeagues`). It is not under
    /// the rate limits of the search.
    ///
    /// # Errors
    ///
    /// Returns an error if the site cannot be reached or reports an error. The caller can offer
    /// [`FALLBACK_LEAGUES`] then.
    pub fn leagues(&self, realm: Realm, cancel: &CancelToken) -> Result<Vec<String>, TradeError> {
        let json = self.get_json(self.api_url("data/leagues"), cancel)?;
        Ok(result_list(&json)?
            .iter()
            .filter(|league| league.get("realm").and_then(Value::as_str) == Some(realm.id()))
            .filter_map(|league| league.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect())
    }

    /// Gets the JSON at `url` without the rate limits of the search.
    pub(super) fn get_json(&self, url: String, cancel: &CancelToken) -> Result<Value, TradeError> {
        if cancel.is_canceled() {
            return Err(TradeError::Canceled);
        }
        let json = success_json(&self.transport.send(&TradeRequest { url, body: None })?)?;
        match json.get("error") {
            Some(error) => Err(api_error(error)),
            None => Ok(json),
        }
    }

    /// Seconds since the Unix epoch.
    pub(super) fn now(&self) -> i64 {
        self.clock.now()
    }
}

/// The leagues that the app offers when the league list cannot be fetched.
pub const FALLBACK_LEAGUES: [&str; 2] = ["Standard", "Hardcore"];

/// The JSON of an answer with a success status.
fn success_json(answer: &TradeAnswer) -> Result<Value, TradeError> {
    check_status(answer)?;
    body_json(answer)
}

/// The error of an answer without a success status.
const fn check_status(answer: &TradeAnswer) -> Result<(), TradeError> {
    match answer.status {
        403 => Err(TradeError::Blocked),
        status if !answer.is_success() => Err(TradeError::Status(status)),
        _ => Ok(()),
    }
}

/// The JSON of an answer. The API always answers with JSON, so another body is a page that
/// stands in front of it, such as a check for bots.
fn body_json(answer: &TradeAnswer) -> Result<Value, TradeError> {
    serde_json::from_str(&answer.body).map_err(|_| TradeError::Blocked)
}

/// The `result` list of an answer.
fn result_list(json: &Value) -> Result<&Vec<Value>, TradeError> {
    json.get("result")
        .and_then(Value::as_array)
        .ok_or(TradeError::BadAnswer)
}

/// The error of an `error` object of an answer.
fn api_error(error: &Value) -> TradeError {
    let message = error.get("message").and_then(Value::as_str);
    let code = error.get("code").and_then(Value::as_i64);
    match (code, message) {
        (_, Some(message)) if message.contains("Logging in will increase this limit") => {
            TradeError::LoginRequired
        }
        (Some(code), Some(message)) => TradeError::Api {
            code,
            message: message.to_owned(),
        },
        _ => TradeError::BadAnswer,
    }
}

/// The API body of a search for the cheapest items of `query`.
#[must_use]
pub fn cheapest_search_body(game: Game, query: &Value) -> Value {
    search_body(game, query, &json!({ "price": "asc" }))
}

/// The API body of a search: the query, its sort order, and for `PoE` 1 the new search engine.
pub(super) fn search_body(game: Game, query: &Value, sort: &Value) -> Value {
    match game {
        Game::Poe1 => json!({ "query": query, "sort": sort, "engine": "new" }),
        Game::Poe2 => json!({ "query": query, "sort": sort }),
    }
}

#[cfg(test)]
mod tests;
