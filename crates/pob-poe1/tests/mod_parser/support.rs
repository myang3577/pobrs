//! Shared helpers for the parser tests.

use pob_core::mod_db::{Mod, ModTag, ModType};
use pob_poe1::mod_parser::{ParseResult, parse_mod};

/// Parses a line and asserts that the whole line was understood.
pub(crate) fn parse_complete(line: &str) -> ParseResult {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    result
}

/// Parses a line into exactly one modifier.
pub(crate) fn single(line: &str) -> Mod {
    let mut mods = parse_complete(line).mods;
    assert_eq!(mods.len(), 1, "line: {line}");
    mods.swap_remove(0)
}

/// Asserts the name, type, and numeric value of the only modifier of a line.
pub(crate) fn assert_mod(line: &str, name: &str, mod_type: ModType, value: f64) -> Mod {
    let m = single(line);
    assert_eq!(m.name, name, "line: {line}");
    assert_eq!(m.mod_type, mod_type, "line: {line}");
    assert_eq!(m.value.as_number(), Some(value), "line: {line}");
    m
}

/// Returns the names of all modifiers of a line, in order.
pub(crate) fn names(line: &str) -> Vec<String> {
    parse_complete(line)
        .mods
        .into_iter()
        .map(|m| m.name)
        .collect()
}

/// Returns the tags of the only modifier of a line.
pub(crate) fn tags(line: &str) -> Vec<ModTag> {
    single(line).tags
}
