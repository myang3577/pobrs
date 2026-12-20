//! GGG trade stats API client and parser for `/api/trade/data/stats` (`PoE` 1) and
//! `/api/trade2/data/stats` (`PoE` 2).

use std::fs;
use std::path::Path;
use std::time::Duration;

use pob_core::Game;
use serde::{Deserialize, Serialize};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Identifies the exporter without sending login or user data.
const USER_AGENT: &str = concat!(
    "pobrs/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/myang3577/pobrs)"
);

/// Global timeout for the trade stats API request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum response body size (16 MiB; current responses are ~2-3 MiB).
const MAX_BODY_BYTES: u64 = 16 * 1024 * 1024;

/// A single trade stat entry from GGG's trade stats API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TradeSiteStat {
    /// Trade stat ID, for example `explicit.stat_3299347043`.
    pub(crate) id: String,
    /// Display text with `#` placeholders.
    pub(crate) text: String,
}

/// One category of trade stats (for example `explicit`, `implicit`, `pseudo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TradeSiteCategory {
    /// Category ID, for example `explicit` or `pseudo`.
    pub(crate) id: String,
    /// Stat entries in this category.
    pub(crate) entries: Vec<TradeSiteStat>,
}

/// Wrapper returned by the live GGG `/api/trade*/data/stats` endpoint.
#[derive(Deserialize)]
struct ApiResponse {
    result: Option<Vec<TradeSiteCategory>>,
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
}

/// URL of the public GGG trade stats endpoint for `game`.
#[must_use]
pub(super) const fn stats_url(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "https://www.pathofexile.com/api/trade/data/stats",
        Game::Poe2 => "https://www.pathofexile.com/api/trade2/data/stats",
    }
}

/// Fetches and parses the trade stats categories from GGG's public API.
///
/// # Errors
///
/// Returns an error on network failure, non-2xx HTTP status, API error payload, or invalid JSON.
pub(super) fn fetch_trade_stats(game: Game) -> Result<Vec<TradeSiteCategory>, String> {
    let url = stats_url(game);
    let config = Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(REQUEST_TIMEOUT))
        .https_only(true)
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .build();
    let agent = Agent::new_with_config(config);
    let mut response = agent
        .get(url)
        .call()
        .map_err(|err| format!("failed to fetch {url}: {err}"))?;
    let body = response
        .body_mut()
        .with_config()
        .limit(MAX_BODY_BYTES)
        .read_to_string()
        .map_err(|err| format!("failed to read {url} body: {err}"))?;
    parse_trade_stats(&body).map_err(|err| format!("{url}: {err}"))
}

/// Reads trade stats categories from a local JSON file (either a live API response object
/// `{"result": [...]}` or a bare category array `[...]`).
///
/// # Errors
///
/// Returns an error if the file cannot be read or parsed.
pub(super) fn read_trade_stats(path: &Path) -> Result<Vec<TradeSiteCategory>, String> {
    let body = fs::read_to_string(path)
        .map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    parse_trade_stats(&body).map_err(|err| format!("{}: {err}", path.display()))
}

/// Parses trade stats JSON and sorts each category's entries by `(text, id)`, matching upstream
/// `TradeQueryGenerator:InitMods`.
pub(super) fn parse_trade_stats(json_text: &str) -> Result<Vec<TradeSiteCategory>, String> {
    let trimmed = json_text.trim_start();
    let mut categories = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<TradeSiteCategory>>(trimmed)
            .map_err(|err| format!("invalid trade stats array: {err}"))?
    } else {
        let parsed: ApiResponse = serde_json::from_str(trimmed)
            .map_err(|err| format!("invalid trade stats response: {err}"))?;
        if let Some(error) = parsed.error {
            return Err(format!("trade stats API error: {}", error.message));
        }
        parsed
            .result
            .ok_or_else(|| "trade stats response missing 'result'".to_owned())?
    };
    sort_categories(&mut categories);
    Ok(categories)
}

/// Normalizes newlines in trade stat text (matching upstream `stringify`'s `gsub("\n", " ")`) and
/// sorts entries within each category by `(text, id)` as upstream does before saving
/// `Data/TradeSiteStats.lua`.
pub(super) fn sort_categories(categories: &mut [TradeSiteCategory]) {
    for category in categories {
        for entry in &mut category.entries {
            if entry.text.contains('\n') {
                entry.text = entry.text.replace('\n', " ");
            }
        }
        category
            .entries
            .sort_by(|a, b| a.text.cmp(&b.text).then_with(|| a.id.cmp(&b.id)));
    }
}
