//! The buttons of the display item: "Create custom..." while no item is open; Add to build or
//! Save, Edit..., and Cancel of the open item; and the row of item dialogs (Enchant, Corrupt, and
//! Add Implicit).

use gpui::{AppContext, Context, Div, ParentElement, Styled, Window, div, px};
use pob_workbench::Workbench;
use pob_workbench::views::DisplayItemView;
use pob_workbench::views::items::mod_dialogs::{ItemDialogButton, dialog_buttons};
use rubigo::{Button, Theme};

use super::super::ItemsTab;
use super::super::dialogs::{CorruptDialog, EnchantDialog, ImplicitDialog, ItemTextDialog};
use super::super::hover::tagged;
use crate::widgets::colors;

/// A button with a debug selector of its `id`.
fn button(
    id: String,
    label: &'static str,
    disabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    tagged(
        id.clone(),
        Button::new(gpui::SharedString::from(id), label)
            .disabled(disabled)
            .on_click(on_click),
    )
}

impl ItemsTab {
    /// "Create custom..." while no item is open.
    pub(super) fn render_create_row(&self, cx: &mut Context<Self>) -> Div {
        let no_build = self.build(cx).is_none();
        div().flex().items_end().gap(px(12.)).child(button(
            "display-create".to_owned(),
            "Create custom...",
            no_build,
            cx.listener(|tab, _, window, cx| tab.open_text_dialog(None, window, cx)),
        ))
    }

    /// Add to build or Save, Edit..., and Cancel of the open item.
    pub(super) fn render_display_buttons(
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let save_label = if item.saved_id.is_some() {
            "Save"
        } else {
            "Add to build"
        };
        let raw = item.raw.clone();
        div()
            .flex()
            .gap(px(12.))
            .child(button(
                "display-save".to_owned(),
                save_label,
                busy,
                cx.listener(|tab, _, _, cx| tab.save_display_item(cx)),
            ))
            .child(button(
                "display-edit".to_owned(),
                "Edit...",
                busy,
                cx.listener(move |tab, _, window, cx| {
                    tab.open_text_dialog(Some(&raw), window, cx);
                }),
            ))
            .child(button(
                "display-cancel".to_owned(),
                "Cancel",
                busy,
                cx.listener(|tab, _, _, cx| tab.close_display_item(cx)),
            ))
    }

    /// The controls of the open item: the row of item dialogs, when the item has one.
    pub(super) fn render_item_controls(
        &self,
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let buttons = dialog_buttons(&item.craft_state);
        if buttons.is_empty() {
            return None;
        }
        let store = self.store.read(cx);
        let loaded = store.is_data_loaded(store.active_game());
        let item_id = item.id;
        let row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(7.))
            .children(buttons.into_iter().map(|kind| {
                button(
                    format!("display-dialog-{}", kind.label()),
                    kind.label(),
                    busy || !loaded,
                    cx.listener(move |tab, _, window, cx| {
                        tab.open_item_dialog(kind, item_id, window, cx);
                    }),
                )
            }));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .border_1()
                .border_color(colors::border())
                .bg(Theme::get(cx).colors.surface)
                .child(row),
        )
    }

    /// Opens the item text dialog of display item text `raw`, or of a new item.
    fn open_text_dialog(&mut self, raw: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let dialog = cx.new(|cx| ItemTextDialog::new(store, raw, window, cx));
        self.open_dialog(dialog, cx);
    }

    /// Opens the dialog of `kind` for display item `item_id`.
    fn open_item_dialog(
        &mut self,
        kind: ItemDialogButton,
        item_id: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        match kind {
            ItemDialogButton::Enchant(slot) => {
                let dialog = cx.new(|cx| EnchantDialog::new(store, item_id, slot, cx));
                self.open_dialog(dialog, cx);
            }
            ItemDialogButton::Corrupt => {
                let game = store.read(cx).active_game();
                let dialog = cx.new(|cx| CorruptDialog::new(store, item_id, game, cx));
                self.open_dialog(dialog, cx);
            }
            ItemDialogButton::AddImplicit => {
                let dialog = cx.new(|cx| ImplicitDialog::new(store, item_id, window, cx));
                self.open_dialog(dialog, cx);
            }
        }
    }

    /// Saves the open item to the build: Save replaces its build item, Add to build adds it.
    fn save_display_item(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |store, cx| {
            store.run_edit(Workbench::save_display_item, cx);
        });
    }

    /// Closes the open item and drops its edits.
    fn close_display_item(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |store, cx| {
            store.run_edit(Workbench::close_display_item, cx);
        });
    }
}
