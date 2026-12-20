//! The pointed notable of the Anoint Item dialog: the card of the item with that anoint and its
//! stat changes (upstream `ItemsTabClass:AppendAnointTooltip`), and Mod+C, which copies its name.

use gpui::{ClipboardItem, Context, KeyDownEvent, Window};

use super::AnointDialog;
use crate::actions::in_text_control;
use crate::widgets::item_card::ItemPreview;

impl AnointDialog {
    /// Marks notable `name` as pointed or clears it if it is still the pointed row, and shows
    /// the item with the pointed notable anointed. The card stays when the pointer leaves the
    /// list, so that the list, which the card makes narrower, does not move under the pointer.
    pub(super) fn hover(&mut self, name: &str, hovered: bool, cx: &mut Context<Self>) {
        if !hovered {
            if self.hovered.as_deref() == Some(name) {
                self.hovered = None;
            }
            return;
        }
        self.hovered = Some(name.to_owned());
        if self.previewed.as_deref() == Some(name) {
            return;
        }
        let name = name.to_owned();
        self.previewed = Some(name.clone());
        let (item_id, slot) = (self.target.item_id, self.target.slot);
        self.hover_task = Some(ItemPreview::show_first(
            &self.session,
            move |session| session.anoint_preview(item_id, slot, &name),
            |d: &mut Self| &mut d.hover_preview,
            cx,
        ));
    }

    /// Removes the card of the item with a pointed notable and clears the pointed state.
    pub(super) fn clear_preview(&mut self, cx: &mut Context<Self>) {
        self.hovered = None;
        self.previewed = None;
        self.hover_task = None;
        let session = self.session.clone();
        self.hover_preview
            .set(None, &session, |d: &mut Self| &mut d.hover_preview, cx);
        cx.notify();
    }

    /// Mod+C copies the name of the pointed notable, else outside the search field the name of
    /// the chosen notable.
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        let is_copy = (mods.control || mods.platform)
            && !mods.alt
            && !mods.shift
            && event.keystroke.key == "c";
        if !is_copy {
            return;
        }
        let selected = self
            .selected
            .as_deref()
            .filter(|_| !in_text_control(window));
        if let Some(name) = self.hovered.as_deref().or(selected) {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(name.to_owned()));
        }
    }
}
