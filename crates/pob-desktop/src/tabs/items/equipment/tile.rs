//! One slot or jewel socket of the "Gear" panel: the art of its item on the color of the
//! rarity, or a faint icon of an empty slot, with its name when there is room.

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, IntoElement, ParentElement, Role,
    SharedString, Styled, Window, div, prelude::*, px,
};
use pob_session::views::items::BuildItemView;
use pob_session::views::items::slots::{activation_tooltip, is_toggleable_consumable_slot};
use rubigo::{Checkbox, TextTooltip, Theme, outline};

use super::super::ItemsTab;
use super::super::detail::active_item_art;
use super::super::drag::{DraggedItem, drag_ghost};
use super::super::hover::HoverPlace;
use super::super::upgrades::UpgradeBrowser;
use crate::assets::item_art::render_item_art_box;
use crate::widgets::item_card::item_name_color;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

/// Text size of the name of an empty slot.
const NAME_TEXT: f32 = 12.5;
/// Largest side of the icon of an empty slot.
const ICON_MAX: f32 = 40.;
/// Width from which an empty tile has room for its icon and its name.
const NAME_FROM: f32 = 60.;
/// Space between the edge of a tile and its art.
const ART_INSET: f32 = 4.;
/// Opacity of the art of a flask, charm, or tincture that is off.
const OFF_OPACITY: f32 = 0.4;

/// A tile to draw.
pub(super) struct Tile {
    pub(super) place: HoverPlace,
    /// The full name, for assistive technology and the tooltip of an empty tile.
    pub(super) name: String,
    /// The name inside an empty tile.
    pub(super) label: String,
    pub(super) size: (f32, f32),
}

impl ItemsTab {
    /// The art of `item` inside a box of `size`, or its name while it has no art.
    fn tile_art(
        &self,
        item: &BuildItemView,
        slot: Option<&str>,
        (width, height): (f32, f32),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fit = (width - 2. * ART_INSET, height - 2. * ART_INSET);
        let art = active_item_art(&self.session, item.into(), cx)
            .and_then(|art| render_item_art_box(&art.path, fit, window, cx));
        if let Some(art) = art {
            return art;
        }
        let icon = slot.and_then(|slot| {
            let hint = self
                .build(cx)
                .and_then(|build| equipped_item_hint(build, slot));
            let side = (fit.0.min(fit.1) - 14.).clamp(0., ICON_MAX);
            render_slot_icon(self.manifest(cx).as_deref(), slot, hint, side)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(2.))
            .text_size(px(NAME_TEXT))
            .text_color(item_name_color(&item.raw))
            .children(icon)
            .child(div().max_w_full().truncate().child(item.title.clone()))
            .into_any_element()
    }

    /// The faint icon of an empty tile, with its name when there is room, and whether the name
    /// shows. The number of a socket and the name of a slot without an icon always show.
    fn empty_tile(&self, tile: &Tile, cx: &Context<Self>) -> (AnyElement, bool) {
        let (width, height) = tile.size;
        let slot = match &tile.place {
            HoverPlace::Slot(slot) => slot.as_str(),
            HoverPlace::Socket(_) | HoverPlace::Pool(_) | HoverPlace::Shared(_) => "Jewel",
        };
        let side = (width.min(height) - 24.).clamp(0., ICON_MAX);
        let icon = render_slot_icon(self.manifest(cx).as_deref(), slot, None, side)
            .map(|icon| div().opacity(0.45).child(icon));
        let named = icon.is_none() || width >= NAME_FROM || tile.label.starts_with('#');
        let content = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(2.))
            .text_size(px(NAME_TEXT))
            .text_color(Theme::get(cx).colors.text_muted)
            .children(icon)
            .when(named, |el| {
                el.child(
                    div()
                        .max_w_full()
                        .text_center()
                        .when(height < 80., gpui::Styled::truncate)
                        .child(tile.label.clone()),
                )
            })
            .into_any_element();
        (content, named)
    }

    /// The check box that turns the flask, charm, or tincture of `slot` on or off.
    fn activation_box(slot: &str, active: bool, cx: &mut Context<Self>) -> AnyElement {
        let toggle_slot = slot.to_owned();
        let tip = SharedString::from(activation_tooltip(slot));
        let selector = format!("activate-{slot}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .absolute()
            .top(px(3.))
            .right(px(3.))
            .tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
            // A click on the check box does not select the tile.
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Checkbox::new(
                    SharedString::from(format!("activate-check-{slot}")),
                    "",
                    active,
                )
                .aria_label(format!("Activate {slot}"))
                .on_change(cx.listener(move |tab, _, _, cx| tab.toggle_flask(&toggle_slot, cx))),
            )
            .into_any_element()
    }

