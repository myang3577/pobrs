//! `PoE` 2 modifier text parser (`ModParser.lua` upstream).
//!
//! A line is a special line ([`special`]) or a line of phrases ([`parse`]). The tables keep the
//! Lua patterns of upstream. These results differ from upstream on purpose:
//!
//! - A modifier inside a list entry is JSON text in the `mod` field.
//! - A `GlobalEffect` tag with `unscalable` is an `Unscalable` tag.
//! - A `globalLimit` field is a `GlobalLimit` tag.
//! - `includeTransfigured`, `Global`, and `DisablesItem` are not kept.
//! - Gem levels and gem quality are `GemLevel` and `ActiveGemQuality` modifiers, not `GemProperty`.
//! - A skill that a line triggers is found by its name, not by its gem.

#[macro_use]
mod macros;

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

use pob_core::mod_db::{Mod, ModTag};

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
    /// Returns `true` when the parser read the whole line and made at least one mod.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        !self.mods.is_empty() && self.unparsed_remainder.is_none()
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
    let mut result = parse_mod(line);
    for m in &mut result.mods {
        m.source = Some(source.to_owned());
    }
    result
}
