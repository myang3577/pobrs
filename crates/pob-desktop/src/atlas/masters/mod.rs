//! The `Masters` tab of the panel (`PoE` 2): every Atlas Master with its keystones in their
//! four level rows. All Masters are active at once. A click picks a keystone, which replaces the
//! other pick of its Master in the same row, or removes it; the pointer on a keystone shows its
//! stats.

mod icons;

use std::collections::BTreeSet;
use std::sync::Arc;

use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, HighlightStyle, IntoElement, ObjectFit,
    ParentElement, Render, RenderImage, Styled, StyledImage, StyledText, Window, div, img,
    prelude::*, px,
};
use pob_data_gen::tree::atlas::{AtlasMaster, AtlasMasterKeystone, MASTER_KEYSTONE_ROWS};
use rubigo::{FocusableRow, Theme, Tooltip};

pub(super) use self::icons::MasterIcons;
use super::labels::number_ranges;
use super::workspace::AtlasWorkspace;
use crate::tabs::tree::toolbar::panel::PANEL_PADDING;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;

/// The size of a keystone icon.
const ICON_SIZE_PX: f32 = 40.;
/// The keystones of a level row.
const ROW_LEN: usize = 3;

impl AtlasWorkspace {
    /// The scrollable body of the `Masters` tab.
    pub(super) fn render_masters_body(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let body = div()
            .id("atlas-masters")
            .debug_selector(|| "atlas-masters".to_owned())
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .gap(px(6.))
            .px(PANEL_PADDING)
            .pb(PANEL_PADDING)
            .overflow_y_scroll()
            .text_size(theme.text.compact)
            .text_color(theme.colors.text_muted);
        let Some((snapshot, tree)) = self.open_tree(cx) else {
            return body;
        };
        let empty = BTreeSet::new();
        let picks = snapshot
            .tree
            .active()
            .map_or(&empty, |loadout| &loadout.master_keystones);
        let icons = self.master_icons();
        let masters = tree.masters.iter().map(|master| {
            let used = master
                .keystones
                .iter()
                .filter(|keystone| picks.contains(&keystone.id))
                .count();
            let rows = (1..=MASTER_KEYSTONE_ROWS).map(|row| {
                let keystones = master
                    .keystones
                    .iter()
                    .filter(|keystone| keystone.row == row)
                    .map(|keystone| {
                        let picked = picks.contains(&keystone.id);
                        let icon_path = if picked {
                            &keystone.icon_active
                        } else {
                            &keystone.icon
                        };
                        let icon = icons.and_then(|icons| icons.get(icon_path));
                        render_keystone(keystone, picked, icon, cx)
                    });
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(caption(format!("Level {row}"), cx))
                    .child(
                        div()
                            .grid()
                            .grid_cols(u16::try_from(ROW_LEN).unwrap_or(u16::MAX))
                            .gap(px(6.))
                            .children(keystones),
                    )
            });
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .pb(px(8.))
                .child(render_master_heading(master, used, cx))
                .children(rows)
        });
        body.children(masters).child(render_hint(cx))
    }
}

/// The name of a Master with its picks out of its rows, and its school.
fn render_master_heading(
    master: &AtlasMaster,
    used: usize,
    cx: &Context<AtlasWorkspace>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let selector = format!("atlas-master-{}", master.id);
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .pt(px(4.))
        .child(
            div()
                .flex()
                .justify_between()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(master.name.clone())
                .child(format!("{used}/{MASTER_KEYSTONE_ROWS}")),
        )
        .child(master.description.clone())
}

/// A keystone button: its icon (the active icon while picked) and its name, gold while picked.
fn render_keystone(
    keystone: &AtlasMasterKeystone,
    picked: bool,
    icon: Option<Arc<RenderImage>>,
    cx: &Context<AtlasWorkspace>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let selector = format!("atlas-master-pick-{}", keystone.id);
    let id = keystone.id.clone();
    let tooltip = keystone.clone();
    div()
        .id(ElementId::Name(selector.clone().into()))
        .debug_selector(move || selector.clone())
        .toggle_button(picked)
        .aria_label(keystone.name.clone())
        .focusable_row(theme)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .px(px(4.))
        .py(px(6.))
        .border_1()
        .border_color(if picked {
            colors::warn()
        } else {
            colors::border()
        })
        .text_size(px(12.5))
        .text_color(if picked {
            colors::warn()
        } else {
            theme.colors.text_muted
        })
        .text_center()
        .cursor_pointer()
        .hover(|style| style.bg(theme.controls.button.bg.hover))
        .tooltip(move |_, cx| {
            let keystone = tooltip.clone();
            cx.new(|_| KeystoneTooltip(keystone)).into()
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.controller.update(cx, |controller, cx| {
                controller.toggle_master_keystone(&id, cx);
            });
        }))
        .child(div().size(px(ICON_SIZE_PX)).when_some(icon, |el, icon| {
            el.child(
                img(icon)
                    .size(px(ICON_SIZE_PX))
                    .object_fit(ObjectFit::Contain),
            )
        }))
        .child(keystone.name.clone())
        .into_any_element()
}

/// The note under the Masters: what a click does.
fn render_hint(cx: &Context<AtlasWorkspace>) -> impl IntoElement {
    let theme = Theme::get(cx);
    div()
        .debug_selector(|| "atlas-master-hint".to_owned())
        .pt(px(6.))
        .text_size(px(13.))
        .text_color(theme.colors.text_muted)
        .child(
            "Click a keystone to select it (one per level for each Master). Selected keystones \
             are included in Totals.",
        )
}

/// A muted caption, as `Level 1`.
fn caption(text: String, cx: &Context<AtlasWorkspace>) -> Div {
    let theme = Theme::get(cx);
    div()
        .pt(px(4.))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.colors.text_muted)
        .child(text)
}

/// The tooltip of a keystone: its name, its level, its stats with their numbers in the value
/// color, and its flavor text.
struct KeystoneTooltip(AtlasMasterKeystone);

impl Render for KeystoneTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let keystone = &self.0;
        let value = HighlightStyle {
            color: Some(colors::stat_value()),
            ..HighlightStyle::default()
        };
        let stats = keystone.stats.iter().map(|line| {
            let numbers = number_ranges(line).into_iter().map(|range| (range, value));
            div().child(StyledText::new(line.clone()).with_highlights(numbers))
        });
        let selector = format!("atlas-master-tooltip-{}", keystone.id);
        div().debug_selector(move || selector.clone()).child(
            Tooltip::new()
                .max_w(px(320.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors::warn())
                        .child(keystone.name.clone()),
                )
                .child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .child(format!("Level {} keystone", keystone.row)),
                )
                .children(stats)
                .when(!keystone.flavor_text.is_empty(), |el| {
                    el.child(
                        div()
                            .italic()
                            .text_color(theme.colors.text_muted)
                            .child(keystone.flavor_text.clone()),
                    )
                }),
        )
    }
}
