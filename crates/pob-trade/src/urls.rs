//! Addresses of the trade site and its API, and the search that a search address holds
//! (`TradeQueryRequests:buildUrl`, `TradeHelpers.B64GzipEncode`).

use std::fmt::Write as _;
use std::io::{Read, Write};

use base64::Engine;
use base64::alphabet;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use pob_core::Game;
use serde_json::{Value, json};

use crate::{TradeError, TradeListing};

/// The site of the trade search.
pub(super) const SITE: &str = "https://www.pathofexile.com/";
/// Size limit of a search in an address.
const MAX_QUERY_BYTES: u64 = 1024 * 1024;

/// Base64 with `=` padding that also reads text without it.
const STANDARD: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// A platform of the trade site, with its own leagues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Realm {
    /// `PoE` 1 on PC.
    Pc,
    /// `PoE` 1 on Xbox.
    Xbox,
    /// `PoE` 1 on `PlayStation`.
    Sony,
    /// `PoE` 2.
    Poe2,
}

impl Realm {
    /// The realms of `game`, the default first.
    #[must_use]
    pub const fn of_game(game: Game) -> &'static [Self] {
        match game {
            Game::Poe1 => &[Self::Pc, Self::Xbox, Self::Sony],
            Game::Poe2 => &[Self::Poe2],
        }
    }

    /// The ID of the realm in the API.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Xbox => "xbox",
            Self::Sony => "sony",
            Self::Poe2 => "poe2",
        }
    }

    /// The name of the realm for the user.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pc => "PC",
            Self::Xbox => "Xbox",
            Self::Sony => "Sony",
            Self::Poe2 => "PoE 2",
        }
    }

    /// The realm with the API ID `id`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Pc, Self::Xbox, Self::Sony, Self::Poe2]
            .into_iter()
            .find(|realm| realm.id() == id)
    }

    /// The game of the realm.
    #[must_use]
    pub const fn game(self) -> Game {
        match self {
            Self::Pc | Self::Xbox | Self::Sony => Game::Poe1,
            Self::Poe2 => Game::Poe2,
        }
    }
}

/// The path of the trade site of `game` (`trade` or `trade2`).
pub(super) const fn trade_path(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "trade",
        Game::Poe2 => "trade2",
    }
}

