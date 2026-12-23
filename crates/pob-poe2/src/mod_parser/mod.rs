//! `PoE` 2 modifier text parser (`ModParser.lua` upstream).
//!
//! A [`ModParser`] is built from the loaded game data and passive tree names and owns its own
//! sharded parse cache. A line is a special line ([`special`]) or a line of phrases ([`parse`]).
//! The tables keep the Lua patterns of upstream. `docs/parity.md` lists where the result differs
//! on purpose.

#[macro_use]
mod macros;

mod affinities;
mod cache;
mod data_lines;
mod gem_level;
mod modifiers;
mod parse;
mod scan;
mod scope;
mod skill_names;
mod special;
mod tables;
mod tags;
#[cfg(test)]
mod upstream_tests;

use std::fmt;
use std::sync::Arc;

use pob_core::mod_db::{Mod, ModTag};
use pob_data_gen::constants::{Poe2Constants, Poe2GameConstants};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{PassiveTreeData, TreeNames};

use cache::ParseCache;
pub use data_lines::keystone_mods;
use data_lines::{JewelRadiusLines, Keystones};
use gem_level::GemTags;
pub(crate) use gem_level::with_gem_types;
use scan::squash;
use skill_names::SkillNames;

/// Result of parsing one modifier line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParseResult {
    /// Mods the line produced.
    pub mods: Vec<Mod>,
    /// Text the parser could not read. `None` when the whole line was read.
    pub unparsed_remainder: Option<String>,
}

impl ParseResult {
    /// Returns `true` when the parser read the whole line. A line without an effect has no mods.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        self.unparsed_remainder.is_none()
    }

    const fn complete(mods: Vec<Mod>) -> Self {
        Self {
            mods,
            unparsed_remainder: None,
        }
    }

    fn unparsed(line: &str) -> Self {
        Self {
            mods: Vec::new(),
            unparsed_remainder: Some(squash(line)),
        }
    }
}

/// Dynamic name tables built from the loaded game data and passive trees.
#[derive(Default)]
struct ParserTables {
    skills: SkillNames,
    keystones: Keystones,
    jewel_radius_lines: JewelRadiusLines,
    gem_tags: GemTags,
    /// `(lowercase "<class>: ", "ConnectedTo<Class>Start")`.
    class_prefixes: Vec<(String, String)>,
    /// The client game constants. `None` in a parser without game data.
    game: Option<Poe2GameConstants>,
}

impl ParserTables {
    fn new(data: &GameDataBundle, trees: &TreeNames, constants: &Poe2Constants) -> Self {
        let class_prefixes = trees
            .classes
            .iter()
            .map(|name| {
                (
                    format!("{}: ", name.to_lowercase()),
                    format!("ConnectedTo{name}Start"),
                )
            })
            .collect();
        Self {
            skills: SkillNames::from_bundle(data),
            keystones: Keystones::new(data, trees),
            jewel_radius_lines: JewelRadiusLines::new(data),
            gem_tags: GemTags::from_bundle(data),
            class_prefixes,
            game: Some(constants.game_constants),
        }
    }

    pub(super) fn best_class_prefix(&self, line: &str) -> Option<(&str, &str)> {
        self.class_prefixes
            .iter()
            .filter(|(prefix, _)| line.starts_with(prefix.as_str()))
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(prefix, var)| (prefix.as_str(), var.as_str()))
    }
}

struct ModParserInner {
    tables: ParserTables,
    cache: ParseCache,
}

/// `PoE` 2 modifier parser built from the loaded game data and passive tree names.
///
/// Cloning a `ModParser` is cheap and shares its name tables and parse cache.
#[derive(Clone)]
pub struct ModParser {
    inner: Arc<ModParserInner>,
}

impl fmt::Debug for ModParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModParser")
            .field("skills", &self.inner.tables.skills.len())
            .field("keystones", &self.inner.tables.keystones.len())
            .field("gem_tags", &self.inner.tables.gem_tags.len())
            .field("classes", &self.inner.tables.class_prefixes.len())
            .finish_non_exhaustive()
    }
}

