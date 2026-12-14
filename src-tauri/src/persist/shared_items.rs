//! Tauri commands for the items that all builds of a game share.

use pob_app::AppError;
use pob_core::Game;
use pob_core::build_xml::RawItem;
use serde::Serialize;
use tauri::State;

use crate::build_view::item_views::item_title;
use crate::{BuildView, DesktopState, run_blocking};

/// A shared item, as the UI receives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SharedItemView {
    pub(crate) id: u32,
    pub(crate) title: String,
    pub(crate) raw: String,
}

impl DesktopState {
    /// The game of the active build.
    fn shared_game(&self) -> Result<Game, String> {
        let state = self.lock()?;
        Ok(state
            .active_build()
            .map_or_else(|| state.active_game(), |doc| doc.game))
    }

    fn shared_item_views(&self, game: Game) -> Result<Vec<SharedItemView>, String> {
        let items = self
            .shared_items
            .list(game)
            .map_err(|err| err.to_string())?;
        Ok(items
            .into_iter()
            .map(|item| SharedItemView {
                id: item.id,
                title: item_title(&item.text),
                raw: item.text,
            })
            .collect())
    }

    /// Lists the shared items of the game of the active build.
    pub(crate) fn list_shared_items(&self) -> Result<Vec<SharedItemView>, String> {
        self.shared_item_views(self.shared_game()?)
    }

    /// Adds a copy of an item of the active build to the shared items.
    pub(crate) fn share_item(&self, item_id: u32) -> Result<Vec<SharedItemView>, String> {
        let (game, item) = {
            let state = self.lock()?;
            let doc = state
                .active_build()
                .ok_or_else(|| AppError::NoActiveBuild.to_string())?;
            let item = doc.items.iter().find(|item| item.id == item_id).cloned();
            (doc.game, item)
        };
        let item = item.ok_or_else(|| format!("item {item_id} not found in the active build"))?;
        self.shared_items
            .add(game, &item)
            .map_err(|err| err.to_string())?;
        self.shared_item_views(game)
    }

    /// Adds an item from raw text (such as a catalog item dragged to the shared list) to the
    /// shared items of the active game.
    pub(crate) fn share_item_text(&self, raw_text: &str) -> Result<Vec<SharedItemView>, String> {
        let trimmed = raw_text.trim();
        if trimmed.is_empty() {
            return Err("item text is empty".to_owned());
        }
        let game = self.shared_game()?;
        let item = RawItem {
            text: trimmed.to_owned(),
            ..RawItem::default()
        };
        self.shared_items
            .add(game, &item)
            .map_err(|err| err.to_string())?;
        self.shared_item_views(game)
    }

    /// Adds a copy of a shared item to the active build.
    pub(crate) fn add_shared_item(&self, id: u32) -> Result<BuildView, String> {
        let items = self
            .shared_items
            .list(self.shared_game()?)
            .map_err(|err| err.to_string())?;
        let item = items
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| format!("shared item {id} not found"))?;
        self.edit(|state| state.add_item_copy(item))
    }

    /// Removes a shared item. The copies in builds stay.
    pub(crate) fn delete_shared_item(&self, id: u32) -> Result<Vec<SharedItemView>, String> {
        let game = self.shared_game()?;
        self.shared_items
            .remove(game, id)
            .map_err(|err| err.to_string())?;
        self.shared_item_views(game)
    }
}

#[tauri::command]
pub(crate) async fn list_shared_items(
    state: State<'_, DesktopState>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, DesktopState::list_shared_items).await
}

#[tauri::command]
pub(crate) async fn share_item(
    item_id: u32,
    state: State<'_, DesktopState>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.share_item(item_id)).await
}

#[tauri::command]
pub(crate) async fn share_item_text(
    raw_text: String,
    state: State<'_, DesktopState>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.share_item_text(&raw_text)).await
}

#[tauri::command]
pub(crate) async fn add_shared_item(
    id: u32,
    state: State<'_, DesktopState>,
) -> Result<BuildView, String> {
    run_blocking(state, move |desktop| desktop.add_shared_item(id)).await
}

#[tauri::command]
pub(crate) async fn delete_shared_item(
    id: u32,
    state: State<'_, DesktopState>,
) -> Result<Vec<SharedItemView>, String> {
    run_blocking(state, move |desktop| desktop.delete_shared_item(id)).await
}
