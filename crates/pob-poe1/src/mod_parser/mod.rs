//! `PoE 1` modifier text parser, following `Modules/ModParser.lua` in `PathOfBuilding`.
//!
//! A [`ModParser`] is built from the loaded game data and passive tree names and owns its own
//! sharded parse cache. It also keeps the game data tables that item cards read with it: cluster
//! jewels and the reminder texts of item lines. A line is first looked up as a whole
//! ([`specials`]). Otherwise the scans of [`parse`] each remove the phrase that they find. Text
//! left over is in [`ParseResult::unparsed_remainder`].
//!
//! `docs/parity.md` lists where the modifiers differ from those of upstream on purpose.

mod cluster_jewels;
mod modifier;
mod nearby;
mod normalize;
mod parse;
mod part;
mod scan;
mod skills;
mod specials;
mod tables;
mod tag;
mod text;
pub(crate) mod weapons;

use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::sync::{Arc, PoisonError, RwLock};

use pob_core::mod_db::Mod;
use pob_data_gen::game_data::{ClusterJewelDef, GameDataBundle};
use pob_data_gen::tree::{PassiveTreeData, TreeNames};

use crate::item_reminders::ItemReminders;

use cluster_jewels::ClusterJewelTables;
pub(crate) use modifier::wrap_aura_mod;
use parse::ParserTables;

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

/// Number of independent lock shards in each parser's cache.
const SHARD_COUNT: usize = 64;

type Results = HashMap<Box<str>, Arc<ParseResult>>;

struct ModParserInner {
    tables: ParserTables,
    cluster_jewels: ClusterJewelTables,
    item_reminders: ItemReminders,
    shards: [RwLock<Results>; SHARD_COUNT],
}

/// `PoE` 1 modifier parser built from the loaded game data and passive tree names.
///
/// Cloning a `ModParser` is cheap and shares its name tables and parse cache.
#[derive(Clone)]
pub struct ModParser {
    inner: Arc<ModParserInner>,
}

impl fmt::Debug for ModParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ModParser(skills={}, keystones={}, classes={})",
            self.inner.tables.skill_count,
            self.inner.tables.specials.keystone_count(),
            self.inner.tables.class_count(),
        )
    }
}

