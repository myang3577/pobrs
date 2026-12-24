//! Display labels and colors of `PoE` 1 and `PoE` 2, and saved build names.

use gpui::{Hsla, rgb};
use pob_core::Game;

/// Display label of a game (`"PoE 1"` or `"PoE 2"`).
#[must_use]
pub const fn game_label(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "PoE 1",
        Game::Poe2 => "PoE 2",
    }
}

/// The full name of a game.
#[must_use]
pub const fn game_name(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Path of Exile 1",
        Game::Poe2 => "Path of Exile 2",
    }
}

/// The color of a game.
#[must_use]
pub fn game_color(game: Game) -> Hsla {
    rgb(match game {
        Game::Poe1 => 0x00e3_b567,
        Game::Poe2 => 0x0074_bfe0,
    })
    .into()
}

/// Supported games in switcher order.
pub const GAMES: [Game; 2] = [Game::Poe1, Game::Poe2];

/// Extracts the leaf build name from a saved build path (`"folder/My Build"` -> `"My Build"`).
#[must_use]
pub fn display_build_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}
