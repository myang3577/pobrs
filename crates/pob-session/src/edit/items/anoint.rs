//! The notables of the Anoint Item dialog and the item with a candidate anoint.

use pob_build::ItemAffixPreviews;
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

    /// The text of item `item_id` with anoint number `slot` (zero-based) set to `notable`, and
    /// the slot that compares it: the hover compare of the Anoint Item dialog.
    ///
    /// # Errors
    ///
    /// Returns an error if the build, the item, or the game data is unavailable.
    pub fn anoint_preview(
        &self,
        item_id: u32,
        slot: usize,
        notable: &str,
    ) -> Result<ItemAffixPreviews, SessionError> {
        self.lock()?
            .anoint_previews(item_id, slot, &[notable.to_owned()])
            .map_err(SessionError::from)
    }
}