/// Percent-encodes a league name. It keeps `A-Z a-z 0-9 - . _ ~`.
fn encode_league(league: &str) -> String {
    let mut out = String::with_capacity(league.len());
    for byte in league.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Decodes the `%XX` escapes of a path segment (`urlDecode`).
fn decode_segment(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .filter(|_| bytes[index] == b'%')
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        if let Some(byte) = hex {
            out.push(byte);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `root`, then the realm unless it is PC, the league, and the search ID (`buildUrl`).
pub(super) fn build_url(root: &str, realm: Realm, league: &str, id: Option<&str>) -> String {
    let mut url = root.to_owned();
    if realm != Realm::Pc {
        url.push('/');
        url.push_str(realm.id());
    }
    url.push('/');
    url.push_str(&encode_league(league));
    if let Some(id) = id {
        url.push('/');
        url.push_str(id);
    }
    url
}

/// The page of the search `id` on the trade site.
#[must_use]
pub fn search_page_url(realm: Realm, league: &str, id: &str) -> String {
    let root = format!("{SITE}{}/search", trade_path(realm.game()));
    build_url(&root, realm, league, Some(id))
}

/// The page of the trade site that opens the search `query`, which travels in the address. This
/// search needs no login (upstream "No Session Mode").
#[must_use]
pub fn query_page_url(realm: Realm, league: &str, query: &Value) -> String {
    search_page_url(realm, league, &encode_query(&query.to_string()))
}

/// The query that finds `listing` of the search with the API body `body` in `game`: its weighted
/// sum, and its seller, its price, or both (the "Search for" button of upstream). The site shows
/// the weights as whole numbers, so the range is one point wider on each side. A weighted search
/// of `PoE` 2 with a seller is above the complexity limit of the site, so it has only the price.
#[must_use]
pub fn listing_page_query(game: Game, body: &Value, listing: &TradeListing) -> Value {
    let mut query = body.get("query").cloned().unwrap_or_else(|| json!({}));
    let tenths = |value: f64, round: fn(f64) -> f64| round(value * 10.0) / 10.0;
    let weighted = query.pointer("/stats/0/type").and_then(Value::as_str) == Some("weight");
    if weighted {
        query["stats"][0]["value"] = json!({
            "min": tenths(listing.weight, f64::floor) - 1.0,
            "max": tenths(listing.weight, f64::round) + 1.0,
        });
    }
    if let Some(query) = query.as_object_mut() {
        let filters = query.entry("filters").or_insert_with(|| json!({}));
        let trade = &mut filters["trade_filters"];
        if !trade.is_object() {
            *trade = json!({ "filters": {} });
        }
        if game == Game::Poe1 || !weighted {
            trade["filters"]["account"] = json!({ "input": listing.seller });
        }
        if game == Game::Poe2
            && let Some(price) = &listing.price
        {
            trade["filters"]["price"] =
                json!({ "option": price.currency, "min": price.amount, "max": price.amount });
        }
    }
    query
}

/// Gzip, then URL-safe base64 with padding (`B64GzipEncode`).
fn encode_query(json: &str) -> String {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    // Writing to a `Vec` cannot fail.
    let compressed = encoder
        .write_all(json.as_bytes())
        .and_then(|()| encoder.finish())
        .unwrap_or_default();
    STANDARD
        .encode(compressed)
        .replace('+', "-")
        .replace('/', "_")
}

/// The JSON text of a search in an address (`B64GzipDecode`), or `None` when it is not one.
fn decode_query(text: &str) -> Option<String> {
    let standard = text.replace('-', "+").replace('_', "/");
    let compressed = STANDARD.decode(standard).ok()?;
    let mut json = String::new();
    MultiGzDecoder::new(compressed.as_slice())
        .take(MAX_QUERY_BYTES)
        .read_to_string(&mut json)
        .ok()?;
    Some(json)
}

/// The realm, the league, and the search JSON of a search address of the trade site
/// (`SearchWithURL`). The address has `trade/search/[realm/]league/search`, with or without
/// `https://` and `www.`.
pub(super) fn parse_search_url(
    game: Game,
    url: &str,
) -> Result<(Realm, String, String), TradeError> {
    let rest = url.trim();
    let rest = rest.strip_prefix("https://").unwrap_or(rest);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let rest = rest
        .strip_prefix("pathofexile.com/")
        .and_then(|rest| rest.strip_prefix(trade_path(game)))
        .and_then(|rest| rest.strip_prefix("/search/"))
        .ok_or(TradeError::InvalidUrl)?;
    let paths: Vec<&str> = rest.split('/').filter(|path| !path.is_empty()).collect();
    let (realm, league, encoded) = match paths.as_slice() {
        [league, encoded] => (Some(Realm::of_game(game)[0]), league, encoded),
        [realm, league, encoded] => (Realm::from_id(realm), league, encoded),
        _ => return Err(TradeError::InvalidUrl),
    };
    let realm = realm
        .filter(|realm| realm.game() == game)
        .ok_or(TradeError::InvalidUrl)?;
    let json = decode_query(encoded).ok_or(TradeError::MalformedUrl)?;
    Ok((realm, decode_segment(league), json))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ListedItem, ListingNumbers, TradePrice};

    #[test]
    fn encodes_the_realm_and_the_league() {
        let root = "https://www.pathofexile.com/api/trade/search";
        assert_eq!(
            build_url(root, Realm::Sony, "Hardcore Test", None),
            "https://www.pathofexile.com/api/trade/search/sony/Hardcore%20Test"
        );
        assert_eq!(
            build_url(root, Realm::Pc, "Mercenaries (PL1)", Some("abc")),
            "https://www.pathofexile.com/api/trade/search/Mercenaries%20%28PL1%29/abc"
        );
        assert_eq!(
            search_page_url(Realm::Poe2, "Standard", "abc"),
            "https://www.pathofexile.com/trade2/search/poe2/Standard/abc"
        );
    }

    #[test]
    fn a_search_address_holds_the_query() -> Result<(), Box<dyn std::error::Error>> {
        let query = serde_json::json!({ "stats": [{ "type": "and", "filters": [] }] });
        let url = query_page_url(Realm::Xbox, "Hardcore Test", &query);
        assert!(url.starts_with("https://www.pathofexile.com/trade/search/xbox/Hardcore%20Test/"));
        let (realm, league, json) = parse_search_url(Game::Poe1, &url)?;
        assert_eq!(realm, Realm::Xbox);
        assert_eq!(league, "Hardcore Test");
        assert_eq!(serde_json::from_str::<Value>(&json)?, query);
        Ok(())
    }

    fn listing() -> TradeListing {
        TradeListing {
            id: "a".to_owned(),
            item_text: String::new(),
            item: ListedItem::default(),
            numbers: ListingNumbers::default(),
            price: Some(TradePrice {
                amount: 5.0,
                currency: "divine".to_owned(),
                kind: "~b/o".to_owned(),
            }),
            listed_at: None,
            whisper: None,
            seller: "seller#1234".to_owned(),
            weight: 172.36,
        }
    }

    fn body_of(kind: &str) -> Value {
        json!({ "query": { "stats": [{ "type": kind, "value": { "min": 10 }, "filters": [] }] }, "sort": {} })
    }

    #[test]
    fn a_poe1_listing_page_finds_the_weighted_sum_and_the_seller() {
        let query = listing_page_query(Game::Poe1, &body_of("weight"), &listing());
        assert_eq!(
            query["stats"][0]["value"],
            json!({ "min": 171.3, "max": 173.4 })
        );
        assert_eq!(
            query["filters"]["trade_filters"]["filters"],
            json!({ "account": { "input": "seller#1234" } })
        );
    }

    #[test]
    fn a_poe2_listing_page_finds_the_price_and_the_seller_only_without_weights() {
        let price = json!({ "option": "divine", "min": 5.0, "max": 5.0 });
        for (kind, filters) in [
            ("weight", json!({ "price": price })),
            (
                "count",
                json!({ "price": price, "account": { "input": "seller#1234" } }),
            ),
        ] {
            let query = listing_page_query(Game::Poe2, &body_of(kind), &listing());
            assert_eq!(query["filters"]["trade_filters"]["filters"], filters);
        }
    }

    #[test]
    fn reads_addresses_without_scheme_and_www() {
        let encoded = encode_query("{}");
        for prefix in ["https://www.", "https://", "www.", ""] {
            let url = format!("{prefix}pathofexile.com/trade/search/Standard/{encoded}");
            let parsed = parse_search_url(Game::Poe1, &url);
            assert_eq!(
                parsed,
                Ok((Realm::Pc, "Standard".to_owned(), "{}".to_owned()))
            );
        }
    }

    #[test]
    fn rejects_other_addresses() {
        let encoded = encode_query("{}");
        for url in [
            "https://example.com/".to_owned(),
            format!("https://www.pathofexile.com/trade2/search/Standard/{encoded}"),
            format!("https://www.pathofexile.com/trade/search/poe2/Standard/{encoded}"),
            "https://www.pathofexile.com/trade/search/Standard".to_owned(),
        ] {
            let parsed = parse_search_url(Game::Poe1, &url);
            assert_eq!(parsed, Err(TradeError::InvalidUrl), "{url}");
        }
        let url = "https://www.pathofexile.com/trade/search/Standard/notgzip";
        assert_eq!(
            parse_search_url(Game::Poe1, url),
            Err(TradeError::MalformedUrl)
        );
    }
}
