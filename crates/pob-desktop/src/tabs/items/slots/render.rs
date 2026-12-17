//! Drawing of the slot column.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, Div, Focusable, IntoElement, ParentElement, SharedString, Stateful,
    Styled, Window, div, prelude::*, px,
};
use pob_core::Game;
use pob_workbench::views::items::slots::{
    WICKERMAN_FIRST_SLOT, activation_tooltip, has_planner_note, is_toggleable_consumable_slot,
    rune_slot_label,
};
use rubigo::{Button, Checkbox, Tab, Theme};

use super::super::ItemsTab;
use super::super::drag::DraggedItem;
use super::super::hover::{BoundsCell, HoverPlace, floating_card, probe, tagged};
use super::{SlotControl, SocketRow};
use crate::header::point_summary::TextTooltip;
use crate::widgets::item_card::PreviewTarget;

/// Minimum width of a slot label.
const LABEL_MIN_WIDTH: f32 = 100.;
/// Colour of the slot labels (`--muted`).
const LABEL_COLOR: u32 = 0x008a_8a91;
/// Width of the check box column.
const CHECK_WIDTH: f32 = 17.6;
/// Widest slot drop-down.
const SELECT_WIDTH: f32 = 310.;
/// Width of the note button column.
const NOTE_WIDTH: f32 = 24.;
/// Labels of the weapon set buttons.
const WEAPON_SET_LABELS: [&str; 3] = ["I", "II", "III"];

/// A slot row: `Label:`, the check box column, the drop-down, and the note column.
fn slot_row(
    label: &str,
    before: Option<AnyElement>,
    select: AnyElement,
    after: Option<AnyElement>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .my(px(2.))
        .child(
            div()
                .min_w(px(LABEL_MIN_WIDTH))
                .flex_none()
                .flex()
                .justify_end()
                .text_color(gpui::rgb(LABEL_COLOR))
                .child(format!("{label}:")),
        )
        .child(
            div()
                .w(px(CHECK_WIDTH))
                .flex_none()
                .flex()
                .justify_center()
                .children(before),
        )
        .child(div().w(px(SELECT_WIDTH)).flex_none().child(select))
        .child(div().w(px(NOTE_WIDTH)).flex_none().children(after))
}

impl ItemsTab {
    /// The left column.
    pub(in super::super) fn render_slots(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut column = div().flex().flex_col().gap(px(12.)).flex_none();
        let Some(build) = self.build(cx) else {
            return column.child(self.render_equipment(window, cx));
        };
        let has_runes = !build.character_runes.is_empty();
        column = column
            .child(self.item_set.clone())
            .child(self.render_equipment(window, cx));
        if has_runes {
            column = column.child(self.render_runes());
        }
        column.child(self.render_tree_slots(window, cx))
    }

