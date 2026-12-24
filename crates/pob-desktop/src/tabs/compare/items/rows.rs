//! The compact mode of the Items view: one row for each slot, with both items, the mark between
//! them, and the copies of the compared item.

use gpui::{
    AnyElement, Context, Div, IntoElement, ParentElement, Styled, Window, div, prelude::*, px,
};
use pob_build::ComparedItemPlace;
use pob_session::BuildView;
use pob_session::views::compare::items::{ItemRow, ItemSide, MISSING_NODE_TEXT, SlotDiff};
use rubigo::{Button, IconName, Theme};

use super::{BuySimilarRequest, CompareItems, HoverTarget, diff_color, place_key};
use crate::assets::item_art::{item_art_asset, render_item_art_thumb};
use crate::widgets::colors;
use crate::widgets::context_menu::{object_menu, view_entry};
use crate::widgets::item_card::item_name_color;

/// Size of the art of an item.
const ICON_PX: f32 = 30.;

/// Widths of the name of the slot and of the buttons. The items share the rest.
const SLOT_WIDTH: f32 = 112.;
const BUTTONS_WIDTH: f32 = 102.;

/// The columns of the compact mode: the slot, both items, and the buttons.
pub(super) fn row_columns([slot, own, other, buttons]: [Div; 4]) -> Div {
    let cells = [
        slot.w(px(SLOT_WIDTH)).flex_none(),
        own.flex_1().min_w_0().overflow_hidden(),
        other.flex_1().min_w_0().overflow_hidden(),
        buttons.w(px(BUTTONS_WIDTH)).flex_none(),
    ];
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(5.))
        .children(cells)
}

impl CompareItems {
    /// The name of an item in its rarity color, whose hover shows its card. A jewel in a socket
    /// that the build does not allocate has the warning of upstream.
    pub(super) fn render_name(
        &self,
        side: Option<&ItemSide>,
        build: &BuildView,
        place: &ComparedItemPlace,
        primary: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(side) = side else {
            return div()
                .text_color(Theme::get(cx).colors.text_muted)
                .child("Empty")
                .into_any_element();
        };
        let name = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .text_color(item_name_color(&side.raw))
            .child(div().min_w_0().child(side.title.clone()))
            .when(side.unallocated, |name| {
                name.child(
                    div()
                        .text_color(colors::warn())
                        .whitespace_nowrap()
                        .child(MISSING_NODE_TEXT),
                )
            });
        let name = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .children(self.side_icon(side, build, window, cx))
            .child(name);
        let target = HoverTarget::Item {
            place: place.clone(),
            primary,
        };
        self.hover_area(target, name, cx).into_any_element()
    }

    /// The art of `side`, an item of `build`.
    pub(super) fn side_icon(
        &self,
        side: &ItemSide,
        build: &BuildView,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let item = build.all_items.iter().find(|item| item.id == side.id)?;
        let session = self.session(cx);
        let art = item_art_asset(session.read(cx).build_session(), build.game, item.into())?;
        render_item_art_thumb(&art.path, ICON_PX, window, cx)
    }

