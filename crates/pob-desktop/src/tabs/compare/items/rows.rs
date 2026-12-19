//! The compact mode of the Items view: one row for each slot, with both items, the mark between
//! them, and the copies of the compared item.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_build::ComparedItemPlace;
use pob_workbench::views::compare::items::{ItemRow, ItemSide, MISSING_NODE_TEXT, SlotDiff};
use rubigo::{Button, Theme};

use super::{CompareItems, HoverTarget, diff_color, place_key};
use crate::widgets::colors;
use crate::widgets::item_card::item_name_color;

/// A cell of a row (`.compare-table td`).
fn cell() -> Div {
    div().px(px(6.4)).py(px(3.2))
}

impl CompareItems {
    /// The name of an item in its rarity color, whose hover shows its card. A jewel in a socket
    /// that the build does not allocate has the warning of upstream.
    pub(super) fn render_name(
        &self,
        side: Option<&ItemSide>,
        place: &ComparedItemPlace,
        primary: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(side) = side else {
            return div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child("(empty)")
                .into_any_element();
        };
        let name = div()
            .flex()
            .flex_wrap()
            .text_color(item_name_color(&side.raw))
            .child(side.title.clone())
            .when(side.unallocated, |name| {
                name.child(
                    div()
                        .text_color(colors::warn())
                        .whitespace_nowrap()
                        .child(MISSING_NODE_TEXT),
                )
            });
        let target = HoverTarget::Item {
            place: place.clone(),
            primary,
        };
        self.hover_area(target, name, cx).into_any_element()
    }

    /// `Copy` and `Equip` of the compared item of `row`, or `Missing slot` in place of `Equip`
    /// when the active build lacks the slot. Nothing without a compared item.
    pub(super) fn render_copies(&self, row: &ItemRow, cx: &Context<Self>) -> Option<Div> {
        row.compared.as_ref()?;
        let key = place_key(&row.place);
        let copy_place = row.place.clone();
        let equip_place = row.place.clone();
        let copy_key = format!("compare-copy-{key}");
        let copy = div().debug_selector(move || copy_key.clone()).child(
            Button::new(format!("compare-copy-{key}"), "Copy").on_click(
                cx.listener(move |view, _, _, cx| view.copy(copy_place.clone(), false, cx)),
            ),
        );
        let equip: AnyElement = if row.slot_missing {
            div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child("Missing slot")
                .into_any_element()
        } else {
            let button = Button::new(format!("compare-equip-button-{key}"), "Equip").on_click(
                cx.listener(move |view, _, _, cx| view.copy(equip_place.clone(), true, cx)),
            );
            self.hover_area(HoverTarget::Equip(row.place.clone()), button, cx)
                .into_any_element()
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(4.8))
                .child(copy)
                .child(equip),
        )
    }

    /// The label of a row. The label of a jewel socket shows the tree around it on hover, as
    /// upstream `DrawItems` draws `itemSlotHelper.DrawViewer`.
    pub(super) fn render_label(&self, row: &ItemRow, cx: &Context<Self>) -> AnyElement {
        let text = format!("{}:", row.label);
        match row.place {
            ComparedItemPlace::Socket(node) => self
                .hover_area(HoverTarget::Socket(node), text, cx)
                .into_any_element(),
            ComparedItemPlace::Slot(_) => div().child(text).into_any_element(),
        }
    }

    /// One row of the compact mode.
    pub(super) fn render_row(&self, row: &ItemRow, cx: &Context<Self>) -> AnyElement {
        let diff = SlotDiff::of(row);
        let key = format!("compare-row-{}", place_key(&row.place));
        div()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(colors::border())
            .debug_selector(move || key.clone())
            .child(
                cell()
                    .w(px(176.))
                    .flex_none()
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(self.render_label(row, cx)),
            )
            .child(
                cell()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(self.render_name(row.primary.as_ref(), &row.place, true, cx)),
            )
            .child(
                cell()
                    .w(px(104.))
                    .flex_none()
                    .text_color(diff_color(diff, cx))
                    .child(diff.text()),
            )
            .child(
                cell()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(self.render_name(row.compared.as_ref(), &row.place, false, cx)),
            )
            .child(
                cell()
                    .w(px(176.))
                    .flex_none()
                    .children(self.render_copies(row, cx)),
            )
            .into_any_element()
    }
}
