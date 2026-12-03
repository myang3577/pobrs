//! `PoE 1` modifier text parser, following `Modules/ModParser.lua` in `PathOfBuilding`.
//!
//! Each scan (pre-flag, form, tags, name, flags, suffix) removes the text it matches. Text left
//! over is reported as [`ParseResult::unparsed_remainder`].
//!
//! Known gaps against upstream: skill-name scans, jewel radius functions, cluster jewels,
//! `nearby` rewrites, tags that need a threshold stat, and most `specialModList` entries.

mod extra;
mod flags;
mod form;
mod names;
mod normalize;
mod pipeline;
mod real_mods;
mod recovery_names;
mod scan;
pub(crate) mod spec;
mod special;
mod tables;
mod tags;
mod utility_specials;

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use pob_core::mod_db::Mod;

pub use special::KEYSTONE_STATS;

/// Result of parsing one line (`PoB` `parseMod` returns `(modList, extra)`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParseResult {
    /// Modifiers found in the line. Empty when nothing is supported.
    pub mods: Vec<Mod>,
    /// Text that no scan matched, or `None` when the whole line parsed.
    pub unparsed_remainder: Option<String>,
}

impl ParseResult {
    /// Returns `true` when the whole line was understood (`extra` is `nil` in `PoB`).
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.unparsed_remainder.is_none()
    }

    /// Sets the source of every modifier, for example `"Item:Foo"`.
    #[must_use]
    pub fn with_source(mut self, source: &str) -> Self {
        for m in &mut self.mods {
            m.source = Some(source.to_owned());
        }
        self
    }
}

/// Parses `line` without a cache.
#[must_use]
pub fn parse_mod(line: &str) -> ParseResult {
    pipeline::parse_uncached(line)
}

/// Parses the stat lines of a keystone by name, ignoring case.
///
/// Returns `None` for keystones that are not in [`KEYSTONE_STATS`].
#[must_use]
pub fn parse_keystone(name: &str) -> Option<ParseResult> {
    let (_, lines) = KEYSTONE_STATS
        .iter()
        .find(|(keystone, _)| keystone.eq_ignore_ascii_case(name))?;
    let mut result = ParseResult::default();
    for line in *lines {
        let parsed = parse_mod(line);
        result.mods.extend(parsed.mods);
        result.unparsed_remainder = match (result.unparsed_remainder, parsed.unparsed_remainder) {
            (Some(a), Some(b)) => Some(format!("{a}; {b}")),
            (a, b) => a.or(b),
        };
    }
    Some(result)
}

/// Parse results by line, shared by all parsers (`PoB` `parseModCache`). A result depends only on
/// the line, so one recalculation reuses what an earlier one parsed.
static PARSE_CACHE: LazyLock<RwLock<HashMap<String, Arc<ParseResult>>>> =
    LazyLock::new(RwLock::default);

/// Parses `line`, reusing the cached result for a line seen before.
#[must_use]
pub fn parse_cached(line: &str) -> Arc<ParseResult> {
    let read = PARSE_CACHE.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(hit) = read.get(line) {
        return Arc::clone(hit);
    }
    drop(read);
    let result = Arc::new(parse_mod(line));
    PARSE_CACHE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(line.to_owned(), Arc::clone(&result));
    result
}

/// Parser that reuses the parse results of lines seen before.
#[derive(Debug, Default)]
pub struct ModParser;

impl ModParser {
    /// Creates a parser.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Parses `line`, reusing the cached result for a line seen before.
    pub fn parse(&mut self, line: &str) -> ParseResult {
        ParseResult::clone(&parse_cached(line))
    }
}

/// How far a multi-line modifier may extend.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum JoinMode {
    /// Item lines: only the next line, and only after an incomplete parse (`Item.lua:1199-1216`).
    Item,
    /// Tree and anoint stats: any number of later lines (`PassiveTree.lua:867-886`).
    Tree,
}

fn join_complete_lines(
    parser: &mut ModParser,
    entries: &[(String, bool)],
    start: usize,
    join: JoinMode,
) -> Option<(ParseResult, usize)> {
    let (ref first, unscalable) = entries[start];
    let mut combined = first.clone();
    let limit = match join {
        JoinMode::Item => 1,
        JoinMode::Tree => usize::MAX,
    };
    for (end, (tail, tail_unscalable)) in entries.iter().enumerate().skip(start + 1).take(limit) {
        if *tail_unscalable != unscalable {
            break;
        }
        combined.push(' ');
        combined.push_str(tail);
        let attempt = parser.parse(&combined);
        if attempt.is_complete() && !attempt.mods.is_empty() {
            return Some((attempt, end + 1));
        }
    }
    None
}

/// Parses tagged stat entries `(text, unscalable)`, joining multi-line modifiers with matching
/// scalability and skipping incomplete parses.
pub(crate) fn parse_tagged_lines(
    parser: &mut ModParser,
    entries: &[(String, bool)],
    source: &str,
    join: JoinMode,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        let (ref first, unscalable) = entries[i];
        let mut parsed = parser.parse(first);
        let mut next = i + 1;
        let needs_join =
            !parsed.is_complete() || (join == JoinMode::Tree && parsed.mods.is_empty());
        if needs_join && let Some((attempt, end)) = join_complete_lines(parser, entries, i, join) {
            parsed = attempt;
            next = end;
        }
        if parsed.is_complete() {
            for mut m in parsed.with_source(source).mods {
                if unscalable {
                    m = m.with_tag(pob_core::mod_db::ModTag::Unscalable);
                }
                mods.push(m);
            }
        }
        i = next;
    }
    mods
}

/// Parses stat `lines`, joining multi-line modifiers and skipping incomplete parses.
pub(crate) fn parse_stat_lines(parser: &mut ModParser, lines: &[&str], source: &str) -> Vec<Mod> {
    let entries: Vec<(String, bool)> = lines.iter().map(|l| ((*l).to_owned(), false)).collect();
    parse_tagged_lines(parser, &entries, source, JoinMode::Tree)
}

/// Splits multi-line stat strings into trimmed non-empty lines and parses them with
/// `parse_stat_lines`.
pub(crate) fn parse_stats_strings(
    parser: &mut ModParser,
    stats: &[String],
    source: &str,
) -> Vec<Mod> {
    let lines: Vec<&str> = stats
        .iter()
        .flat_map(|s| s.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    parse_stat_lines(parser, &lines, source)
}
