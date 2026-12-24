//! The gear panel: the art of each equipped item in the order of the slots.

use std::rc::Rc;

use gpui::{AnyElement, Context, Hsla, SharedString, Window, div, prelude::*, px};
use pob_session::views::items::slots::equipment_rows;
use pob_session::{BuildSession, BuildView};
use rubigo::{Button, Theme};

use super::parts::{go, note, panel};
use super::survival::GEAR_PAGE;
use super::{OverviewEvent, OverviewTab};
use crate::assets::item_art::{item_art_asset, render_item_art_thumb};
use crate::dialogs::quick_switcher::SwitcherTarget;
use crate::widgets::item_card::item_name_color;
use crate::widgets::slot_icon::{equipped_item_hint, render_slot_icon};

const TILE_WIDTH: f32 = 56.;
const TILE_HEIGHT: f32 = 76.;
const ART: f32 = 50.;

/// An equipped item.
#[derive(Debug, Clone)]
pub(super) struct GearItem {
    pub(super) slot: String,
    /// The label of the slot.
    label: String,
    pub(super) id: u32,
    name: String,
    /// The color of its rarity.
    color: Hsla,
    art: Option<SharedString>,
}

/// The equipped items of the active weapon set, in the order of the slots.
pub(super) fn gear(build: &BuildView, session: &BuildSession) -> Vec<GearItem> {
    equipment_rows(build.game, &build.equipment_slots, build.sets.weapon_set)
        .into_iter()
        .filter_map(|row| {
            let equipped = build.items.iter().find(|item| item.slot == row.slot)?;
            let item = build.all_items.iter().find(|item| item.id == equipped.id)?;
            Some(GearItem {
                id: item.id,
                name: item.name.clone(),
                color: item_name_color(&item.raw),
                art: item_art_asset(session, build.game, item.into()).map(|art| art.path),
                slot: row.slot,
                label: row.label,
            })
        })
        .collect()
}

impl OverviewTab {
    fn render_gear_item(
        &self,
        item: &GearItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let art = item
            .art
            .as_ref()
            .and_then(|path| render_item_art_thumb(path, ART, window, cx))
            .or_else(|| self.slot_icon(&item.slot, cx));
        let theme = Theme::get(cx);
        let selector = format!("overview-gear-{}", item.slot);
        let tile = div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(gpui::Role::Button)
            .aria_label(format!("{}: {}", item.label, item.name))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(TILE_WIDTH))
            .h(px(TILE_HEIGHT))
            .border_1()
            .border_color(item.color.opacity(0.55))
            .bg(theme.colors.background)
            .hover(|style| style.border_color(item.color))
            .cursor_pointer()
            .children(art);
        let (tile, bounds) = self.hover.tiles.track(&item.slot, tile, cx);
        let (slot, id) = (item.slot.clone(), item.id);
        tile.on_hover(cx.listener(move |tab, hovered: &bool, window, cx| {
            tab.set_hover(&slot, *hovered, Rc::clone(&bounds), Some(window), cx);
        }))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(OverviewEvent::Open(SwitcherTarget::Item(id)));
        }))
        .into_any_element()
    }

    /// The icon of `slot`, for an item without art.
    fn slot_icon(&self, slot: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let session = self.session.read(cx);
        let build = session.build()?;
        let manifest = session
            .build_session()
            .assets()
            .game_asset_manifest(build.game)
            .ok()
            .flatten();
        render_slot_icon(
            manifest.as_deref(),
            slot,
            equipped_item_hint(build, slot),
            ART * 0.7,
        )
    }

    fn open_gear(cx: &Context<Self>) -> Button {
        go(
            "overview-open-gear",
            "Open gear",
            GEAR_PAGE.icon(),
            OverviewEvent::Open(SwitcherTarget::Page(GEAR_PAGE)),
            cx,
        )
    }

    pub(super) fn render_gear(
        &self,
        gear: &[GearItem],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tiles: Vec<AnyElement> = gear
            .iter()
            .map(|item| self.render_gear_item(item, window, cx))
            .collect();
        panel("Gear", GEAR_PAGE.icon(), GEAR_PAGE.hue())
            .action(Self::open_gear(cx))
            .child(if tiles.is_empty() {
                note("No item is equipped.", Theme::get(cx))
            } else {
                div().flex().flex_wrap().gap(px(6.)).children(tiles)
            })
            .into_any_element()
    }
}
