//! What an item that the user copied in the game changes in the open build.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;

use pob_build::{CancelToken, ItemComparison, ItemComparisonSnapshot};
use pob_core::Game;

use crate::views::items::clipboard::game_item::{GameItem, GameItemRarity};
use crate::{BuildSession, SessionError, SessionKind, Sessions};

impl Sessions {
    /// The stat changes of `item`, which the user copied in `game`, in the open build of `game`:
    /// the build of the last used window, or else of another one. The window can show the other
    /// game. Call it off the UI thread. `None` when no window has a build that can use the item,
    /// and when the item changes no stat. A normal item is a crafting base, so it has none.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the build fails or `cancel` stops it.
    pub fn compare_game_item(
        &self,
        game: Game,
        item: &GameItem,
        cancel: &CancelToken,
    ) -> Result<Option<ItemComparison>, SessionError> {
        let mut windows = self.list();
        windows.retain(|entry| entry.kind == SessionKind::Window);
        windows.sort_by_key(|entry| Reverse(entry.focused));
        for window in windows {
            if let Some(session) = self.get(&window.id)
                && let Some(snapshot) = session.game_item_comparison(game, item)?
            {
                return best_change(&snapshot, cancel);
            }
        }
        Ok(None)
    }
}

impl BuildSession {
    /// Copies the build of `game` for a comparison of `item`. `None` when the session has no such
    /// build or the build cannot use the item.
    fn game_item_comparison(
        &self,
        game: Game,
        item: &GameItem,
    ) -> Result<Option<ItemComparisonSnapshot>, SessionError> {
        if !has_known_mods(item) {
            return Ok(None);
        }
        let state = self.lock()?;
        // The slots take each item whose base is not in the game data.
        let has_base = state
            .game_data_shared(game)
            .is_some_and(|data| data.data.base_by_name(&item.base_type).is_some());
        Ok(has_base
            .then(|| state.game_item_comparison_snapshot(game, &item.text))
            .flatten())
    }
}

/// The change in the best place, when it changes a stat.
fn best_change(
    snapshot: &ItemComparisonSnapshot,
    cancel: &CancelToken,
) -> Result<Option<ItemComparison>, SessionError> {
    let best = snapshot.compute_until(cancel)?.into_iter().next();
    Ok(best.filter(|comparison| !comparison.deltas.is_empty()))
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
