//! The buttons of the editor, and the dialogs that the editor and the panel of the selected item
//! open.

use gpui::{AppContext, Context, Div, ParentElement, Styled, Window, div, px};
use pob_session::BuildSession;
use pob_session::views::DisplayItemView;
use pob_session::views::items::crafting::anoint::ranks_anoints;
use pob_session::views::items::mod_dialogs::ItemDialogButton;
use rubigo::{Button, IconName};

use super::super::ItemsTab;
use super::super::controls::ItemControlsEvent;
use super::super::dialogs::{
    AddModifierDialog, AnointDialog, AnointTarget, CorruptDialog, CraftItemDialog, CrucibleDialog,
    EnchantDialog, ImplicitDialog, ItemTextDialog,
};

impl ItemsTab {
    /// Opens the Craft item dialog.
    pub(crate) fn open_craft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build(cx).is_none() {
            return;
        }
        let session = self.session.clone();
        let kept = self.craft_choice.clone();
        let dialog = cx.new(|cx| CraftItemDialog::new(session, kept, window, cx));
        self.open_dialog(dialog, window, cx);
    }

    /// Opens the item text dialog of a new item.
    pub(crate) fn open_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.build(cx).is_some() {
            self.open_text_dialog(None, window, cx);
        }
    }

    /// Save or Add to build, Cancel, Edit text, and Buy similar of the open item.
    pub(super) fn render_editor_buttons(
        item: &DisplayItemView,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let save_label = if item.saved_id.is_some() {
            "Save"
        } else {
            "Add to build"
        };
        let similar = (item.raw.clone(), item.equipped_slot.clone());
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(
                Button::new("display-save", save_label)
                    .icon(IconName::Check)
                    .primary()
                    .disabled(busy)
                    .on_click(cx.listener(|tab, _, _, cx| tab.save_display_item(cx))),
            )
            .child(
                Button::new("display-cancel", "Cancel")
                    .icon(IconName::X)
                    .disabled(busy)
                    .on_click(cx.listener(|tab, _, _, cx| tab.close_display_item(cx))),
            )
            .child(
                Button::new("display-edit", "Edit text")
                    .icon(IconName::Pencil)
                    .disabled(busy)
                    .on_click(cx.listener(|tab, _, window, cx| tab.edit_display_text(window, cx))),
            )
            .child(
                Button::new("display-buy-similar", "Buy similar")
                    .icon(IconName::ShoppingCart)
                    .disabled(busy)
                    .on_click(cx.listener(move |tab, _, window, cx| {
                        let (raw, slot) = similar.clone();
                        tab.open_buy_similar(raw, slot, window, cx);
                    })),
            )
    }

    /// Opens the item text dialog of display item text `raw`, or of a new item.
    fn open_text_dialog(&mut self, raw: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let dialog = cx.new(|cx| ItemTextDialog::new(session, raw, window, cx));
        self.open_dialog(dialog, window, cx);
    }

    /// Opens the item text dialog of the display item.
    pub(crate) fn edit_display_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(crate) fn save_display_item(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(BuildSession::save_display_item, cx);
        });
    }

    /// Closes the open item and drops its edits.
    pub(crate) fn close_display_item(&mut self, cx: &mut Context<Self>) {
        self.session.update(cx, |session, cx| {
            session.run_edit(BuildSession::close_display_item, cx);
        });
    }
}
