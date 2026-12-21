//! Display labels for `PoE` 1 and `PoE` 2 and saved build names.

use pob_core::Game;

/// Display label of a game (`"PoE 1"` or `"PoE 2"`).
#[must_use]
pub const fn game_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE 1",
        Game::Poe2 => "PoE 2",
    }
}

/// Supported games in switcher order.
pub const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];

/// Extracts the leaf build name from a saved build path (`"folder/My Build"` -> `"My Build"`).
#[must_use]
pub fn display_build_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
