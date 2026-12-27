//! Generates `data/trade-<game>.json` directly from the local game install, `data-src/`, and
//! GGG's public trade stats API without upstream checkouts, Docker, or Lua.

pub(in crate::extract) mod api;
pub(in crate::extract) mod cli;
mod poe1;
mod poe2;
mod site_stats;
#[cfg(test)]
mod tests;
mod wordings;

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

use self::api::{TradeSiteCategory, TradeSiteStat, fetch_trade_stats, read_trade_stats};
use self::site_stats::{TradeStatGroup, group_stats};
use self::wordings::{TradeStatWording, extract_wordings};
use crate::assets::export::replace_file_atomic;
use crate::assets::game_files::OpenInstall;
use crate::extract::bases::{ExtractedBases, extract_bases_from_files};
use crate::extract::data_files::extract_currency_names;
use crate::extract::mods::{ExportedMod, ExtractedMods, extract_mods_from_open};
use crate::extract::small::essence::{EssenceTable, extract_essence_from_files};
use crate::extract::tables::open_pinned_install;

/// Tables shared by both the `PoE` 1 and `PoE` 2 trade generators.
pub(super) struct CommonInstallData {
    pub(super) mods: ExtractedMods,
    pub(super) bases: ExtractedBases,
    pub(super) essences: EssenceTable,
}

impl CommonInstallData {
    pub(super) fn load(open: &OpenInstall, client_build: u32) -> Result<Self, String> {
        Ok(Self {
            mods: extract_mods_from_open(open)?,
            bases: extract_bases_from_files(&open.files, &open.schema, open.game, client_build)?,
            essences: extract_essence_from_files(&open.files, &open.schema, open.game)?,
        })
    }
}

/// Initializes an empty `query_mods` map containing every group name in `groups`.
pub(super) fn init_mod_groups(
    groups: &[&str],
) -> BTreeMap<String, BTreeMap<String, QueryModEntry>> {
    groups
        .iter()
        .map(|&group| (group.to_owned(), BTreeMap::new()))
        .collect()
}

/// Source of the GGG trade stats JSON used during generation.
#[derive(Debug, Clone, Copy)]
pub(in crate::extract) enum StatsSource<'a> {
    /// Fetch live from GGG's public `/api/trade*/data/stats` endpoint.
    Live,
    /// Read from a local JSON file (used by tests and offline `data:parity`).
    File(&'a Path),
}

/// One generated query mod entry matching `pob-build`'s `QueryMod` wire schema.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct QueryModEntry {
    pub(crate) trade_id: String,
    pub(crate) text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sign: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) inverse_key: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) invert_on_negative: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub(crate) use_positive_sign: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) override_line: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) override_singular: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) override_plural: Option<String>,
    pub(crate) ranges: BTreeMap<String, [f64; 2]>,
}

impl QueryModEntry {
    /// Creates an empty query mod entry for `stat` with default flags and no ranges yet.
    pub(super) fn from_stat(stat: &TradeSiteStat) -> Self {
        Self {
            trade_id: stat.id.clone(),
            text: stat.text.clone(),
            sign: None,
            inverse_key: None,
            invert_on_negative: false,
            use_positive_sign: false,
            override_line: None,
            override_singular: None,
            override_plural: None,
            ranges: BTreeMap::new(),
        }
    }
}

/// Complete `trade-<game>.json` payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TradeExport {
    pub(crate) game: Game,
    pub(crate) upstream_commit: String,
    pub(crate) query_mods: BTreeMap<String, BTreeMap<String, QueryModEntry>>,
    pub(crate) pseudo_stats: Vec<TradeSiteStat>,
    pub(crate) stats: Vec<TradeStatGroup>,
    pub(crate) wordings: Vec<TradeStatWording>,
    pub(crate) currency_names: BTreeMap<String, String>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if passes a reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// Export summary printed to stdout by `export-trade`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(in crate::extract) struct TradeExportSummary {
    pub(in crate::extract) game: Game,
    pub(in crate::extract) client_build: u32,
    pub(in crate::extract) query_mod_groups: BTreeMap<String, usize>,
    pub(in crate::extract) pseudo_stat_count: usize,
    pub(in crate::extract) stat_count: usize,
    pub(in crate::extract) wording_count: usize,
    pub(in crate::extract) currency_name_count: usize,
}

