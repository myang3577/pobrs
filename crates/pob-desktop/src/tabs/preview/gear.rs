//! The Gear section of the Preview tab and the card of its hovered item.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, Div, FontWeight, IntoElement, Pixels, SharedString, Window,
    div, prelude::*, px,
};
use pob_session::BuildView;
use pob_session::views::preview::{PreviewGearEntry, preview_gear};
use rubigo::Theme;

use super::PreviewTab;
use super::render::{panel, section};
use crate::widgets::breakdown::bounds_probe;
use crate::widgets::form::muted;
use crate::widgets::item_card::{ItemCardView, floating_card, item_name_color};

/// Width of the slot names (`7rem`).
const SLOT_WIDTH: f32 = 112.;
/// Opacity of an inactive flask or charm.
pub(super) const DIMMED: f32 = 0.55;

/// The hovered Gear row: its key and its bounds in the window.
pub(super) struct GearHover {
    key: String,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl PreviewTab {
    fn set_gear_hover(&mut self, key: &str, hover: Option<GearHover>, cx: &mut Context<Self>) {
        match hover {
            Some(hover) => self.gear_hover = Some(hover),
            None if self.gear_hover.as_ref().is_some_and(|h| h.key == key) => {
                self.gear_hover = None;
            }
            None => return,
        }
        cx.notify();
    }

    fn render_gear_row(
        entry: &PreviewGearEntry<'_>,
        last: bool,
        theme: &Theme,
        cx: &Context<Self>,
    ) -> AnyElement {
        let key = entry.key.clone();
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let probe = Rc::clone(&bounds);
        let selector = format!("preview-gear-{key}");
        let opacity = if entry.inactive { DIMMED } else { 1. };
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .relative()
            .flex()
            .items_baseline()
            .gap(px(8.))
            .py(px(3.))
            .when(!last, |row| {
                row.border_b_1().border_color(theme.colors.hairline)
            })
            .child(
                div()
                    .flex_none()
                    .min_w(px(SLOT_WIDTH))
                    .whitespace_nowrap()
                    .opacity(opacity)
                    .text_size(theme.text.small)
                    .text_color(theme.colors.text_muted)
                    .child(entry.slot.clone()),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .opacity(opacity)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(item_name_color(&entry.item.raw))
                    .hover(Styled::underline)
                    .child(entry.item.name.clone()),
            )
            .child(bounds_probe(move |area, _| probe.set(area)))
            .on_hover(cx.listener(move |tab, hovered: &bool, _, cx| {
                let hover = hovered.then(|| GearHover {
                    key: key.clone(),
                    bounds: Rc::clone(&bounds),
                });
                tab.set_gear_hover(&key, hover, cx);
            }))
            .into_any_element()
    }

    pub(super) fn render_gear(build: &BuildView, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let entries = preview_gear(build);
        let body =
            if entries.is_empty() {
                muted("No equipped items.", cx)
            } else {
                let last = entries.len() - 1;
                panel(theme)
                    .flex()
                    .flex_col()
                    .px(px(12.))
                    .py(px(6.))
                    .children(entries.iter().enumerate().map(|(index, entry)| {
                        Self::render_gear_row(entry, index == last, theme, cx)
                    }))
            };
        section("Gear", "preview-gear", theme).child(body)
    }

    /// The card of the hovered Gear item, beside its row.
    pub(super) fn render_gear_card(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let hover = self.gear_hover.as_ref()?;
        let session = self.session.read(cx);
        let build = session.build()?;
        let entries = preview_gear(build);
        let entry = entries.iter().find(|entry| entry.key == hover.key)?;
        let item = entry.item;
        let manifest = session
            .build_session()
            .assets()
            .game_asset_manifest(build.game)
            .ok()
            .flatten();
        let mut card = ItemCardView::new(item.raw.clone(), build.item_cards.get(&item.id).cloned())
            .id("preview-gear-card")
            .manifest(manifest);
        // Jewel cards show no base lines, as on the Items tab.
        if !entry.tree_jewel {
            card = card.base(
                item.craft_state.base_name.clone(),
                item.craft_state.base_lines.clone(),
            );
        }
        let card = div()
            .debug_selector(|| "preview-gear-card".to_owned())
            .child(card);
        Some(floating_card(hover.bounds.get(), card, window))
    }
}
