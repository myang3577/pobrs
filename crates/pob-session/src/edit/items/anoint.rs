//! The notables of the Anoint Item dialog.

use pob_core::Game;

use crate::views::items::crafting::anoint::{AnointOption, anoint_notables};
use crate::{BuildSession, SessionError};

impl BuildSession {
    /// Lists the notables of the passive tree of the active build of `game` that an item can be
    /// anointed with, sorted by name. Empty when the game data is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the tree version is missing.
    pub fn anoint_notables(&self, game: Game) -> Result<Vec<AnointOption>, SessionError> {
        Ok(self
            .with_game_tree(game, |_, tree| anoint_notables(&tree.nodes))?
            .unwrap_or_default())
    }
}
