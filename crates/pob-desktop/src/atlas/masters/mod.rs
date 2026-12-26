//! The `Masters` tab of the panel (`PoE` 2): every Atlas Master with its keystones in their
//! four level rows. The button of a Master makes it the active one, whose keystones are in the
//! totals. A click picks any keystone while its Master has points left, or removes a pick; the
//! pointer on a keystone shows its stats.

mod icons;

use std::sync::Arc;

use gpui::{
    AnyElement, Context, CursorStyle, Div, ElementId, FontWeight, HighlightStyle, IntoElement,
    ObjectFit, ParentElement, Render, RenderImage, Styled, StyledImage, StyledText, Window, div,
    img, prelude::*, px,
};
use pob_build::atlas::AtlasLoadout;
use pob_build::atlas::planner::{AtlasPoints, points_of_master};
use pob_data_gen::tree::atlas::{AtlasMaster, AtlasMasterKeystone, MASTER_KEYSTONE_ROWS};
use rubigo::{Button, FocusableRow, Theme, Tooltip};

pub(super) use self::icons::MasterIcons;
use super::labels::{number_ranges, points_label};
use super::workspace::AtlasWorkspace;
use crate::tabs::tree::toolbar::panel::PANEL_PADDING;
use crate::widgets::colors;
use crate::widgets::form::toggle_button::ToggleButton;

/// The size of a keystone icon.
const ICON_SIZE_PX: f32 = 40.;
/// The keystones of a level row.
const ROW_LEN: usize = 3;

/// What a click on a keystone does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PickState {
    /// The keystone is picked. A click removes it.
    Picked,
    /// A click picks the keystone.
    Available,
    /// The Master has no points left. A click does nothing.
    Unavailable,
}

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
        let empty = AtlasLoadout::default();
        let loadout = snapshot.tree.active().unwrap_or(&empty);
        let icons = self.master_icons();
        let masters = tree.masters.iter().map(|master| {
            let points = points_of_master(master, loadout);
            let active = loadout.active_master.as_deref() == Some(master.id.as_str());
            let rows = (1..=MASTER_KEYSTONE_ROWS).map(|row| {
                let keystones = master
                    .keystones
                    .iter()
                    .filter(|keystone| keystone.row == row)
                    .map(|keystone| {
                        let state = if loadout.master_keystones.contains(&keystone.id) {
                            PickState::Picked
                        } else if points.remaining() > 0 {
                            PickState::Available
                        } else {
                            PickState::Unavailable
                        };
                        let icon_path = if state == PickState::Picked {
                            &keystone.icon_active
                        } else {
                            &keystone.icon
                        };
                        let icon = icons.and_then(|icons| icons.get(icon_path));
                        render_keystone(keystone, state, icon, cx)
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
                .child(render_master_heading(master, active, points, cx))
                .children(rows)
        });
        body.children(masters).child(render_hint(cx))
    }
}

/// The name of a Master with its picks out of its points and the button that activates it, and its
/// school. A click on the button of the active Master leaves no Master active.
fn render_master_heading(
    master: &AtlasMaster,
    active: bool,
    points: AtlasPoints,
    cx: &Context<AtlasWorkspace>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let selector = format!("atlas-master-{}", master.id);
    let next = (!active).then(|| master.id.clone());
    let activate = Button::new(
        ElementId::Name(format!("atlas-master-activate-{}", master.id).into()),
        if active { "Active" } else { "Set active" },
    )
    .aria_label(format!("{} is active", master.name))
    .pressed(active)
    .compact()
    .on_click(cx.listener(move |this, _, _, cx| {
        this.controller.update(cx, |controller, cx| {
            controller.set_active_master(next.as_deref(), cx);
        });
    }));
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .pt(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(div().flex_1().child(master.name.clone()))
                .child(points_label(points))
                .child(activate),
        )
        .child(master.description.clone())
}

/// A keystone button: its icon (the active icon while picked) and its name, gold while picked and
/// dimmed while unavailable.
fn render_keystone(
    keystone: &AtlasMasterKeystone,
    state: PickState,
    icon: Option<Arc<RenderImage>>,
    cx: &Context<AtlasWorkspace>,
) -> AnyElement {
    let theme = Theme::get(cx);
    let picked = state == PickState::Picked;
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
        .tooltip(move |_, cx| {
            let keystone = tooltip.clone();
            cx.new(|_| KeystoneTooltip(keystone)).into()
        })
        .map(|el| {
            if state == PickState::Unavailable {
                return el
                    .opacity(theme.controls.disabled_opacity)
                    .cursor(CursorStyle::OperationNotAllowed);
            }
            el.cursor_pointer()
                .hover(|style| style.bg(theme.controls.button.bg.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.controller.update(cx, |controller, cx| {
                        controller.toggle_master_keystone(&id, cx);
                    });
                }))
        })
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
            "Click a keystone to select it. You can pick any 4 for each Master. Only the active \
             Master counts in Totals.",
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
