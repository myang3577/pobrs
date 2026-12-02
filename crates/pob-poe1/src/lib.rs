//! Path of Exile 1 calculation engine and game rules.

pub mod calc;
pub mod item;
pub mod mod_parser;

use pob_core::{Game, GameInfo};

/// Target passive skill tree version for `PoE` 1 bring-up.
pub const TARGET_TREE_VERSION: &str = "3_30";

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
            target_tree_version: TARGET_TREE_VERSION.to_owned(),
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
        assert_eq!(info.target_tree_version, "3_30");
    }
}
