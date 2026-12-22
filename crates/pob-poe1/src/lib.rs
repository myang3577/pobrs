//! Path of Exile 1 calculation engine and game rules.

pub mod calc;
pub mod item;
mod item_reminders;
pub mod mod_parser;
pub mod stat_describer;

use pob_core::{Game, GameInfo};
use pob_data_gen::default_tree_version;

/// Upstream reference repository for `PoE` 1.
pub const UPSTREAM_REPO: &str = "PathOfBuildingCommunity/PathOfBuilding";

/// Path of Exile 1 engine facade.
#[derive(Debug, Default)]
pub struct Poe1Engine;

impl Poe1Engine {
    /// Creates a new `PoE` 1 engine instance.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Returns static metadata for the `PoE` 1 target.
    #[must_use]
    pub fn info(&self) -> GameInfo {
        GameInfo {
            game: Game::Poe1,
            target_tree_version: default_tree_version(Game::Poe1).to_owned(),
            upstream_repo: UPSTREAM_REPO.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_expected_poe1_metadata() {
        let engine = Poe1Engine::new();
        let info = engine.info();
        assert_eq!(info.game, Game::Poe1);
    }
}
