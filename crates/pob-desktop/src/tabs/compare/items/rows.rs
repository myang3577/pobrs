//! The compact mode of the Items view: one row for each slot, with both items, the mark between
//! them, and the copies of the compared item.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_app::ComparedItemPlace;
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
    /// The name of an item in its rarity colour, whose hover shows its card. A jewel in a socket
    /// that the build does not allocate has the warning of upstream.
    pub(super) fn render_name(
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
        let key = format!(
            "compare-item-{}-{}",
            place_key(place),
            if primary { "primary" } else { "compared" }
        );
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
        Self::hover_area(key.clone(), target, name, cx)
            .debug_selector(move || key.clone())
            .into_any_element()
    }

    /// `Copy` and `Equip` of the compared item of `row`, or `Missing slot` in place of `Equip`
    /// when the active build lacks the slot. Nothing without a compared item.
    pub(super) fn render_copies(row: &ItemRow, cx: &Context<Self>) -> Option<Div> {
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
            let equip_key = format!("compare-equip-{key}");
            let button = Button::new(format!("compare-equip-button-{key}"), "Equip").on_click(
                cx.listener(move |view, _, _, cx| view.copy(equip_place.clone(), true, cx)),
            );
            Self::hover_area(
                equip_key.clone(),
                HoverTarget::Equip(row.place.clone()),
                button,
                cx,
            )
            .debug_selector(move || equip_key.clone())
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
    pub(super) fn render_label(row: &ItemRow, cx: &Context<Self>) -> AnyElement {
        let text = format!("{}:", row.label);
        match row.place {
            ComparedItemPlace::Socket(node) => {
                let key = format!("compare-socket-label-{node}");
                Self::hover_area(key.clone(), HoverTarget::Socket(node), text, cx)
                    .debug_selector(move || key.clone())
                    .into_any_element()
            }
            ComparedItemPlace::Slot(_) => div().child(text).into_any_element(),
        }
    }

    /// One row of the compact mode.
    pub(super) fn render_row(row: &ItemRow, cx: &Context<Self>) -> AnyElement {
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
                    .child(Self::render_label(row, cx)),
            )
            .child(
                cell()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(Self::render_name(
                        row.primary.as_ref(),
                        &row.place,
                        true,
                        cx,
                    )),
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
                    .child(Self::render_name(
                        row.compared.as_ref(),
                        &row.place,
                        false,
                        cx,
                    )),
            )
            .child(
                cell()
                    .w(px(176.))
                    .flex_none()
                    .children(Self::render_copies(row, cx)),
            )
            .into_any_element()
    }
}
