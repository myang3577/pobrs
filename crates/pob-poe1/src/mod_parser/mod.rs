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
mod name_tables;
mod names;
mod normalize;
mod pipeline;
pub(crate) use pipeline::wrap_aura_mod;
mod real_mods;
mod scan;
pub(crate) mod spec;
mod special;
mod specials;
mod tables;
mod tags;

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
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
        let parsed = parse_line(line);
        result.mods.extend(parsed.mods);
        result.unparsed_remainder = match (result.unparsed_remainder, parsed.unparsed_remainder) {
            (Some(a), Some(b)) => Some(format!("{a}; {b}")),
            (a, b) => a.or(b),
        };
    }
    Some(result)
}

// Cache of parse results by line (`PoB` `parseModCache`). Parallel rankings parse the same lines
// on every core, so each thread keeps its own map and the process-wide map is sharded.
const SHARD_COUNT: usize = 64;
/// Bounds the memory of long-lived threads.
const LOCAL_CAPACITY: usize = 4096;

type Results = HashMap<String, Arc<ParseResult>>;

static SHARDS: LazyLock<[RwLock<Results>; SHARD_COUNT]> =
    LazyLock::new(|| std::array::from_fn(|_| RwLock::default()));

thread_local! {
    static LOCAL: RefCell<Results> = RefCell::default();
}

/// Calls `read` on the cached result of `line`, parsing the line first if it is new.
fn with_cached<R>(line: &str, read: impl Fn(&Arc<ParseResult>) -> R) -> R {
    if let Some(hit) = LOCAL.with_borrow(|local| local.get(line).map(&read)) {
        return hit;
    }
    let result = shared(line);
    let output = read(&result);
    LOCAL.with_borrow_mut(|local| {
        if local.len() >= LOCAL_CAPACITY {
            local.clear();
        }
        local.insert(line.to_owned(), result);
    });
    output
}

fn shared(line: &str) -> Arc<ParseResult> {
    let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(line);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "only the low bits select the shard"
    )]
    let shard = &SHARDS[hash as usize % SHARD_COUNT];
    if let Some(hit) = shard
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(line)
    {
        return Arc::clone(hit);
    }
    // Parsing takes no lock: a keystone line parses its stat lines through this cache.
    let result = Arc::new(parse_mod(line));
    let mut results = shard.write().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(results.entry(line.to_owned()).or_insert(result))
}

/// Parses `line`, reusing the cached result for a line seen before.
#[must_use]
pub fn parse_cached(line: &str) -> Arc<ParseResult> {
    with_cached(line, Arc::clone)
}

/// Parses `line` into an owned result, reusing the cached parse of a line seen before.
pub(crate) fn parse_line(line: &str) -> ParseResult {
    // Clones inside the cache, so threads do not contend on the shared reference count.
    with_cached(line, |result| ParseResult::clone(result))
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
        let attempt = parse_line(&combined);
        if attempt.is_complete() && !attempt.mods.is_empty() {
            return Some((attempt, end + 1));
        }
    }
    None
}

/// Parses tagged stat entries `(text, unscalable)`, joining multi-line modifiers with matching
/// scalability and skipping incomplete parses.
pub(crate) fn parse_tagged_lines(
    entries: &[(String, bool)],
    source: &str,
    join: JoinMode,
) -> Vec<Mod> {
    let mut mods = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        let (ref first, unscalable) = entries[i];
        let mut parsed = parse_line(first);
        let mut next = i + 1;
        let needs_join =
            !parsed.is_complete() || (join == JoinMode::Tree && parsed.mods.is_empty());
        if needs_join && let Some((attempt, end)) = join_complete_lines(entries, i, join) {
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
pub(crate) fn parse_stat_lines(lines: &[&str], source: &str) -> Vec<Mod> {
    let entries: Vec<(String, bool)> = lines.iter().map(|l| ((*l).to_owned(), false)).collect();
    parse_tagged_lines(&entries, source, JoinMode::Tree)
}

/// Splits multi-line stat strings into trimmed non-empty lines and parses them with
/// `parse_stat_lines`.
pub(crate) fn parse_stats_strings(stats: &[String], source: &str) -> Vec<Mod> {
    let lines: Vec<&str> = stats
        .iter()
        .flat_map(|s| s.lines())
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    parse_stat_lines(&lines, source)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{LOCAL, LOCAL_CAPACITY, parse_cached, parse_mod};

    #[test]
    fn threads_share_one_result_per_line() {
        let lines: Vec<String> = (1..=200)
            .map(|n| format!("{n}% increased maximum Life"))
            .collect();
        let parse_all = || lines.iter().map(|l| parse_cached(l)).collect::<Vec<_>>();
        let (first, others) = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8).map(|_| scope.spawn(parse_all)).collect();
            let others: Vec<_> = workers.into_iter().filter_map(|w| w.join().ok()).collect();
            (parse_all(), others)
        });
        assert_eq!(others.len(), 8);
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(*first[index], parse_mod(line));
            assert!(others.iter().all(|o| Arc::ptr_eq(&o[index], &first[index])));
        }
    }

    #[test]
    fn thread_cache_stays_bounded_and_keeps_shared_results() {
        let line = "+1 to Strength";
        let before = parse_cached(line);
        for n in 0..=LOCAL_CAPACITY {
            let _ = parse_cached(&format!("unsupported line {n}"));
        }
        assert!(LOCAL.with_borrow(std::collections::HashMap::len) <= LOCAL_CAPACITY);
        assert!(Arc::ptr_eq(&before, &parse_cached(line)));
    }
}
