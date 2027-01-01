//! Reads the item under the cursor: the game copies its text to the clipboard on `Ctrl+C`.

use std::time::Duration;

use gpui::{Context, Point};
use pob_core::Game;
use pob_session::database::EntryId;
use pob_session::views::items::clipboard::game_item::{GameItem, is_game_item_text};

use super::Overlay;
use super::card::CardContent;
use super::clipboard::restore_clipboard;
use super::input::Stroke;
use crate::widgets::context_menu::wiki::wiki_url;

/// The time between two looks at the clipboard.
pub(super) const COPY_INTERVAL: Duration = Duration::from_millis(25);

/// The notice for an item while the game data loads.
pub(super) const STILL_LOADING: &str = "pobrs is still loading. Try again in a moment.";

/// The number of looks at the clipboard, in which the game copies the item. The game copies
/// nothing when no item is under the cursor.
pub(super) const COPY_LOOKS: u32 = 20;

/// An item that the user pressed a key on.
pub(super) struct PointedItem {
    pub(super) item: GameItem,
    /// The cursor at the press of the key.
    pub(super) at: Point<f64>,
}

/// What the overlay does with an item. It gets `None` when no item is under the cursor.
type UseItem = fn(&mut Overlay, Game, Option<PointedItem>, &mut Context<Overlay>);

impl Overlay {
    /// Makes `game` copy the item under the cursor, restores the clipboard, and gives the item to
    /// `then`. It does nothing when the clipboard cannot be cleared: an item that the user copied
    /// before would look like the item under the cursor.
    pub(super) fn read_item(&mut self, game: Game, then: UseItem, cx: &mut Context<Self>) {
        let Some(at) = self.input.cursor() else {
            return;
        };
        let Some(saved) = self.borrow_clipboard("", cx) else {
            return;
        };
        self.input.send(&[Stroke::CopyItem]);
        self.work = Some(cx.spawn(async move |overlay, cx| {
            let mut copied = String::new();
            for _ in 0..COPY_LOOKS {
                cx.background_executor().timer(COPY_INTERVAL).await;
                let text = overlay.update(cx, |overlay, cx| overlay.clipboard_text(cx));
                copied = text.ok().flatten().unwrap_or_default();
                if is_game_item_text(&copied) {
                    break;
                }
            }
            restore_clipboard(&overlay, saved, is_game_item_text, cx).await;
            let _ = overlay.update(cx, |overlay, cx| {
                overlay.work = None;
                let item = overlay.sessions.read_game_item(game, &copied);
                let item = item.map(|item| PointedItem { item, at });
                then(overlay, game, item, cx);
            });
        }));
    }

    /// Opens the wiki page of `item` in the browser.
    pub(super) fn open_wiki(
        &mut self,
        game: Game,
        item: Option<PointedItem>,
        cx: &mut Context<Self>,
    ) {
        match item {
            Some(PointedItem { item, .. }) => cx.open_url(&wiki_url(game, item.wiki_page())),
            None => self.open_card(CardContent::Notice("No item under the cursor"), cx),
        }
    }

    /// Opens `item` in the Database, in the app over the game.
    pub(super) fn open_in_database(
        &mut self,
        game: Game,
        item: Option<PointedItem>,
        cx: &mut Context<Self>,
    ) {
        // The user can go to another window during the read of the item.
        if self.focused_game() != Some(game) {
            return;
        }
        let Some(PointedItem { item, .. }) = item else {
            // A price check can stay open while the cursor is not on its item.
            match self.shown_price(cx) {
                Some(CardContent::Price { item, .. }) => {
                    self.open_entry(game, item.entry().cloned(), cx);
                }
                _ => self.open_card(CardContent::Notice("No item under the cursor"), cx),
            }
            return;
        };
        match self.sessions.item_entry(game, &item) {
            Ok(entry) => self.open_entry(game, entry, cx),
            Err(_) => self.open_card(CardContent::Notice(STILL_LOADING), cx),
        }
    }

    /// Opens `entry` of the Database in the app over `game`.
    pub(super) fn open_entry(
        &mut self,
        game: Game,
        entry: Option<EntryId>,
        cx: &mut Context<Self>,
    ) {
        match entry {
            Some(entry) => self.open_app(game, Some(entry), cx),
            None => self.open_card(CardContent::Notice("This item isn't in the Database"), cx),
        }
    }
}
