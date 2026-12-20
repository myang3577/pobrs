//! The pointed notable of the Anoint Item dialog: the card of the item with that anoint and its
//! stat changes (upstream `ItemsTabClass:AppendAnointTooltip`), and Mod+C, which copies its name.

use gpui::{ClipboardItem, Context, KeyDownEvent, Window};

use super::AnointDialog;
use crate::actions::in_text_control;
use crate::widgets::item_card::PreviewTarget;

impl AnointDialog {
    /// Marks notable `name` as pointed, or none, and shows the item with the pointed notable
    /// anointed. The card stays when the pointer leaves the list, so that the list, which the
    /// card makes narrower, does not move under the pointer.
    pub(super) fn hover(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.hovered.clone_from(&name);
        let Some(name) = name else {
            return;
        };
        if self.previewed.as_ref() == Some(&name) {
            return;
        }
        self.previewed = Some(name.clone());
        let (item_id, slot) = (self.target.item_id, self.target.slot);
        let task = self.session.read(cx).query(
            move |session| session.anoint_preview(item_id, slot, &name),
            cx,
        );
        self.hover_task = Some(cx.spawn(async move |dialog, cx| {
            let target = task.await.ok().and_then(|previews| {
                let raw = previews.texts.into_iter().flatten().next()?;
                let mut target = PreviewTarget::text(&raw);
                target.slot = previews.slot;
                Some(target)
            });
            let _ = dialog.update(cx, |dialog, cx| dialog.show_preview(target.as_ref(), cx));
        }));
    }

    /// Removes the card of the item with a pointed notable.
    pub(super) fn clear_preview(&mut self, cx: &mut Context<Self>) {
        self.previewed = None;
        self.hover_task = None;
        self.show_preview(None, cx);
    }

    fn show_preview(&mut self, target: Option<&PreviewTarget>, cx: &mut Context<Self>) {
        let session = self.session.clone();
        self.hover_preview
            .set(target, &session, |d: &mut Self| &mut d.hover_preview, cx);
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
