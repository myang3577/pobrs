//! The items that all builds of a game share.

use crate::SessionError;

use pob_build::BuildError;
use pob_core::Game;
use pob_core::build_xml::RawItem;

use crate::views::items::item_name;
use crate::{BuildSession, BuildView, Library};

/// An item in the shared library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedItemView {
    /// ID of the item in the shared library.
    pub id: u32,
    /// Display name of the item.
    pub name: String,
    /// Complete item text.
    pub raw: String,
}

impl Library {
    /// The shared items of a game, with all their data.
    fn shared_item_list(&self, game: Game) -> Result<Vec<RawItem>, BuildError> {
        self.lock_shared_files().items.list(game)
    }

    /// Lists the shared items of a game.
    fn shared_item_views(&self, game: Game) -> Result<Vec<SharedItemView>, SessionError> {
        Ok(self
            .shared_item_list(game)?
            .into_iter()
            .map(|item| SharedItemView {
                id: item.id,
                name: item_name(&item.text),
                raw: item.text,
            })
            .collect())
    }

    /// Adds a copy of an item to the shared items of a game, then lists them.
    fn add_shared_item(
        &self,
        game: Game,
        item: &RawItem,
    ) -> Result<Vec<SharedItemView>, SessionError> {
        {
            let mut files = self.lock_shared_files();
            let files = &mut *files;
            files.items.add(
                game,
                std::slice::from_ref(item),
                false,
                files.item_ids.entry(game).or_default(),
            )?;
        }
        self.shared_item_views(game)
    }

    /// Removes a shared item of a game, then lists the shared items.
    fn remove_shared_item(&self, game: Game, id: u32) -> Result<Vec<SharedItemView>, SessionError> {
        {
            let mut files = self.lock_shared_files();
            let files = &mut *files;
            files
                .items
                .remove(game, id, files.item_ids.entry(game).or_default())?;
        }
        self.shared_item_views(game)
    }
}

impl BuildSession {
    /// The game of the active build.
    fn shared_game(&self) -> Result<Game, SessionError> {
        let state = self.lock()?;
        Ok(state
            .active_build()
            .map_or_else(|| state.active_game(), |doc| doc.game))
    }

    /// Lists the shared items of the game of the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_shared_items(&self) -> Result<Vec<SharedItemView>, SessionError> {
        self.library.shared_item_views(self.shared_game()?)
    }

    /// Adds a copy of an item of the active build to the shared items.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn share_item(&self, item_id: u32) -> Result<Vec<SharedItemView>, SessionError> {
        let (game, item) = {
            let state = self.lock()?;
            let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
            let item = doc.items.iter().find(|item| item.id == item_id).cloned();
            (doc.game, item)
        };
        let item = item.ok_or_else(|| BuildError::NotFound(format!("item {item_id}")))?;
        self.library.add_shared_item(game, &item)
    }

    /// Adds an item from raw text (such as a catalog item dragged to the shared list) to the
    /// shared items of the active game.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn share_item_text(&self, raw_text: &str) -> Result<Vec<SharedItemView>, SessionError> {
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            return Err(SessionError::EmptyItemText);
        }
        let game = self.shared_game()?;
        let item = RawItem {
            text: trimmed.to_owned(),
            ..RawItem::default()
        };
        self.library.add_shared_item(game, &item)
    }

    /// Adds a copy of a shared item to the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_shared_item(&self, id: u32) -> Result<BuildView, SessionError> {
        let items = self.library.shared_item_list(self.shared_game()?)?;
        let item = items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| SessionError::SharedItemMissing(id))?;
        self.edit(|state| state.add_item_copy(item))
    }

    /// Removes a shared item. The copies in builds stay.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn delete_shared_item(&self, id: u32) -> Result<Vec<SharedItemView>, SessionError> {
        let game = self.shared_game()?;
        self.library.remove_shared_item(game, id)
    }
}
