//! Path of Exile 2 calculation engine and game rules.

pub mod calc;
pub mod item;
pub mod mod_parser;

use pob_core::{Game, GameInfo};

/// Target passive skill tree version for `PoE` 2 bring-up.
pub const TARGET_TREE_VERSION: &str = "0_5";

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
            target_tree_version: TARGET_TREE_VERSION.to_owned(),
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
        assert_eq!(info.target_tree_version, "0_5");
    }
}