impl ModParser {
    /// Builds a `PoE` 1 modifier parser with no game-data names, for parsing item text before game
    /// data is loaded.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            inner: Arc::new(ModParserInner {
                tables: ParserTables::empty(),
                cluster_jewels: ClusterJewelTables::default(),
                item_reminders: ItemReminders::default(),
                shards: std::array::from_fn(|_| RwLock::default()),
            }),
        }
    }

    /// Builds a `PoE` 1 modifier parser from the loaded game data and merged passive tree names.
    #[must_use]
    pub fn new(data: &GameDataBundle, trees: &TreeNames) -> Self {
        Self {
            inner: Arc::new(ModParserInner {
                tables: ParserTables::new(data, trees),
                cluster_jewels: ClusterJewelTables::new(data),
                item_reminders: ItemReminders::new(&data.stat_descriptions),
                shards: std::array::from_fn(|_| RwLock::default()),
            }),
        }
    }

    /// Builds a `PoE` 1 modifier parser from the loaded game data and a single passive tree.
    #[must_use]
    pub fn from_tree(data: &GameDataBundle, tree: &PassiveTreeData) -> Self {
        Self::new(data, &tree.parser_names())
    }

    /// Parses `line` without reading or writing the cache.
    #[must_use]
    pub fn parse_mod(&self, line: &str) -> ParseResult {
        parse::parse_uncached(&self.inner.tables, line)
    }

    /// Parses `line`, reusing the cached result for a line seen before.
    #[must_use]
    pub fn parse_cached(&self, line: &str) -> Arc<ParseResult> {
        let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(line);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "only the low bits select the shard"
        )]
        let shard = &self.inner.shards[hash as usize % SHARD_COUNT];
        if let Some(hit) = shard
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(line)
        {
            return Arc::clone(hit);
        }
        // Parsing takes no lock: re-entrant calls cannot deadlock.
        let result = Arc::new(self.parse_mod(line));
        let mut results = shard.write().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(results.entry(line.into()).or_insert(result))
    }

    /// Parses `line` into an owned result, reusing the cached parse of a line seen before.
    pub(crate) fn parse_line(&self, line: &str) -> ParseResult {
        ParseResult::clone(&self.parse_cached(line))
    }

    /// Returns whether `name` is a cluster jewel keystone in this parser's game data.
    #[must_use]
    pub fn is_cluster_keystone(&self, name: &str) -> bool {
        self.inner.tables.specials.is_cluster_keystone(name)
    }

    /// The cluster jewel bases of this parser's game data.
    pub(crate) fn cluster_jewels(&self) -> &[ClusterJewelDef] {
        &self.inner.cluster_jewels.jewels
    }

    /// The sort key of the cluster jewel notable `name` in any case (`notableSortOrder`).
    pub(crate) fn cluster_notable_sort_order(&self, name: &str) -> Option<u32> {
        self.inner.cluster_jewels.notable_sort_order(name)
    }

    /// Reads the reminder texts of a card in line order, as for item modifiers.
    pub fn card_reminders(&self, ruthless: bool) -> impl FnMut(&str) -> Vec<String> + '_ {
        self.inner.item_reminders.texts(ruthless)
    }

    /// The reminder texts of the item lines of this parser's game data.
    pub(crate) fn item_reminders(&self) -> &ItemReminders {
        &self.inner.item_reminders
    }

    fn join_complete_lines(
        &self,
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
        for (end, (tail, tail_unscalable)) in entries.iter().enumerate().skip(start + 1).take(limit)
        {
            if *tail_unscalable != unscalable {
                break;
            }
            combined.push(' ');
            combined.push_str(tail);
            let attempt = self.parse_line(&combined);
            if attempt.is_complete() && !attempt.mods.is_empty() {
                return Some((attempt, end + 1));
            }
        }
        None
    }

    /// Parses tagged stat entries `(text, unscalable)`, joining multi-line modifiers with matching
    /// scalability and skipping incomplete parses.
    pub(crate) fn parse_tagged_lines(
        &self,
        entries: &[(String, bool)],
        source: &str,
        join: JoinMode,
    ) -> Vec<Mod> {
        let mut mods = Vec::new();
        let mut i = 0;
        while i < entries.len() {
            let (ref first, unscalable) = entries[i];
            let mut parsed = self.parse_line(first);
            let mut next = i + 1;
            let needs_join =
                !parsed.is_complete() || (join == JoinMode::Tree && parsed.mods.is_empty());
            if needs_join && let Some((attempt, end)) = self.join_complete_lines(entries, i, join) {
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
    pub(crate) fn parse_stat_lines(&self, lines: &[&str], source: &str) -> Vec<Mod> {
        let entries: Vec<(String, bool)> = lines.iter().map(|l| ((*l).to_owned(), false)).collect();
        self.parse_tagged_lines(&entries, source, JoinMode::Tree)
    }

    /// Splits multi-line stat strings into trimmed non-empty lines and parses them with
    /// [`Self::parse_stat_lines`].
    pub(crate) fn parse_stats_strings(&self, stats: &[String], source: &str) -> Vec<Mod> {
        let lines: Vec<&str> = stats
            .iter()
            .flat_map(|s| s.lines())
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        self.parse_stat_lines(&lines, source)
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pob_core::Game;

    use super::ModParser;

    fn shipped_parser() -> Result<ModParser, String> {
        let data = pob_fixtures::shipped_bundle(Game::Poe1)?;
        let trees = pob_fixtures::shipped_tree_names(Game::Poe1)?;
        Ok(ModParser::new(data, trees))
    }

    #[test]
    fn threads_share_one_result_per_line() -> Result<(), String> {
        let parser = shipped_parser()?;
        let lines: Vec<String> = (1..=200)
            .map(|n| format!("{n}% increased maximum Life"))
            .collect();
        let parse_all = || {
            lines
                .iter()
                .map(|l| parser.parse_cached(l))
                .collect::<Vec<_>>()
        };
        let (first, others) = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..8).map(|_| scope.spawn(parse_all)).collect();
            let others: Vec<_> = workers.into_iter().filter_map(|w| w.join().ok()).collect();
            (parse_all(), others)
        });
        assert_eq!(others.len(), 8);
        for (index, line) in lines.iter().enumerate() {
            assert_eq!(*first[index], parser.parse_mod(line));
            assert!(others.iter().all(|o| Arc::ptr_eq(&o[index], &first[index])));
        }
        Ok(())
    }
}
