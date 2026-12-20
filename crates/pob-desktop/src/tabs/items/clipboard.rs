//! The shortcuts of the Items tab: copy and paste of item text, `E` over a slot, and the search
//! of the item database. The shell sends them here while the tab shows.

use gpui::{ClipboardItem, Context, Window};
use pob_session::views::items::clipboard::{
    item_display_name, looks_like_item_text, normalize_item_text,
};

use super::ItemsTab;
use super::actions::OpenHoveredItem;
use super::hover::HoverPlace;
use crate::session::SessionController;

impl ItemsTab {
    /// Copies the hovered item, else the display item, like the `PoB` item lists (Mod+C).
    pub fn copy_item(&mut self, cx: &mut Context<Self>) {
        let display = self
            .build(cx)
            .and_then(|build| build.display_item.as_ref().map(|item| item.raw.clone()));
        if let Some(raw) = self.hover.copy_target().or(display) {
            self.copy_text(raw, cx);
        }
    }

    /// Copies the item text `raw` and tells which item it copied.
    pub(super) fn copy_text(&mut self, raw: String, cx: &mut Context<Self>) {
        self.clipboard_status = Some(format!("Copied item: {}", item_display_name(&raw)));
        cx.write_to_clipboard(ClipboardItem::new_string(raw));
        cx.notify();
    }

    /// Shows the item `text` of the clipboard as the display item (Mod+V).
    pub fn paste_item(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.build(cx).is_none() {
            return;
        }
        if !looks_like_item_text(text) {
            self.clipboard_status = Some("Pasted text is not a Path of Exile item.".to_owned());
            cx.notify();
            return;
        }
        let raw = normalize_item_text(text);
        self.clipboard_status = Some(format!("Pasted item: {}", item_display_name(&raw)));
        self.open_item_text(raw, cx);
        cx.notify();
    }

    /// Opens the item of the slot under the pointer (upstream `E`).
    pub fn open_hovered_item(
        &mut self,
        _: &OpenHoveredItem,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((place, ..)) = &self.hover.place else {
            return;
        };
        let Some(build) = self.build(cx) else {
            return;
        };
        let id = match place {
            HoverPlace::Slot(slot) => build.items.iter().find(|i| i.slot == *slot).map(|i| i.id),
            HoverPlace::Socket(node) => build
                .jewel_sockets
                .iter()
                .find(|s| s.node_id == *node)
                .and_then(|s| s.item_id),
            HoverPlace::Pool(_) | HoverPlace::Shared(_) => None,
        };
        if let Some(id) = id {
            self.open_build_item(id, cx);
        }
    }

    /// Shows or hides the stat changes of the item previews.
    pub fn toggle_item_diffs(&mut self, cx: &mut Context<Self>) {
        self.session
            .update(cx, SessionController::toggle_item_stat_differences);
        self.refresh_previews(cx);
        cx.notify();
    }

    /// Focuses the search field of the item database (Mod+F).
    pub fn find_in_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.database
            .update(cx, |database, cx| database.focus_search(window, cx));
    }
}
