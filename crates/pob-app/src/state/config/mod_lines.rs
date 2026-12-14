//! Parse-support checks for custom modifier lines (`ConfigTab.lua:88-96`).

use pob_core::Game;
use pob_core::mod_parser::strip_escapes;

use super::AppState;

/// Returns whether `raw` parses completely for `game`, after stripping colour codes and
/// whitespace.
#[must_use]
pub(crate) fn is_supported_mod_line(game: Game, raw: &str) -> bool {
    let stripped = strip_escapes(raw);
    if stripped.is_empty() {
        return false;
    }
    match game {
        Game::Poe1 => pob_poe1::mod_parser::parse_cached(&stripped).is_complete(),
        Game::Poe2 => pob_poe2::mod_parser::parse_shared(&stripped).is_complete(),
    }
}

/// Checks each custom modifier line for `game`, returning whether the mod parser understands it.
#[must_use]
pub fn check_custom_mod_lines(game: Game, lines: &[String]) -> Vec<bool> {
    lines
        .iter()
        .map(|line| is_supported_mod_line(game, line))
        .collect()
}

impl AppState {
    /// Checks each custom modifier line for `game`, returning whether the mod parser
    /// understands it.
    #[must_use]
    pub fn check_custom_mod_lines(&self, game: Game, lines: &[String]) -> Vec<bool> {
        check_custom_mod_lines(game, lines)
    }
}
