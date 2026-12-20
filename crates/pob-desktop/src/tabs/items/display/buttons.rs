//! The buttons of the display item: "Craft item..." and "Create custom..." while no item is open;
//! Add to build or Save, Edit..., Cancel, and Buy similar of the open item; and the dialogs that
//! the controls of the open item open.

use gpui::{AppContext, Context, Div, ParentElement, Styled, Window, div, px};
use pob_session::BuildSession;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::anoint::ranks_anoints;
use pob_session::views::items::mod_dialogs::ItemDialogButton;
use rubigo::Button;

use super::super::ItemsTab;
use super::super::controls::ItemControlsEvent;
use super::super::dialogs::{
    AddModifierDialog, AnointDialog, AnointTarget, CorruptDialog, CraftItemDialog, CrucibleDialog,
    EnchantDialog, ImplicitDialog, ItemTextDialog,
};
use super::super::hover::tagged;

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
    /// "Craft item..." and "Create custom..." while no item is open.
    pub(super) fn render_create_row(&self, cx: &mut Context<Self>) -> Div {
        let no_build = self.build(cx).is_none();
        div()
            .flex()
            .items_end()
            .gap(px(12.))
            .child(button(
                "display-craft".to_owned(),
                "Craft item...",
                no_build,
                cx.listener(|tab, _, window, cx| {
                    let session = tab.session.clone();
                    let kept = tab.craft_choice.clone();
                    let dialog = cx.new(|cx| CraftItemDialog::new(session, kept, window, cx));
                    tab.open_dialog(dialog, window, cx);
                }),
            ))
            .child(button(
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
        let similar = (item.raw.clone(), item.equipped_slot.clone());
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
            .child(button(
                "display-buy-similar".to_owned(),
                "Buy similar",
                busy,
                cx.listener(move |tab, _, window, cx| {
                    let (raw, slot) = similar.clone();
                    tab.open_buy_similar(raw, slot, window, cx);
                }),
            ))
    }

    /// Opens the item text dialog of display item text `raw`, or of a new item.
    fn open_text_dialog(&mut self, raw: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let dialog = cx.new(|cx| ItemTextDialog::new(session, raw, window, cx));
        self.open_dialog(dialog, window, cx);
    }

    /// Opens the item text dialog of the display item.
    pub(in crate::tabs::items) fn edit_display_text(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self
            .build(cx)
            .and_then(|build| build.display_item.as_ref())
            .map(|item| item.raw.clone());
        if let Some(raw) = raw {
            self.open_text_dialog(Some(&raw), window, cx);
        }
    }

    /// Opens the dialog that the controls of the display item ask for.
    pub(super) fn on_controls_event(
        &mut self,
        event: &ItemControlsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.build(cx).and_then(|build| build.display_item.clone()) else {
            return;
        };
        let session = self.session.clone();
        match *event {
            ItemControlsEvent::Dialog(kind) => self.open_item_dialog(kind, &item, window, cx),
            ItemControlsEvent::AddModifier { crafted } => {
                let dialog =
                    cx.new(|cx| AddModifierDialog::new(session, item.id, crafted, window, cx));
                self.open_dialog(dialog, window, cx);
            }
            ItemControlsEvent::Crucible => {
                let dialog = cx.new(|cx| CrucibleDialog::new(session, item.id, cx));
                self.open_dialog(dialog, window, cx);
            }
        }
    }

    /// Opens the dialog of `kind` for display item `item`.
    fn open_item_dialog(
        &mut self,
        kind: ItemDialogButton,
        item: &DisplayItemView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let item_id = item.id;
        match kind {
            ItemDialogButton::Enchant(slot) => {
                let dialog = cx.new(|cx| EnchantDialog::new(session, item_id, slot, cx));
                self.open_dialog(dialog, window, cx);
            }
            ItemDialogButton::Anoint(slot) => {
                let loaded = session
                    .read(cx)
                    .is_data_loaded(session.read(cx).active_game());
                let target = AnointTarget {
                    item_id,
                    slot,
                    current: item.craft_state.anoints.get(slot).cloned(),
                    ranked: loaded && ranks_anoints(item.equipped_slot.as_deref()),
                };
                let (tree, settings) = (self.tree.clone(), self.anoint_settings.clone());
                let dialog =
                    cx.new(|cx| AnointDialog::new(session, tree, target, settings, window, cx));
                self.open_dialog(dialog, window, cx);
            }
            ItemDialogButton::Corrupt => {
                let game = session.read(cx).active_game();
                let dialog = cx.new(|cx| CorruptDialog::new(session, item_id, game, cx));
                self.open_dialog(dialog, window, cx);
            }
            ItemDialogButton::AddImplicit => {
                let dialog = cx.new(|cx| ImplicitDialog::new(session, item_id, window, cx));
                self.open_dialog(dialog, window, cx);
            }
        }
    }

    /// Saves the open item to the build: Save replaces its build item, Add to build adds it.
    fn save_display_item(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(BuildSession::save_display_item, cx);
        });
    }

    /// Closes the open item and drops its edits.
    fn close_display_item(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(BuildSession::close_display_item, cx);
        });
    }
}
