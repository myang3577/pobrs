//! Parse-support checks for custom modifier lines (`ConfigTab.lua:88-96`).

use pob_core::mod_parser::strip_escapes;

use crate::GameModParser;

/// Returns whether `raw` parses completely with `parser`, after stripping color codes and
/// whitespace.
#[must_use]
pub(crate) fn is_supported_mod_line(parser: &GameModParser, raw: &str) -> bool {
    let stripped = strip_escapes(raw);
    if stripped.is_empty() {
        return false;
    }
    match parser {
        GameModParser::Poe1(parser) => parser.parse_cached(&stripped).is_complete(),
        GameModParser::Poe2(parser) => parser.parse_shared(&stripped).is_complete(),
    }
}

/// Checks each custom modifier line with `parser`, returning whether the mod parser understands it.
#[must_use]
pub fn check_custom_mod_lines(parser: &GameModParser, lines: &[String]) -> Vec<bool> {
    lines
        .iter()
        .map(|line| is_supported_mod_line(parser, line))
        .collect()
}
