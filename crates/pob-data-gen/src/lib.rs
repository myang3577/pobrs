//! Offline compiler converting pinned upstream `PoB` 1 and `PoB` 2 Lua data into internal schemas.

pub mod assets;
pub mod constants;
pub mod display;
pub mod engine_tables;
pub mod extract;
pub mod game_data;
pub mod item_art;
pub mod reference;
#[cfg(feature = "game-files")]
pub use extract::{KeywordEntry, KeywordsExport};
// The rule table export writes with the helpers of the game file export.
#[cfg(feature = "game-files")]
pub mod rule_tables;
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

/// Returns the default Atlas passive tree version compiled for a game. It follows the target
/// passive tree of the game.
#[must_use]
pub const fn default_atlas_tree_version(game: Game) -> Option<&'static str> {
    match game {
        Game::Poe1 => Some("3_30"),
        Game::Poe2 => Some("1_0"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINS: &str = include_str!("../../../docs/upstream-pins.toml");

    /// The value of `key` in the pins section of `game`. An array can span several lines.
    fn pin(game: Game, key: &str) -> Option<String> {
        let header = format!("[{game}]");
        let mut lines = PINS
            .lines()
            .skip_while(|line| *line != header)
            .skip(1)
            .take_while(|line| !line.starts_with('['))
            .skip_while(|line| !line.starts_with(&format!("{key} =")));
        let mut value = lines.next()?.split_once('=')?.1.trim().to_owned();
        while value.starts_with('[') && !value.ends_with(']') {
            value.push_str(lines.next()?.trim());
        }
        Some(value)
    }

    #[test]
    fn default_tree_versions_match_the_upstream_pins() {
        for game in [Game::Poe1, Game::Poe2] {
            let quoted = format!("\"{}\"", default_tree_version(game));
            assert_eq!(pin(game, "target_tree"), Some(quoted.clone()));
            assert!(
                pin(game, "trees").is_some_and(|trees| trees.contains(&quoted)),
                "{game} exports its target tree"
            );
        }
    }

    /// A league bump of the passive tree that forgets the Atlas tree fails here, so the Atlas
    /// planner never stays on the tree of an older league. `PoE 1` pins a GGG export tag for the
    /// Atlas tree, and `PoE 2` pins the bare version that the game client holds.
    #[test]
    fn default_atlas_trees_follow_the_target_trees() {
        for (game, entry_end) in [(Game::Poe1, "="), (Game::Poe2, "\"")] {
            let target = default_tree_version(game);
            assert_eq!(default_atlas_tree_version(game), Some(target));
            let entry = format!("\"{target}{entry_end}");
            assert!(
                pin(game, "atlas_trees").is_some_and(|entries| entries.contains(&entry)),
                "atlas_trees pins the {game} target tree {target}"
            );
        }
    }
}
