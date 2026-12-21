//! The `Masters` tab of the sidebar (`PoE` 2): the Atlas Master of the active loadout (`None` or
//! one of the Masters) and its keystones in their four level rows. A click picks or removes a
//! keystone, up to the Master points; the pointer on a keystone shows its stats.

mod icons;

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, HighlightStyle, IntoElement, ObjectFit,
    ParentElement, Render, RenderImage, Role, Styled, StyledImage, StyledText, Window, div, img,
    prelude::*, px,
};
use pob_build::atlas::planner::AtlasPoints;
use pob_data_gen::tree::atlas::{AtlasMaster, AtlasMasterKeystone, MASTER_KEYSTONE_ROWS};
use rubigo::{Button, Theme, Tooltip};

pub(super) use self::icons::MasterIcons;
use super::labels::number_ranges;
use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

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
            .p(px(10.))
            .overflow_y_scroll()
            .text_size(theme.text.compact)
            .text_color(theme.colors.text_muted);
        let Some((snapshot, tree)) = self.open_tree(cx) else {
            return body;
        };
        let picks = snapshot
            .tree
            .active()
            .and_then(|loadout| loadout.master.as_ref());
        let master = picks.and_then(|picks| tree.master(&picks.master));
        let radio = render_master_radio(&tree.masters, master.map(|m| m.id.as_str()), cx);
        let body = body.child(radio);
        let (Some(master), Some(picks)) = (master, picks) else {
            return body.child("Choose a Master to pick its keystones.");
        };
        let icons = self.master_icons();
        let rows = (1..=MASTER_KEYSTONE_ROWS).map(|row| {
            let keystones = master
                .keystones
                .iter()
                .filter(|keystone| keystone.row == row)
                .map(|keystone| {
                    let picked = picks.keystones.contains(&keystone.id);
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
                .child(caption(format!("LEVEL {row}"), cx))
                .child(
                    div()
                        .grid()
                        .grid_cols(u16::try_from(ROW_LEN).unwrap_or(u16::MAX))
                        .gap(px(6.))
                        .children(keystones),
                )
        });
        body.child(
            div()
                .debug_selector(|| "atlas-master-description".to_owned())
                .pb(px(4.))
                .child(format!(
                    "{} · {} points, any row",
                    master.description, snapshot.master_points.budget
                )),
        )
        .children(rows)
        .child(render_hint(snapshot.master_points, cx))
    }
}

/// The radio of the Masters: `None` first, then each Master.
fn render_master_radio(
    masters: &[AtlasMaster],
    selected: Option<&str>,
    cx: &Context<AtlasWorkspace>,
) -> impl IntoElement {
    let theme = Theme::get(cx);
    let options = std::iter::once((None, "None".to_owned())).chain(
        masters
            .iter()
            .map(|master| (Some(master.id.clone()), master.name.clone())),
    );
    let buttons = options.map(|(id, name)| {
        let checked = id.as_deref() == selected;
        let slug = id.clone().unwrap_or_else(|| "none".to_owned());
        Button::new(ElementId::Name(format!("atlas-master-{slug}").into()), name)
            .compact()
            .flex_1()
            .pressed(checked)
            .when(checked, |button| {
                button
                    .bg(theme.colors.text)
                    .text_color(theme.colors.background)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if checked {
                    return;
                }
                let id = id.clone();
                this.controller.update(cx, |controller, cx| {
                    controller.set_master(id.as_deref(), cx);
                });
            }))
            .into_any_element()
    });
    div()
        .id("atlas-master-radio")
        .role(Role::RadioGroup)
        .aria_label("Atlas Master")
        .flex()
        .flex_none()
        .gap(px(2.))
        .mt(px(4.))
        .p(px(1.))
        .border_1()
        .border_color(colors::border())
        .children(buttons)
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
        .role(Role::Button)
        .aria_label(keystone.name.clone())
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
        .text_size(px(11.))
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

/// The note under the rows: what a click does, or that the Master points are all used.
fn render_hint(points: AtlasPoints, cx: &Context<AtlasWorkspace>) -> impl IntoElement {
    let theme = Theme::get(cx);
    let text = if points.used >= points.budget {
        format!(
            "{} Remove a keystone to pick another.",
            points_used_message(points.budget)
        )
    } else {
        "Click a keystone to pick it. Picked keystones join the Totals.".to_owned()
    };
    div()
        .debug_selector(|| "atlas-master-hint".to_owned())
        .pt(px(6.))
        .text_size(px(12.))
        .text_color(theme.colors.text_muted)
        .child(text)
}

/// The message that refuses a keystone pick past the `budget` Master points.
pub(super) fn points_used_message(budget: usize) -> String {
    format!("All {budget} Master points are used.")
}

/// A muted caption in capitals, as `LEVEL 1`.
fn caption(text: String, cx: &Context<AtlasWorkspace>) -> Div {
    let theme = Theme::get(cx);
    div()
        .pt(px(4.))
        .text_size(px(11.))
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