    /// The buttons that copy the compared item of `row`, equip it, and search for similar items.
    /// Equip is disabled when the active build lacks the slot. Nothing without a compared item.
    pub(super) fn render_copies(&self, row: &ItemRow, cx: &Context<Self>) -> Option<Div> {
        let compared = row.compared.as_ref()?;
        let key = place_key(&row.place);
        let copy_place = row.place.clone();
        let equip_place = row.place.clone();
        let copy_key = format!("compare-copy-{key}");
        let copy = div().debug_selector(move || copy_key.clone()).child(
            Button::new(format!("compare-copy-{key}"), "Copy to my build")
                .icon_only(IconName::Copy)
                .compact()
                .tooltip("Copy the item to my build")
                .on_click(
                    cx.listener(move |view, _, _, cx| view.copy(copy_place.clone(), false, cx)),
                ),
        );
        let button = Button::new(format!("compare-equip-button-{key}"), "Copy and equip")
            .icon_only(IconName::Shirt)
            .compact();
        let equip: AnyElement = if row.slot_missing {
            button
                .disabled(true)
                .tooltip("Your build does not have this slot")
                .into_any_element()
        } else {
            let button = button.on_click(
                cx.listener(move |view, _, _, cx| view.copy(equip_place.clone(), true, cx)),
            );
            self.hover_area(HoverTarget::Equip(row.place.clone()), button, cx)
                .into_any_element()
        };
        let request = BuySimilarRequest {
            raw: compared.raw.clone(),
            slot: match &row.place {
                ComparedItemPlace::Slot(slot) => Some(slot.clone()),
                ComparedItemPlace::Socket(_) => None,
            },
        };
        let buy_key = format!("compare-buy-{key}");
        let buy = div().debug_selector(move || buy_key.clone()).child(
            Button::new(format!("compare-buy-{key}"), "Buy a similar item")
                .icon_only(IconName::ExternalLink)
                .compact()
                .tooltip("Search the trade site for similar items")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(request.clone()))),
        );
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(copy)
                .child(equip)
                .child(buy),
        )
    }

    /// The label of a row. The label of a jewel socket shows the tree around it on hover, as
    /// upstream `DrawItems` draws `itemSlotHelper.DrawViewer`.
    pub(super) fn render_label(&self, row: &ItemRow, cx: &Context<Self>) -> AnyElement {
        let text = row.label.clone();
        match row.place {
            ComparedItemPlace::Socket(node) => self
                .hover_area(HoverTarget::Socket(node), text, cx)
                .into_any_element(),
            ComparedItemPlace::Slot(_) => div().child(text).into_any_element(),
        }
    }

    /// `el` with the menu of the compared item of `row`, which copies it to the active build and
    /// equips it as `Copy` and `Equip` do. Nothing without a compared item.
    pub(super) fn with_copy_menu(
        row: &ItemRow,
        el: impl IntoElement,
        cx: &Context<Self>,
    ) -> AnyElement {
        if row.compared.is_none() {
            return el.into_any_element();
        }
        let (place, slot_missing) = (row.place.clone(), row.slot_missing);
        let view = cx.entity().downgrade();
        let id = format!("compare-item-menu-{}", place_key(&row.place));
        object_menu(id, el, move |_, _| {
            let (copy_place, equip_place) = (place.clone(), place.clone());
            let copy = view_entry(
                "Copy to my build",
                IconName::Import,
                &view,
                move |view, _, cx| {
                    view.copy(copy_place.clone(), false, cx);
                },
            );
            let equip = view_entry("Equip", IconName::Shirt, &view, move |view, _, cx| {
                view.copy(equip_place.clone(), true, cx);
            });
            vec![copy, equip.disabled(slot_missing)]
        })
        .into_any_element()
    }

    /// One row of the compact mode.
    pub(super) fn render_row(
        &self,
        row: &ItemRow,
        (primary, compared): (&BuildView, &BuildView),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let own = self.render_name(row.primary.as_ref(), primary, &row.place, true, window, cx);
        let other = self.render_name(
            row.compared.as_ref(),
            compared,
            &row.place,
            false,
            window,
            cx,
        );
        let diff = SlotDiff::of(row);
        let key = format!("compare-row-{}", place_key(&row.place));
        let el = div()
            .border_t_1()
            .border_color(colors::border())
            .debug_selector(move || key.clone())
            .child(row_columns([
                div().child(self.render_label(row, cx)).child(
                    div()
                        .text_size(Theme::get(cx).text.compact)
                        .text_color(diff_color(diff, cx))
                        .child(diff.text()),
                ),
                div().child(own),
                div().child(other),
                div().children(self.render_copies(row, cx)),
            ]));
        Self::with_copy_menu(row, el, cx)
    }
}
