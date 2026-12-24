//! What the crafting tool keeps in the user settings: prices, assumptions, and plans.

mod plan;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use pob_core::Game;
use pob_craft::method::Assumptions;
use serde::{Deserialize, Serialize};

pub use plan::{MissingBase, RestoredPlan, SavedPlan};

use super::prices::PriceTable;
use crate::{BuildSession, SessionError};

/// The saved crafting state of one game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedCrafting {
    /// The league whose prices the user looks at.
    pub league: Option<String>,
    /// The prices of each league.
    pub prices: BTreeMap<String, PriceTable>,
    /// The assumptions of the user. `None` gives each count the same chance.
    pub assumptions: Option<Assumptions>,
    /// The plans.
    pub plans: Vec<SavedPlan>,
}

/// The saved crafting state of both games.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CraftingSettings {
    poe1: SavedCrafting,
    poe2: SavedCrafting,
}

impl CraftingSettings {
    /// Whether the user saved nothing.
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) const fn of(&self, game: Game) -> &SavedCrafting {
        match game {
            Game::Poe1 => &self.poe1,
            Game::Poe2 => &self.poe2,
        }
    }

    pub(crate) const fn of_mut(&mut self, game: Game) -> &mut SavedCrafting {
        match game {
            Game::Poe1 => &mut self.poe1,
            Game::Poe2 => &mut self.poe2,
        }
    }
}

impl BuildSession {
    /// The saved crafting state of `game`.
    #[must_use]
    pub fn saved_crafting(&self, game: Game) -> SavedCrafting {
        self.settings.crafting(game)
    }

    /// Changes the saved crafting state of `game` and writes the settings file.
    ///
    /// # Errors
    ///
    /// Returns an error if the settings file cannot be written.
    pub fn update_saved_crafting(
        &self,
        game: Game,
        change: impl FnOnce(&mut SavedCrafting),
    ) -> Result<(), SessionError> {
        self.settings
            .update_crafting(game, change)
            .map_err(SessionError::WriteSettings)
    }
}
