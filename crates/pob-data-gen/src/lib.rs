//! Offline compiler converting pinned upstream `PoB` 1 and `PoB` 2 Lua data into internal schemas.

pub mod assets;
pub mod constants;
pub mod game_data;
pub mod tree;

use pob_core::Game;

/// Returns the default target passive tree version compiled for a game.
#[must_use]
pub const fn default_tree_version(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "3_30",
        Game::Poe2 => "0_5",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_default_tree_versions() {
        assert_eq!(default_tree_version(Game::Poe1), "3_30");
        assert_eq!(default_tree_version(Game::Poe2), "0_5");
    }
}
