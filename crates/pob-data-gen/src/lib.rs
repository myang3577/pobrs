//! Offline compiler converting pinned upstream `PoB` 1 and `PoB` 2 Lua data into internal schemas.

pub mod assets;
pub mod constants;
pub mod display;
pub mod engine_tables;
pub mod game_data;
pub mod item_art;
pub mod stat_descriptions;
pub mod tree;

use pob_core::Game;

/// Returns the default target passive tree version compiled for a game.
#[must_use]
pub const fn default_tree_version(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "3_30",
        Game::Poe2 => "1_0",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINS: &str = include_str!("../../../docs/upstream-pins.toml");

    /// The value of `key` in the pins section of `game`.
    fn pin(game: Game, key: &str) -> Option<&'static str> {
        let header = format!("[{game}]");
        PINS.lines()
            .skip_while(|line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('='))
            .map(str::trim)
    }

    #[test]
    fn default_tree_versions_match_the_upstream_pins() {
        for game in [Game::Poe1, Game::Poe2] {
            let quoted = format!("\"{}\"", default_tree_version(game));
            assert_eq!(pin(game, "target_tree"), Some(quoted.as_str()));
            assert!(
                pin(game, "trees").is_some_and(|trees| trees.contains(&quoted)),
                "{game} exports its target tree"
            );
        }
    }
}
