//! The rename dialog of an atlas loadout.

use gpui::{
    AnyElement, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Styled,
    Subscription, Window, px,
};
use rubigo::{Button, Modal, TextInput, TextInputEvent};

use super::workspace::AtlasWorkspace;
use crate::dialogs::form_helpers::labeled_field;

/// The open rename dialog of a loadout.
pub(crate) struct LoadoutRename {
    pub(crate) index: usize,
    pub(crate) input: Entity<TextInput>,
    _subscription: Subscription,
}

impl AtlasWorkspace {
    /// Opens the rename dialog of the loadout at `index`.
    pub fn start_rename_loadout(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .controller
            .read(cx)
            .snapshot()
            .and_then(|snap| snap.tree.loadouts.get(index))
            .map(|loadout| loadout.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text(name, cx);
            input.select_all_text(cx);
            input
        });
        let subscription = cx.subscribe(&input, |this, _, event, cx| match event {
            TextInputEvent::Submit => this.submit_rename_loadout(cx),
            TextInputEvent::Cancel => this.close_dialog(cx),
            TextInputEvent::Change => cx.notify(),
        });
        self.rename = Some(LoadoutRename {
            index,
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// The name in the open rename dialog.
    #[must_use]
    pub fn rename_text(&self, cx: &gpui::App) -> Option<String> {
        let rename = self.rename.as_ref()?;
        Some(rename.input.read(cx).text().to_string())
    }

    /// Sets the name in the open rename dialog.
    pub fn set_rename_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(rename) = &self.rename {
            let text = text.to_owned();
            rename
                .input
                .update(cx, |input, cx| input.set_text(text, cx));
        }
    }

    /// Renames the loadout of the open rename dialog and closes it. An empty name keeps the
    /// dialog open.
    pub fn submit_rename_loadout(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = &self.rename else {
            return;
        };
        let name = rename.input.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let index = rename.index;
        self.rename = None;
        self.controller.update(cx, |controller, cx| {
            controller.rename_loadout(index, &name, cx);
        });
        cx.notify();
    }

    pub(super) fn render_rename(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let rename = self.rename.as_ref()?;
        let close = cx.entity().downgrade();
        let can_save = !rename.input.read(cx).text().trim().is_empty();
        Some(
            Modal::new("atlas-loadout-rename", "Rename loadout")
                .w(px(360.))
                .initial_focus(rename.input.focus_handle(cx))
                .on_close(move |_, cx| {
                    let _ = close.update(cx, AtlasWorkspace::close_dialog);
                })
                .child(labeled_field("Name:", rename.input.clone(), cx))
                .footer(
                    Button::new("atlas-loadout-rename-save", "Rename")
                        .primary()
                        .disabled(!can_save)
                        .on_click(cx.listener(|this, _, _, cx| this.submit_rename_loadout(cx))),
                )
                .footer(
                    Button::new("atlas-loadout-rename-cancel", "Cancel")
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                )
                .into_any_element(),
        )
    }
}