    fn render_weapon_sets(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let build = self.build(cx)?;
        let active = build.sets.weapon_set;
        let count = usize::try_from(build.sets.weapon_set_count).unwrap_or(2);
        let theme = Theme::get(cx);
        let buttons = (1_u32..)
            .zip(WEAPON_SET_LABELS.iter().take(count))
            .map(|(set, label)| {
                tagged(
                    format!("weapon-set-{set}"),
                    Tab::new(SharedString::from(format!("weapon-set-{set}")), *label)
                        .selected(active == set)
                        .px(px(4.8))
                        .on_click(cx.listener(move |tab, _, _, cx| {
                            let current = tab.build(cx).map(|b| b.sets.weapon_set);
                            if current != Some(set) {
                                tab.store.update(cx, |store, cx| {
                                    store.run_edit(move |wb| wb.set_weapon_set(set), cx);
                                });
                            }
                        })),
                )
                .into_any_element()
            });
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(theme.text.size)
                .child("Weapon Set:")
                .children(buttons)
                .into_any_element(),
        )
    }

    fn render_equipment(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let game = self.store.read(cx).active_game();
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child("Equipped items:")
            .children(self.render_weapon_sets(cx));
        let mut list = div().flex().flex_col().child(header);
        for row in &self.slots.rows {
            if game == Game::Poe1 && row.slot == WICKERMAN_FIRST_SLOT {
                list = list.child(div().child("Wickerman:"));
            }
            let Some(control) = self.slots.slots.get(&row.slot) else {
                continue;
            };
            list =
                list.child(self.render_slot_row(game, &row.slot, &row.label, control, window, cx));
        }
        list
    }

    /// The flask or charm check box of `slot`, which is off without an item.
    fn activation_box(slot: &str, active: Option<bool>, cx: &mut Context<Self>) -> AnyElement {
        let toggle_slot = slot.to_owned();
        let tip = SharedString::from(activation_tooltip(slot));
        let selector = format!("activate-{slot}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
            .child(
                Checkbox::new(
                    SharedString::from(format!("activate-check-{slot}")),
                    "",
                    active.unwrap_or(false),
                )
                .disabled(active.is_none())
                .on_change(cx.listener(move |tab, _, _, cx| {
                    let slot = toggle_slot.clone();
                    tab.store.update(cx, |store, cx| {
                        store.run_edit(move |wb| wb.toggle_flask(&slot), cx);
                    });
                })),
            )
            .into_any_element()
    }

    /// The `~` button that edits the build planner note of `slot`.
    fn note_button(slot: &str, cx: &mut Context<Self>) -> AnyElement {
        let note_slot = slot.to_owned();
        let selector = format!("slot-note-{slot}");
        div()
            .id(SharedString::from(format!("note-tip-{slot}")))
            .debug_selector(move || selector.clone())
            .tooltip(|_, cx| {
                cx.new(|_| TextTooltip("Add a note for this item slot".into()))
                    .into()
            })
            .child(
                Button::new(SharedString::from(format!("note-{slot}")), "~")
                    .compact()
                    .w_full()
                    .px_0()
                    .on_click(cx.listener(move |tab, _, window, cx| {
                        tab.open_slot_note(&note_slot, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// A row that shows the card of its item while the pointer is over it.
    fn hover_row(
        id: String,
        hover: (HoverPlace, Option<String>, Option<PreviewTarget>),
        bounds: &BoundsCell,
        row: Div,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (place, raw, target) = hover;
        let probe_bounds = Rc::clone(bounds);
        div()
            .id(SharedString::from(id))
            .relative()
            .child(probe(bounds))
            .child(row)
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                tab.set_hover(
                    place.clone(),
                    *hovered,
                    raw.clone(),
                    Rc::clone(&probe_bounds),
                    target.as_ref(),
                    cx,
                );
            }))
    }

    fn render_slot_row(
        &self,
        game: Game,
        slot: &str,
        label: &str,
        control: &SlotControl,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let build = self.build(cx);
        let item = build.and_then(|b| b.items.iter().find(|item| item.slot == slot));
        let target = item.map(|item| {
            let card = build.and_then(|b| b.item_cards.get(&item.id).cloned());
            PreviewTarget::build_item(item.id, &item.raw, card, true)
                .with_base(&item.craft_state.base_name, &item.craft_state.base_lines)
        });
        let raw = item.map(|item| item.raw.clone());
        let active = item.map(|item| item.active);
        let can_add = build.is_some();
        let before = is_toggleable_consumable_slot(game, slot)
            .then(|| Self::activation_box(slot, active, cx));
        let after =
            (game == Game::Poe2 && has_planner_note(slot)).then(|| Self::note_button(slot, cx));
        let select = tagged(
            format!("slot-select-{slot}"),
            control.choice.select().clone(),
        );
        let row = slot_row(label, before, select.into_any_element(), after);
        let place = HoverPlace::Slot(slot.to_owned());
        let hovered = self.hover.place.as_ref().is_some_and(|(p, ..)| *p == place);
        let card = hovered
            .then(|| self.render_hover_card(window, cx))
            .flatten();
        let (drop_slot, check_slot) = (slot.to_owned(), slot.to_owned());
        Self::hover_row(
            format!("slot-row-{slot}"),
            (place, raw, target),
            &control.bounds,
            row,
            cx,
        )
        .can_drop(move |dragged, _, _| {
            dragged
                .downcast_ref::<DraggedItem>()
                .is_some_and(|item| item.fits_slot(&check_slot, can_add))
        })
        .on_drop(cx.listener(move |tab, dragged: &DraggedItem, _, cx| {
            tab.drop_on_slot(&drop_slot, dragged, cx);
        }))
        .children(card)
        .into_any_element()
    }

    fn render_runes(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .children(self.slots.runes.iter().filter_map(|slot| {
                let control = self.slots.rune_controls.get(slot)?;
                Some(slot_row(
                    rune_slot_label(slot),
                    None,
                    control.choice.select().clone().into_any_element(),
                    None,
                ))
            }))
    }

    fn render_tree_slots(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut section = div().flex().flex_col().child(self.passive_tree.clone());
        for row in &self.slots.sockets {
            if let Some(control) = self.slots.socket_controls.get(&row.node_id) {
                section = section.child(self.render_socket_row(row, control, window, cx));
            }
        }
        section
    }

    fn render_socket_row(
        &self,
        row: &SocketRow,
        control: &SlotControl,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let build = self.build(cx);
        let socket = build.and_then(|b| b.jewel_sockets.iter().find(|s| s.node_id == row.node_id));
        let jewel = socket
            .and_then(|s| s.item_id)
            .and_then(|id| build.and_then(|b| b.all_items.iter().find(|item| item.id == id)));
        let place = HoverPlace::Socket(row.node_id);
        let raw = jewel.map(|item| item.raw.clone());
        let target = jewel.map(|item| {
            let card = build.and_then(|b| b.item_cards.get(&item.id).cloned());
            PreviewTarget::build_item(item.id, &item.raw, card, true)
        });
        let bounds = Rc::clone(&control.bounds);
        let label = format!("Socket #{}", row.index);
        let select = control.choice.select().clone();
        let focused = select.read(cx).focus_handle(cx).is_focused(window);
        let hovered = self.hover.place.as_ref().is_some_and(|(p, ..)| *p == place);
        let tooltip = (hovered || focused)
            .then(|| self.render_socket_tooltip(row.node_id, hovered, bounds.get(), window, cx))
            .flatten();
        let node_id = row.node_id;
        let row = slot_row(
            &label,
            None,
            tagged(format!("socket-select-{node_id}"), select).into_any_element(),
            None,
        );
        Self::hover_row(
            format!("socket-row-{node_id}"),
            (place, raw, target),
            &bounds,
            row,
            cx,
        )
        .children(tooltip)
        .into_any_element()
    }

    fn render_socket_tooltip(
        &self,
        node_id: u32,
        hovered: bool,
        anchor: gpui::Bounds<gpui::Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let preview = self.socket_preview_image(node_id, cx);
        let card = hovered
            .then(|| self.preview_card(&self.hover.preview, cx))
            .flatten();
        if preview.is_none() && card.is_none() {
            return None;
        }
        let content = div().flex().flex_col().children(preview).children(card);
        Some(floating_card(anchor, content, window))
    }
}
