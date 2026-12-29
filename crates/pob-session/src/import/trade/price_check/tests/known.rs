//! Tests for the items that the data of pobrs does not have.

use std::fs;

use pob_core::Game;
use pob_fixtures::{DesktopFixture, workspace_data_dir};

use super::{TestResult, fixtures};
use crate::Sessions;
use crate::assets::AssetStore;

/// Sessions with the shipped data.
pub(super) fn sessions(folder: &DesktopFixture) -> Sessions {
    let sessions = Sessions::new(folder.root(), AssetStore::default());
    for game in [Game::Poe1, Game::Poe2] {
        sessions.assets().set_data_dir(game, &workspace_data_dir());
    }
    sessions.load_game_data(&Ok(workspace_data_dir()));
    sessions
}

/// Whether the data lacks the item `text`.
fn lacks(sessions: &Sessions, game: Game, text: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let item = sessions.read_game_item(game, text).ok_or("not an item")?;
    Ok(sessions.lacks_game_item(game, &item))
}

#[test]
fn the_data_has_each_item_of_the_fixtures() -> TestResult {
    let folder = DesktopFixture::new("known_items")?;
    let sessions = sessions(&folder);
    for game in [Game::Poe1, Game::Poe2] {
        for file in fs::read_dir(fixtures().join(game.to_string()))? {
            let path = file?.path();
            // The game now has another name for the gem of this text.
            if path.ends_with("poe2/gem.txt") {
                continue;
            }
            let text = fs::read_to_string(&path)?;
            assert!(!lacks(&sessions, game, &text)?, "{}", path.display());
        }
    }
    Ok(())
}

#[test]
fn an_item_with_an_unknown_name_is_new() -> TestResult {
    let folder = DesktopFixture::new("new_items")?;
    let sessions = sessions(&folder);
    for (game, class, rarity, names, is_new) in [
        (Game::Poe1, "Rings", "Rare", "Gale Loop\nRuby Ring", false),
        (Game::Poe1, "Rings", "Rare", "Gale Loop\nMoon Ring", true),
        (Game::Poe1, "Boots", "Normal", "Two-Toned Boots", false),
        (
            Game::Poe1,
            "Two Hand Maces",
            "Unique",
            "Mj\u{f6}lner\nGavel",
            false,
        ),
        // The data has these names without accents.
        (
            Game::Poe1,
            "Staves",
            "Rare",
            "Gale Loop\nMaelstr\u{f6}m Staff",
            false,
        ),
        (
            Game::Poe2,
            "Support Gems",
            "Gem",
            "M\u{f3}rrigan's Insight",
            false,
        ),
        (
            Game::Poe1,
            "Belts",
            "Unique",
            "New Belt\nLeather Belt",
            true,
        ),
        (
            Game::Poe1,
            "Support Gems",
            "Gem",
            "Awakened Enlighten Support",
            false,
        ),
        (Game::Poe1, "Support Gems", "Gem", "Newest Support", true),
        (
            Game::Poe2,
            "Bows",
            "Magic",
            "Shocking Rider Bow of Radiance",
            false,
        ),
        (
            Game::Poe2,
            "Bows",
            "Magic",
            "Shocking Moon Bow of Radiance",
            true,
        ),
        (
            Game::Poe2,
            "Stackable Currency",
            "Currency",
            "Divine Orb",
            false,
        ),
        (
            Game::Poe2,
            "Stackable Currency",
            "Currency",
            "Orb of Tomorrow",
            true,
        ),
        // The data does not have all items of these kinds.
        (
            Game::Poe1,
            "Stackable Currency",
            "Currency",
            "Orb of Tomorrow",
            false,
        ),
        (Game::Poe1, "Charms", "Magic", "New Charm", false),
        (Game::Poe2, "New Class", "Normal", "New Item", false),
    ] {
        let text = format!("Item Class: {class}\nRarity: {rarity}\n{names}\n--------\n");
        assert_eq!(lacks(&sessions, game, &text)?, is_new, "{names}");
    }
    Ok(())
}
