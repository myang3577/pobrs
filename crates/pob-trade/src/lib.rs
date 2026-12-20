//! Live search of the trade site for items that improve the build (`TradeQueryRequests.lua`,
//! `TradeQueryRateLimiter.lua`, and the requests of `TradeQuery.lua`).
//!
//! The client sends no login and no data about the user. The site allows some searches only to a
//! player who is logged in; they fail with [`TradeError::LoginRequired`].

mod client;
mod currency;
mod listing;
mod rate_limit;
#[cfg(test)]
mod test_support;
mod timeless;
mod transport;
mod urls;
mod weighted_search;

pub use client::{FALLBACK_LEAGUES, SearchResult, TradeClient, TradeWatch, league_choices};
pub use currency::CurrencyRates;
pub use listing::{TradeListing, TradePrice, TradeSortMode, sort_listings};
pub use timeless::{TimelessTradeSearch, timeless_query, timeless_seeds_per_search};
pub use transport::{SystemClock, TradeAnswer, TradeClock, TradeRequest, TradeTransport};
pub use urls::{Realm, listing_page_query, query_page_url, search_page_url};
pub use weighted_search::{TradeSearchOutcome, count_search_body, weighted_search_body};

/// The reason a trade site request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TradeError {
    /// The site could not be reached.
    #[error("the trade site could not be reached: {0}")]
    Request(String),
    /// The site answered with an HTTP status that is not a success.
    #[error("the trade site answered with status {0}")]
    Status(u16),
    /// The answer is not the JSON that the request expects.
    #[error("the answer of the trade site could not be read")]
    BadAnswer,
    /// The site reported an error.
    #[error("the trade site reported an error: [ {code}: {message} ]")]
    Api {
        /// Code of the error.
        code: i64,
        /// Message of the error.
        message: String,
    },
    /// The site allows this search only to a player who is logged in.
    #[error("the trade site allows this search only when you log in")]
    LoginRequired,
    /// The search found no items.
    #[error("the search found no items")]
    NoResults,
    /// The address is not a search of the trade site.
    #[error("the address is not a search of the trade site")]
    InvalidUrl,
    /// The search in the address cannot be read.
    #[error("the search in the address cannot be read")]
    MalformedUrl,
    /// The user stopped the request.
    #[error("the search was canceled")]
    Canceled,
}
