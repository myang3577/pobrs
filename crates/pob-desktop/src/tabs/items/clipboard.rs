//! The shortcuts of the Gear page: copy and paste of item text, `E` over a slot, and the search
//! of the upgrades. The shell sends them here while the tab shows.

use gpui::{ClipboardItem, Context, Window};
use pob_session::views::items::clipboard::{
    item_display_name, looks_like_item_text, normalize_item_text,
};

use super::ItemsTab;
use super::actions::OpenHoveredItem;
use super::hover::HoverPlace;

impl ItemsTab {
    /// Copies the hovered item, else the open item, like the `PoB` item lists (Mod+C).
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

    /// Opens the item text of the clipboard in the editor.
    pub(super) fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        let text = cx.read_from_clipboard().and_then(|item| item.text());
        self.paste_item(&text.unwrap_or_default(), cx);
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
        let id = match place {
            HoverPlace::Slot(_) | HoverPlace::Socket(_) => {
                self.build_item_at(place, cx).map(|item| item.id)
            }
            HoverPlace::Pool(_) | HoverPlace::Shared(_) => None,
        };
        if let Some(id) = id {
            self.open_build_item(id, cx);
        }
    }

    /// Focuses the search field of the upgrades (Mod+F). The editor has none.
    pub fn find_upgrades(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_editing(cx) {
            self.upgrades
                .update(cx, |upgrades, cx| upgrades.focus_search(window, cx));
        }
    }
}
