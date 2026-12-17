//! The items that all builds of a game share.

use crate::WorkbenchError;

use pob_app::AppError;
use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde::Serialize;

use crate::views::items::item_name;
use crate::{BuildView, Workbench};

/// An item in the shared library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SharedItemView {
    /// ID of the item in the shared library.
    pub id: u32,
    /// Display name of the item.
    pub name: String,
    /// Complete item text.
    pub raw: String,
}

impl Workbench {
    /// The game of the active build.
    fn shared_game(&self) -> Result<Game, WorkbenchError> {
        let state = self.lock()?;
        Ok(state
            .active_build()
            .map_or_else(|| state.active_game(), |doc| doc.game))
    }

    fn shared_item_views(&self, game: Game) -> Result<Vec<SharedItemView>, WorkbenchError> {
        let items = self.shared_items.list(game)?;
        Ok(items
            .into_iter()
            .map(|item| SharedItemView {
                id: item.id,
                name: item_name(&item.text),
                raw: item.text,
            })
            .collect())
    }

    /// Lists the shared items of the game of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_shared_items(&self) -> Result<Vec<SharedItemView>, WorkbenchError> {
        self.shared_item_views(self.shared_game()?)
    }

    /// Adds a copy of an item of the active build to the shared items.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn share_item(&self, item_id: u32) -> Result<Vec<SharedItemView>, WorkbenchError> {
        let (game, item) = {
            let state = self.lock()?;
            let doc = state.active_build().ok_or(AppError::NoActiveBuild)?;
            let item = doc.items.iter().find(|item| item.id == item_id).cloned();
            (doc.game, item)
        };
        let item = item.ok_or_else(|| AppError::NotFound(format!("item {item_id}")))?;
        self.shared_items.add(game, &item)?;
        self.shared_item_views(game)
    }

    /// Adds an item from raw text (such as a catalog item dragged to the shared list) to the
    /// shared items of the active game.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn share_item_text(&self, raw_text: &str) -> Result<Vec<SharedItemView>, WorkbenchError> {
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            return Err(WorkbenchError::EmptyItemText);
        }
        let game = self.shared_game()?;
        let item = RawItem {
            text: trimmed.to_owned(),
            ..RawItem::default()
        };
        self.shared_items.add(game, &item)?;
        self.shared_item_views(game)
    }

    /// Adds a copy of a shared item to the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_shared_item(&self, id: u32) -> Result<BuildView, WorkbenchError> {
        let items = self.shared_items.list(self.shared_game()?)?;
        let item = items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| WorkbenchError::SharedItemMissing(id))?;
        self.edit(|state| state.add_item_copy(item))
    }

    /// Removes a shared item. The copies in builds stay.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn delete_shared_item(&self, id: u32) -> Result<Vec<SharedItemView>, WorkbenchError> {
        let game = self.shared_game()?;
        self.shared_items.remove(game, id)?;
        self.shared_item_views(game)
    }
}
