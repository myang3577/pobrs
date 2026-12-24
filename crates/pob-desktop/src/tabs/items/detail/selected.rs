//! The selected place in the right panel: the card of its item with its buttons, and its upgrades.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, div, px};
use pob_build::trade::{TradeSlot, trade_slot_supported};
use pob_core::Game;
use pob_session::views::items::slots::{
    has_planner_note, is_toggleable_consumable_slot, parse_gear_socket_slot, weapon_slot_set,
};
use rubigo::{Button, Checkbox, IconName, Menu, MenuItem, Panel, Theme};

use super::super::ItemsTab;
use super::super::hover::{HoverPlace, tagged};
use super::super::layout::gear_hue;
use crate::widgets::context_menu::{mod_key, view_entry};
use crate::widgets::item_card::{ItemCardView, WideItemCard, socket_radius_attributes};

impl ItemsTab {
    /// Asks for the card of the item of the selection.
    pub(in super::super) fn sync_selected_preview(&mut self, cx: &mut Context<Self>) {
        let target = self
            .item_target(&self.selection, cx)
            .map(|(_, mut target)| {
                // The card of the panel has no stat changes.
                target.compare = false;
                target
            });
        let session = self.session.clone();
        self.selected_preview.set(
            target.as_ref(),
            &session,
            |tab: &mut Self| &mut tab.selected_preview,
            cx,
        );
    }

    /// The title and the icon of the selection.
    fn selection_title(&self) -> (String, IconName) {
        match &self.selection {
            HoverPlace::Slot(slot) => {
                let icon = if weapon_slot_set(slot).is_some() {
                    IconName::Sword
                } else if parse_gear_socket_slot(slot).is_some() {
                    IconName::Gem
                } else {
                    IconName::Shirt
                };
                (slot.clone(), icon)
            }
            HoverPlace::Socket(node) => {
                let name = self.slot_name(&TradeSlot::Socket(*node));
                let node_name = self
                    .equipment
                    .sockets
                    .iter()
                    .find(|socket| socket.node_id == *node)
                    .map(|socket| socket.node_name.as_str())
                    .filter(|name| !name.is_empty());
                let title =
                    node_name.map_or_else(|| name.clone(), |node| format!("{name}: {node}"));
                (title, IconName::Gem)
            }
            HoverPlace::Pool(_) => ("Not equipped".to_owned(), IconName::Layers),
            HoverPlace::Shared(_) => ("Shared item".to_owned(), IconName::PackagePlus),
        }
    }

    /// The panel title with the note button and the check box of a flask.
    pub(super) fn selection_panel(&self, cx: &mut Context<Self>) -> Panel {
        let (title, icon) = self.selection_title();
        let theme = Theme::get(cx);
        // The title row is as high as that of the "Gear" panel, which has buttons.
        let button = theme.text.size * theme.text.line_height + theme.space.button_y * 2.;
        let panel = Panel::new(title)
            .icon(icon, gear_hue())
            .action(div().h(button));
        let HoverPlace::Slot(slot) = &self.selection else {
            return panel;
        };
        let Some(game) = self.build(cx).map(|build| build.game) else {
            return panel;
        };
        let has_item = self.build_item_at(&self.selection, cx).is_some();
        let active = (has_item && is_toggleable_consumable_slot(game, slot))
            .then(|| self.is_active(slot, cx));
        let toggle = active.map(|active| {
            let slot = slot.clone();
            Checkbox::new("selected-active", "Active", active)
                .on_change(cx.listener(move |tab, _, _, cx| tab.toggle_flask(&slot, cx)))
        });
        let note = (game == Game::Poe2 && has_planner_note(slot)).then(|| {
            let note_slot = slot.clone();
            Button::new(
                SharedString::from(format!("slot-note-{slot}")),
                format!("Note for {slot}"),
            )
            .icon_only(IconName::StickyNote)
            .tooltip("Add a note for this item slot")
            .on_click(cx.listener(move |tab, _, window, cx| {
                tab.open_slot_note(&note_slot, window, cx);
            }))
        });
        let panel = match toggle {
            Some(toggle) => panel.action(toggle),
            None => panel,
        };
        match note {
            Some(note) => panel.action(note),
            None => panel,
        }
    }

    /// The card of the selected item, or what to do with an empty place.
    pub(super) fn render_selected(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(card) = self.selected_card(cx) else {
            let text = if self.build(cx).is_none() {
                "Open a build to equip items."
            } else {
                "This slot is empty. Equip an item from the list, or add one."
            };
            return div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child(text)
                .into_any_element();
        };
        let mut card = WideItemCard::new(card);
        for button in self.selected_buttons(cx) {
            card = card.action(button);
        }
        Self::with_item_menu(card, self.selection.clone(), cx).into_any_element()
    }