impl ModParser {
    /// Builds a `PoE` 2 modifier parser from the loaded game data, merged passive tree names, and
    /// constants.
    #[must_use]
    pub fn new(data: &GameDataBundle, trees: &TreeNames, constants: &Poe2Constants) -> Self {
        Self {
            inner: Arc::new(ModParserInner {
                tables: ParserTables::new(data, trees, constants),
                cache: ParseCache::new(),
            }),
        }
    }

    /// Builds a `PoE` 2 modifier parser with no game-data names or constants, for parsing item text
    /// before game data is loaded. The lines that need a game constant stay unparsed.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            inner: Arc::new(ModParserInner {
                tables: ParserTables::default(),
                cache: ParseCache::new(),
            }),
        }
    }

    /// Builds a `PoE` 2 modifier parser from the loaded game data, a single passive tree, and
    /// constants.
    #[must_use]
    pub fn from_tree(
        data: &GameDataBundle,
        tree: &PassiveTreeData,
        constants: &Poe2Constants,
    ) -> Self {
        Self::new(data, &tree.parser_names(), constants)
    }

    #[cfg(test)]
    pub(crate) fn shipped_for_test() -> Result<Self, String> {
        shipped_parser()
    }

    /// Returns the cached parse result of `line`.
    #[must_use]
    pub fn parse_shared(&self, line: &str) -> Arc<ParseResult> {
        self.inner
            .cache
            .get_or_parse(line, |raw| self.parse_uncached(raw))
    }

    /// Parses one modifier line, such as `+10% to Fire Resistance`, using the cache.
    #[must_use]
    pub fn parse_mod(&self, line: &str) -> ParseResult {
        ParseResult::clone(&self.parse_shared(line))
    }

    /// Parses a line and tags every mod with `source`, for example `Item:Foo`.
    #[must_use]
    pub fn parse_mod_with_source(&self, line: &str, source: &str) -> ParseResult {
        with_source(self.parse_mod(line), source)
    }

    /// Parses a modifier line of an item. Unlike [`Self::parse_shared`], it also reads the lines
    /// that grant an affinity, whose bonuses are game data.
    #[must_use]
    pub fn parse_item_line(&self, line: &str, data: &GameDataBundle) -> Arc<ParseResult> {
        affinities::parse_affinity(self, line, &data.affinities)
            .map_or_else(|| self.parse_shared(line), Arc::new)
    }

    /// Parses a modifier line of an item ([`Self::parse_item_line`]) and tags every mod with
    /// `source`.
    #[must_use]
    pub fn parse_item_line_with_source(
        &self,
        line: &str,
        source: &str,
        data: &GameDataBundle,
    ) -> ParseResult {
        with_source(
            ParseResult::clone(&self.parse_item_line(line, data)),
            source,
        )
    }

    pub(super) fn parse_uncached(&self, line: &str) -> ParseResult {
        let line = squash(&line.to_lowercase());
        let result = special::parse_special(&self.inner.tables, &line)
            .unwrap_or_else(|| parse::parse_phrases(&self.inner.tables, &line));
        if result.mods.iter().any(divides_by_zero) {
            return ParseResult::unparsed(&line);
        }
        result
    }
}

fn divides_by_zero(modifier: &Mod) -> bool {
    modifier.tags.iter().any(|tag| match tag {
        ModTag::PerStat(tag) => tag.div == Some(0.0),
        ModTag::Multiplier(tag) => tag.div == Some(0.0),
        _ => false,
    })
}

fn with_source(mut result: ParseResult, source: &str) -> ParseResult {
    for m in &mut result.mods {
        m.source = Some(source.to_owned());
    }
    result
}

#[cfg(test)]
pub(crate) fn shipped_parser() -> Result<ModParser, String> {
    let data = pob_fixtures::shipped_bundle(pob_core::Game::Poe2)?;
    let trees = pob_fixtures::shipped_tree_names(pob_core::Game::Poe2)?;
    let constants = pob_fixtures::poe2_constants().map_err(|err| err.to_string())?;
    Ok(ModParser::new(data, trees, &constants))
}
