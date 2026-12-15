//! Path of Exile 2 calculation engine and game rules.

pub mod calc;
pub mod item;
pub mod mod_parser;
pub mod stat_describer;

use pob_core::{Game, GameInfo};
use pob_data_gen::default_tree_version;

/// Upstream reference repository for `PoE` 2.
pub const UPSTREAM_REPO: &str = "PathOfBuildingCommunity/PathOfBuilding-PoE2";

/// Path of Exile 2 engine facade.
#[derive(Debug, Default)]
pub struct Poe2Engine;

impl Poe2Engine {
    /// Creates a new `PoE` 2 engine instance.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Returns static metadata for the `PoE` 2 target.
    #[must_use]
    pub fn info(&self) -> GameInfo {
        GameInfo {
            game: Game::Poe2,
            target_tree_version: default_tree_version(Game::Poe2).to_owned(),
            upstream_repo: UPSTREAM_REPO.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_expected_poe2_metadata() {
        let engine = Poe2Engine::new();
        let info = engine.info();
        assert_eq!(info.game, Game::Poe2);
    }
}