/// Generates and writes `trade-<game>.json` atomically.
pub(in crate::extract) fn export_trade(
    game: Game,
    pins_path: &Path,
    data_src: &Path,
    install_path: &Path,
    out_path: &Path,
    stats_source: StatsSource<'_>,
) -> Result<TradeExportSummary, String> {
    let (open, pin, client_build) = open_pinned_install(game, pins_path, install_path)?;
    let categories = match stats_source {
        StatsSource::Live => fetch_trade_stats(game)?,
        StatsSource::File(path) => read_trade_stats(path)?,
    };
    let exported = build_trade_export(&open, client_build, &pin.commit, data_src, &categories)?;
    let json_text = serialize_trade_export(&exported)?;
    replace_file_atomic(out_path, &format!("{json_text}\n"))?;
    let query_mod_groups = exported
        .query_mods
        .iter()
        .map(|(group, entries)| (group.clone(), entries.len()))
        .collect();
    Ok(TradeExportSummary {
        game,
        client_build,
        query_mod_groups,
        pseudo_stat_count: exported.pseudo_stats.len(),
        stat_count: exported.stats.iter().map(|group| group.stats.len()).sum(),
        wording_count: exported.wordings.len(),
        currency_name_count: exported.currency_names.len(),
    })
}

fn build_trade_export(
    open: &OpenInstall,
    client_build: u32,
    upstream_commit: &str,
    data_src: &Path,
    categories: &[TradeSiteCategory],
) -> Result<TradeExport, String> {
    let query_mods = match open.game {
        Game::Poe1 => poe1::generate(open, client_build, data_src, categories)?,
        Game::Poe2 => poe2::generate(open, client_build, categories)?,
    };
    let pseudo_stats = extract_pseudo_stats(categories)?;
    let stats = group_stats(categories)?;
    let wordings = extract_wordings(open, &stats)?;
    let currency_names = extract_currency_names(open)?;
    Ok(TradeExport {
        game: open.game,
        upstream_commit: upstream_commit.to_owned(),
        query_mods,
        pseudo_stats,
        stats,
        wordings,
        currency_names,
    })
}

/// Extracts all entries in the `"pseudo"` category of the trade stats response.
pub(super) fn extract_pseudo_stats(
    categories: &[TradeSiteCategory],
) -> Result<Vec<TradeSiteStat>, String> {
    Ok(required_category(categories, "pseudo")?.to_vec())
}

/// Serializes `TradeExport` with sorted keys and Lua-style integers for whole numbers.
pub(super) fn serialize_trade_export(export: &TradeExport) -> Result<String, String> {
    let mut value = serde_json::to_value(export)
        .map_err(|err| format!("failed to encode trade data: {err}"))?;
    normalize_numbers(&mut value)?;
    value.sort_all_objects();
    serde_json::to_string(&value).map_err(|err| format!("failed to serialize trade data: {err}"))
}

/// Converts whole-number floats to JSON integers and rounds non-integers to Lua's 14 digits.
fn normalize_numbers(value: &mut Value) -> Result<(), String> {
    match value {
        Value::Number(num) => {
            if let Some(f) = num.as_f64() {
                *value = lua_json_number(f)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                normalize_numbers(item)?;
            }
        }
        Value::Object(map) => {
            for val in map.values_mut() {
                normalize_numbers(val)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
    Ok(())
}

fn lua_json_number(value: f64) -> Result<Value, String> {
    const EXACT_INTEGER: f64 = 9_007_199_254_740_992.0;
    let value = if value == 0.0 { 0.0 } else { value };
    if value.fract() == 0.0 && value.abs() <= EXACT_INTEGER {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "value is an exact integer within i64 range"
        )]
        return Ok(Value::from(value as i64));
    }
    let rounded: f64 = format!("{value:.13e}").parse().unwrap_or(value);
    Number::from_f64(rounded)
        .map(Value::Number)
        .ok_or_else(|| format!("{value} is not a finite number"))
}

/// Strips `[#()0-9\-+.]` from a mod line or trade stat text, matching upstream's
/// `:gsub("[#()0-9%-%+%.]", "")`.
pub(super) fn strip_mod_text(text: &str) -> String {
    text.chars()
        .filter(|ch| !matches!(ch, '#' | '(' | ')' | '0'..='9' | '-' | '+' | '.'))
        .collect()
}

/// Parsed numeric token matching Lua's `([%+%-]?)%(?(%d+%.?%d*)%-?(%d*%.?%d*)%)?`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct NumberToken {
    /// Byte start index (inclusive, 0-based).
    pub(super) start: usize,
    /// Byte end index (exclusive, 0-based).
    pub(super) end: usize,
    /// Leading sign (`""`, `"+"`, or `"-"`).
    pub(super) sign: String,
    /// Minimum value parsed from the first number.
    pub(super) min: f64,
    /// Maximum value parsed from the second number (or `min` if single value).
    pub(super) max: f64,
}

/// Finds the first numeric range or scalar token in `text` at or after `from_byte`, replicating
/// Lua's `string.find("([%+%-]?)%(?(%d+%.?%d*)%-?(%d*%.?%d*)%)?", from_byte + 1)`.
pub(super) fn find_number_token(text: &str, from_byte: usize) -> Option<NumberToken> {
    let bytes = text.as_bytes();
    for start in from_byte..bytes.len() {
        if text.is_char_boundary(start)
            && let Some(tok) = scan_number_at(text, bytes, start)
        {
            return Some(tok);
        }
    }
    None
}

