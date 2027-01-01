//! Reads the item under the cursor: the game copies its text to the clipboard on `Ctrl+C`.

use std::time::Duration;

use gpui::{Context, Point};
use pob_core::Game;
use pob_session::views::items::clipboard::game_item::{GameItem, is_game_item_text};

use super::Overlay;
use super::card::CardContent;
use super::clipboard::restore_clipboard;
use super::input::Stroke;
use crate::widgets::context_menu::wiki::wiki_url;

/// The time between two looks at the clipboard.
pub(super) const COPY_INTERVAL: Duration = Duration::from_millis(25);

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
}