    fn selected_card(&self, cx: &Context<Self>) -> Option<ItemCardView> {
        let target = self.selected_preview.target()?;
        let computed = self.selected_preview.card().cloned();
        let art = super::active_item_art(&self.session, target.art_source(computed.as_ref()), cx);
        let mut card = ItemCardView::new(target.raw.clone(), computed)
            .id("selected-item-card")
            .manifest(self.manifest(cx))
            .item_art(art);
        if let Some((base_name, base_lines)) = &target.base {
            card = card.base(base_name.clone(), base_lines.clone());
        }
        if let HoverPlace::Socket(node) = &self.selection {
            let radius = self
                .build(cx)
                .and_then(|build| socket_radius_attributes(build, *node));
            card = card.radius_attributes(radius);
        }
        Some(card)
    }

    /// Edit, Copy, and Unequip, or Equip and Add to build for an item that no slot holds.
    fn selected_buttons(&self, cx: &mut Context<Self>) -> Vec<Button> {
        let busy = !self.pool_can_edit(cx);
        let edit = Button::new("selected-edit", "Edit")
            .icon(IconName::Pencil)
            .disabled(busy)
            .on_click(cx.listener(|tab, _, _, cx| tab.edit_selected(cx)));
        let copy = Button::new("selected-copy", "Copy")
            .icon(IconName::Copy)
            .on_click(cx.listener(|tab, _, _, cx| {
                if let Some((raw, _)) = tab.item_target(&tab.selection, cx) {
                    tab.copy_text(raw, cx);
                }
            }));
        let last = match &self.selection {
            HoverPlace::Slot(_) | HoverPlace::Socket(_) => {
                Button::new("selected-unequip", "Unequip")
                    .icon_only(IconName::X)
                    .on_click(cx.listener(|tab, _, _, cx| {
                        let place = tab.selection.clone();
                        tab.unequip(&place, cx);
                    }))
            }
            HoverPlace::Pool(id) => {
                let id = *id;
                let slot = self.selected_slot(cx);
                let label = slot.as_ref().map_or_else(
                    || "Equip".to_owned(),
                    |slot| format!("Equip in {}", self.slot_name(slot)),
                );
                Button::new("selected-equip", label)
                    .icon(IconName::Check)
                    .on_click(cx.listener(move |tab, _, _, cx| {
                        if let Some(slot) = tab.selected_slot(cx) {
                            tab.equip_in(id, &slot, cx);
                        }
                    }))
            }
            HoverPlace::Shared(id) => {
                let id = *id;
                Button::new("selected-add", "Add to build")
                    .icon(IconName::Plus)
                    .on_click(cx.listener(move |tab, _, _, cx| tab.add_shared_to_build(id, cx)))
            }
        };
        vec![edit, copy, last.disabled(busy)]
    }

    /// Opens the selected item in the editor.
    fn edit_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.build_item_at(&self.selection, cx).map(|item| item.id) {
            self.open_build_item(id, cx);
        } else if let HoverPlace::Shared(id) = &self.selection
            && let Some(raw) = self.shared_raw(*id).map(str::to_owned)
        {
            self.open_item_text(raw, cx);
        }
    }

    /// "Find on trade" and "Add an item".
    pub(super) fn render_footer(&self, cx: &mut Context<Self>) -> Div {
        let no_build = self.build(cx).is_none();
        let game = self.session.read(cx).active_game();
        let on_trade = self.selected_slot(cx).is_some_and(|slot| match slot {
            TradeSlot::Slot(slot) => trade_slot_supported(game, &slot),
            TradeSlot::Socket(_) => true,
        });
        let tab = cx.entity().downgrade();
        let add = Menu::new("add-item", "Add an item", move |_, cx| {
            tab.update(cx, |_, cx| Self::add_menu(cx))
                .unwrap_or_default()
        })
        .icon(IconName::Plus)
        .disabled(no_build);
        div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(
                Button::new("selected-trade", "Find on trade")
                    .icon(IconName::ShoppingCart)
                    .primary()
                    .disabled(no_build || !on_trade)
                    .on_click(cx.listener(|tab, _, window, cx| {
                        tab.open_slot_trade_search(window, cx);
                    })),
            )
            .child(tagged("add-item".to_owned(), add))
    }

    /// The menu of "Add an item": the ways to make an item that no source has.
    #[must_use]
    pub fn add_menu(cx: &Context<Self>) -> Vec<MenuItem> {
        let tab = cx.entity().downgrade();
        vec![
            view_entry(
                "Paste an item",
                IconName::ClipboardPaste,
                &tab,
                |tab, _, cx| tab.paste_clipboard(cx),
            )
            .shortcut(mod_key("V")),
            view_entry(
                "Make one from a base",
                IconName::Hammer,
                &tab,
                Self::open_craft,
            ),
            view_entry(
                "Write one by hand",
                IconName::Pencil,
                &tab,
                Self::open_create,
            ),
        ]
    }
}
