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

pub use client::{
    FALLBACK_LEAGUES, SearchResult, TradeClient, TradeWatch, cheapest_search_body, league_choices,
};
pub use currency::{CurrencyPrice, CurrencyRates, ExchangeHour, PriceCurrency};
pub use listing::{
    ListedDamage, ListedItem, ListedLine, ListedMod, ListedModKind, ListedRarity, ListingNumbers,
    TradeListing, TradePrice, TradeSortMode, sort_listings,
};
pub use timeless::{TimelessTradeSearch, timeless_query, timeless_seeds_per_search};
pub use transport::{SystemClock, TradeAnswer, TradeClock, TradeRequest, TradeTransport};
pub use urls::{Realm, listing_page_query, query_page_url, search_page_url};
pub use weighted_search::{TradeSearchOutcome, count_search_body, weighted_search_body};

/// The reason a trade site request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TradeError {
    /// The site could not be reached.
    #[error("couldn't reach the trade site: {0}")]
    Request(String),
    /// The site answered with an HTTP status that is not a success.
    #[error("the trade site returned HTTP {0}")]
    Status(u16),
    /// The site refused the request (HTTP 403), or a page that is not the API answered it.
    #[error("the trade site blocked this request")]
    Blocked,
    /// The answer is not the JSON that the request expects.
    #[error("couldn't parse the response from the trade site")]
    BadAnswer,
    /// The site reported an error.
    #[error("trade site error ({code}): {message}")]
    Api {
        /// Code of the error.
        code: i64,
        /// Message of the error.
        message: String,
    },
    /// The site allows this search only to a player who is logged in.
    #[error("this search requires signing in to the trade site")]
    LoginRequired,
    /// The search found no items.
    #[error("no matching items found")]
    NoResults,
    /// The address is not a search of the trade site.
    #[error("URL is not a Path of Exile trade search")]
    InvalidUrl,
    /// The search in the address cannot be read.
    #[error("couldn't read the trade search from this URL")]
    MalformedUrl,
    /// The user stopped the request.
    #[error("search canceled")]
    Canceled,
}