    /// The content of `tile`, its frame, and whether a check box shows on it.
    fn tile_frame(&self, tile: &Tile, item: Option<&BuildItemView>, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let selected = self.selection == tile.place;
        let (fill, border) =
            item.map_or((theme.colors.background, theme.colors.hairline), |item| {
                let color = item_name_color(&item.raw);
                (color.opacity(0.09), color.opacity(0.38))
            });
        div()
            .w(px(tile.size.0))
            .h(px(tile.size.1))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(theme.border.radius)
            .bg(fill)
            .border_1()
            .border_color(border)
            .font_weight(FontWeight::NORMAL)
            .cursor_pointer()
            .hover(|style| style.border_color(theme.colors.text_muted))
            .when(selected, |el| {
                el.border_color(theme.colors.accent)
                    .shadow(outline(theme.colors.accent, px(1.5)))
            })
    }

    /// `tile` with its card, its menu, and what the pointer does on it.
    pub(super) fn render_tile(
        &self,
        tile: Tile,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let item = self.build_item_at(&tile.place, cx).cloned();
        let slot = match &tile.place {
            HoverPlace::Slot(slot) => Some(slot.clone()),
            HoverPlace::Socket(_) | HoverPlace::Pool(_) | HoverPlace::Shared(_) => None,
        };
        let game = self.session.read(cx).active_game();
        let active = slot
            .as_ref()
            .filter(|slot| item.is_some() && is_toggleable_consumable_slot(game, slot))
            .map(|slot| self.is_active(slot, cx));
        let (content, named) = match &item {
            Some(item) => {
                let art = self.tile_art(item, slot.as_deref(), tile.size, window, cx);
                (art, true)
            }
            None => self.empty_tile(&tile, cx),
        };
        let toggle = slot
            .as_ref()
            .zip(active)
            .map(|(slot, active)| Self::activation_box(slot, active, cx));
        let state = item.as_ref().map_or("empty", |item| item.title.as_str());
        let selector = match &tile.place {
            HoverPlace::Socket(node) => format!("socket-{node}"),
            _ => format!("slot-{}", tile.name),
        };
        let frame = self
            .tile_frame(&tile, item.as_ref(), cx)
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(format!("{}: {state}", tile.name));
        let (frame, bounds) = self.hover.targets.track(&tile.place, frame, cx);
        let (click_place, double) = (tile.place.clone(), item.as_ref().map(|item| item.id));
        let tip = item
            .is_none()
            .then(|| SharedString::from(tile.name.clone()))
            .filter(|_| !named || tile.name != tile.label);
        let can_edit = self.pool_can_edit(cx);
        let drag = item
            .as_ref()
            .map(DraggedItem::of_build)
            .filter(|_| can_edit);
        let frame = frame
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(active == Some(false), |el| el.opacity(OFF_OPACITY))
                    .child(content),
            )
            .children(toggle)
            .when_some(tip, |el, tip| {
                el.tooltip(move |_, cx| cx.new(|_| TextTooltip(tip.clone())).into())
            })
            .on_hover(Self::hover_listener(tile.place.clone(), bounds, cx))
            .on_click(cx.listener(move |tab, event: &ClickEvent, _, cx| {
                tab.select_place(click_place.clone(), cx);
                tab.upgrades.update(cx, UpgradeBrowser::list_selected_slot);
                if let Some(id) = double.filter(|_| event.click_count() == 2) {
                    tab.open_build_item(id, cx);
                }
            }))
            .when_some(drag, |el, drag| el.on_drag(drag, drag_ghost))
            .children(self.render_place_card(&tile.place, window, cx));
        let frame = match slot {
            Some(slot) => self.drop_target(slot, frame, cx),
            None => frame,
        };
        Self::with_item_menu(frame, tile.place, cx).into_any_element()
    }

    /// `el`, which equips an item that the user drops on it in `slot`.
    fn drop_target(
        &self,
        slot: String,
        el: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let can_add = self.build(cx).is_some();
        let check_slot = slot.clone();
        el.can_drop(move |dragged, _, _| {
            dragged
                .downcast_ref::<DraggedItem>()
                .is_some_and(|item| item.fits_slot(&check_slot, can_add))
        })
        .on_drop(cx.listener(move |tab, dragged: &DraggedItem, _, cx| {
            tab.drop_on_slot(&slot, dragged, cx);
        }))
    }
}
