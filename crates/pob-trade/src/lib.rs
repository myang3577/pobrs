//! Live search of the trade site for items that improve the build (`TradeQueryRequests.lua`,
//! `TradeQueryRateLimiter.lua`, and the requests of `TradeQuery.lua`).
//!
//! The client sends no login and no data about the user. The site allows some searches only to a
//! player who is logged in; they fail with [`TradeError::LoginRequired`].

mod client;
mod currency;
mod error;
mod listing;
mod rate_limit;
#[cfg(test)]
mod test_support;
mod transport;
mod urls;
mod weighted_search;

pub use client::{FALLBACK_LEAGUES, SearchResult, TradeClient, TradeWatch};
pub use currency::CurrencyRates;
pub use error::TradeError;
pub use listing::{TradeListing, TradePrice};
pub use transport::{SystemClock, TradeAnswer, TradeClock, TradeRequest, TradeTransport};
pub use urls::{Realm, query_page_url, search_page_url};
pub use weighted_search::{TradeSearchOutcome, weighted_search_body};
