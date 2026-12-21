//! `PoE` 2 modifier text parser (`ModParser.lua` upstream).
//!
//! A line is a special line ([`special`]) or a line of phrases ([`parse`]). The tables keep the
//! Lua patterns of upstream. `docs/parity.md` lists where the result differs on purpose.

#[macro_use]
mod macros;

mod affinities;
mod cache;
mod gem_level;
mod keystones;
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

use std::sync::Arc;

use pob_core::mod_db::{Mod, ModTag};
use pob_data_gen::game_data::GameDataBundle;

pub use cache::parse_shared;
pub(crate) use gem_level::with_gem_types;
pub use keystones::keystone_mods;
use scan::squash;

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

/// Parses one modifier line, such as `+10% to Fire Resistance`.
#[must_use]
pub fn parse_mod(line: &str) -> ParseResult {
    ParseResult::clone(&parse_shared(line))
}

fn parse_uncached(line: &str) -> ParseResult {
    let line = squash(&line.to_lowercase());
    let result = special::parse_special(&line).unwrap_or_else(|| parse::parse_phrases(&line));
    if result.mods.iter().any(divides_by_zero) {
        return ParseResult::unparsed(&line);
    }
    result
}

fn divides_by_zero(modifier: &Mod) -> bool {
    modifier.tags.iter().any(|tag| match tag {
        ModTag::PerStat(tag) => tag.div == Some(0.0),
        ModTag::Multiplier(tag) => tag.div == Some(0.0),
        _ => false,
    })
}

/// Parses a line and tags every mod with `source`, for example `Item:Foo`.
#[must_use]
pub fn parse_mod_with_source(line: &str, source: &str) -> ParseResult {
    with_source(parse_mod(line), source)
}

/// Parses a modifier line of an item. Unlike [`parse_shared`], it also reads the lines that grant
/// an affinity, whose bonuses are game data.
#[must_use]
pub fn parse_item_line(line: &str, data: &GameDataBundle) -> Arc<ParseResult> {
    affinities::parse_affinity(line, &data.affinities).map_or_else(|| parse_shared(line), Arc::new)
}

/// Parses a modifier line of an item ([`parse_item_line`]) and tags every mod with `source`.
#[must_use]
pub fn parse_item_line_with_source(line: &str, source: &str, data: &GameDataBundle) -> ParseResult {
    with_source(ParseResult::clone(&parse_item_line(line, data)), source)
}

fn with_source(mut result: ParseResult, source: &str) -> ParseResult {
    for m in &mut result.mods {
        m.source = Some(source.to_owned());
    }
    result
}
