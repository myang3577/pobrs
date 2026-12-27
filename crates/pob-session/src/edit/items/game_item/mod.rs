//! What an item that the user copied in the game changes in the open build.

#[cfg(test)]
mod tests;

use pob_build::{ComparedItem, ItemComparison};
use pob_core::Game;

use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};
use crate::{BuildSession, SessionError};

impl BuildSession {
    /// The stat changes of `item`, which the user copied in `game`, in the first place of
    /// [`Self::compare_item`]. It calculates outside the session lock: call it off the UI thread.
    ///
    /// `None` when the active build is of the other game or empty, when the build cannot use the
    /// item, and when the item changes no stat. A normal item is a crafting base, so it has none.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails.
    pub fn compare_game_item(
        &self,
        game: Game,
        item: &GameItem,
    ) -> Result<Option<ItemComparison>, SessionError> {
        if !has_known_mods(item) {
            return Ok(None);
        }
        let snapshot = {
            let state = self.lock()?;
            // The slots take each item whose base is not in the game data, such as a map.
            let has_base = state
                .game_data_shared(game)
                .is_some_and(|data| data.data.base_by_name(&item.base_type).is_some());
            if state.active_game() != game || state.is_empty_build() || !has_base {
                return Ok(None);
            }
            state.item_comparison_snapshot(&ComparedItem::Text(item.text.clone()), None)?
        };
        let best = snapshot.compute()?.into_iter().next();
        Ok(best.filter(|comparison| !comparison.deltas.is_empty()))
    }
}

fn has_known_mods(item: &GameItem) -> bool {
    let has_mods = matches!(
        item.rarity,
        GameItemRarity::Magic | GameItemRarity::Rare | GameItemRarity::Unique
    );
    // `PoE` 2 adds the tier of the item to this line.
    has_mods
        && !item
            .text
            .lines()
            .any(|line| line == "Unidentified" || line.starts_with("Unidentified (Tier "))
}