fn scan_number_at(text: &str, bytes: &[u8], start: usize) -> Option<NumberToken> {
    let mut p = start;
    let sign = if matches!(bytes.get(p), Some(b'+' | b'-')) {
        let s = &text[p..=p];
        p += 1;
        s
    } else {
        ""
    };
    if bytes.get(p) == Some(&b'(') {
        p += 1;
    }
    let min_start = p;
    p = scan_decimal(bytes, p, true)?;
    let min_str = &text[min_start..p];
    if bytes.get(p) == Some(&b'-') {
        p += 1;
    }
    let max_start = p;
    p = scan_decimal(bytes, p, false).unwrap_or(p);
    let max_str = &text[max_start..p];
    if bytes.get(p) == Some(&b')') {
        p += 1;
    }
    let min: f64 = min_str.parse().ok()?;
    let max: f64 = if max_str.is_empty() {
        min
    } else {
        max_str.parse().unwrap_or(min)
    };
    Some(NumberToken {
        start,
        end: p,
        sign: sign.to_owned(),
        min,
        max,
    })
}

fn scan_decimal(bytes: &[u8], start: usize, require_leading_digit: bool) -> Option<usize> {
    let mut p = start;
    while bytes.get(p).is_some_and(u8::is_ascii_digit) {
        p += 1;
    }
    if require_leading_digit && p == start {
        return None;
    }
    if bytes.get(p) == Some(&b'.') {
        p += 1;
    }
    while bytes.get(p).is_some_and(u8::is_ascii_digit) {
        p += 1;
    }
    Some(p)
}

/// Replaces all occurrences of `([^ ]+) <word>` with `<prefix>\1 <replacement>`.
pub(super) fn replace_word_before(
    text: &str,
    word: &str,
    prefix: &str,
    replacement: &str,
) -> String {
    let needle = format!(" {word}");
    let mut out = String::with_capacity(text.len() + 8);
    let mut cursor = 0;
    while let Some(rel) = text[cursor..].find(&needle) {
        let space_pos = cursor + rel;
        let word_start = text[cursor..space_pos]
            .rfind(' ')
            .map_or(cursor, |idx| cursor + idx + 1);
        if word_start < space_pos {
            out.push_str(&text[cursor..word_start]);
            out.push_str(prefix);
            out.push_str(&text[word_start..space_pos]);
            out.push(' ');
            out.push_str(replacement);
            cursor = space_pos + needle.len();
        } else {
            out.push_str(&text[cursor..space_pos + needle.len()]);
            cursor = space_pos + needle.len();
        }
    }
    out.push_str(&text[cursor..]);
    out
}

/// Returns `true` when `text` matches Lua `expires ([^ ]+) <suffix>`.
pub(super) fn matches_expires_rate(text: &str, suffix: &str) -> bool {
    let mut rest = text;
    while let Some(pos) = rest.find("expires ") {
        let after = &rest[pos + "expires ".len()..];
        let token_len = after.find(' ').unwrap_or(after.len());
        if token_len > 0 && after[token_len..].starts_with(&format!(" {suffix}")) {
            return true;
        }
        rest = after;
    }
    false
}

/// Updates `ranges[category]` with tokenized values (`0`, `2`, or `4` values).
pub(super) fn update_category_range(
    ranges: &mut BTreeMap<String, [f64; 2]>,
    category: &str,
    tokens: &[f64],
) {
    let range = ranges
        .entry(category.to_owned())
        .or_insert([999_999.0, -999_999.0]);
    match tokens {
        [] => {
            range[0] = 1.0;
            range[1] = 1.0;
        }
        [min, max] => {
            range[0] = range[0].min(*min);
            range[1] = range[1].max(*max);
        }
        [min1, max1, min2, max2] => {
            range[0] = range[0].min(f64::midpoint(*min1, *min2));
            range[1] = range[1].max(f64::midpoint(*max1, *max2));
        }
        _ => {}
    }
}

/// Returns the entries of trade stats category `id`, or an error when GGG's response does not
/// have it or it is empty, so that a renamed or partial category cannot silently empty a group.
pub(super) fn required_category<'a>(
    categories: &'a [TradeSiteCategory],
    id: &str,
) -> Result<&'a [TradeSiteStat], String> {
    let category = categories
        .iter()
        .find(|category| category.id == id)
        .ok_or_else(|| format!("trade stats data has no \"{id}\" category"))?;
    if category.entries.is_empty() {
        return Err(format!("trade stats category \"{id}\" is empty"));
    }
    Ok(&category.entries)
}

/// Returns the extracted mod pool `name`, or an error when the mod extraction did not produce it.
pub(super) fn required_pool<'a>(
    pools: &'a BTreeMap<&'static str, BTreeMap<String, ExportedMod>>,
    name: &str,
) -> Result<&'a BTreeMap<String, ExportedMod>, String> {
    pools
        .get(name)
        .ok_or_else(|| format!("extracted mods have no {name} pool"))
}
