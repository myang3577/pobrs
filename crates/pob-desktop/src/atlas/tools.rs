//! The groups that float over the atlas tree: the tree tools, and the zoom buttons with the
//! points.

use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_core::Game;
use pob_session::AtlasSnapshot;
use rubigo::{IconName, Theme};

use super::controller::AtlasController;
use super::labels::loadout_label;
use super::workspace::AtlasWorkspace;
use crate::tabs::tree::toolbar::float::{float_group, icon_tool, status_layer, tools_layer};

/// The width of the variant select, which fits its longest label, `3.30 Ruthless`.
const VARIANT_SELECT_WIDTH_PX: f32 = 136.;

impl AtlasWorkspace {
    /// The groups at the top of the tree.
    pub(super) fn render_tools(&self, cx: &Context<Self>) -> Div {
        let controller = self.controller.read(cx);
        let snapshot = controller.snapshot();
        let tools = snapshot.map(|snapshot| self.render_tool_group(snapshot, cx));
        let error = controller.error().map(|error| {
            float_group("atlas-error", cx)
                .px(px(12.))
                .text_color(Theme::get(cx).colors.danger)
                .child(error.to_owned())
                .into_any_element()
        });
        tools_layer(tools.into_iter().chain(error), cx)
    }

    /// The tree variant (`PoE` 1), the loadouts, and the reset of the loadout.
    fn render_tool_group(&self, snapshot: &AtlasSnapshot, cx: &Context<Self>) -> AnyElement {
        float_group("atlas-tools", cx)
            .when(snapshot.tree.game == Game::Poe1, |group| {
                group.child(
                    div()
                        .debug_selector(|| "atlas-variant-select".to_owned())
                        .flex_none()
                        .w(px(VARIANT_SELECT_WIDTH_PX))
                        .child(self.variant_select.clone()),
                )
            })
            .child(Self::render_loadout_buttons(&snapshot.tree, cx))
            .child(
                icon_tool(
                    "atlas-reset",
                    "Refund every node of this loadout",
                    IconName::RotateCcw,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.controller.update(cx, AtlasController::reset_loadout);
                })),
            )
            .into_any_element()
    }

    /// The groups at the bottom of the tree: the zoom buttons, the points, and the loadout.
    pub(super) fn render_status(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let snapshot = self.controller.read(cx).snapshot();
        let loadout = snapshot.and_then(|snapshot| {
            let tree = &snapshot.tree;
            let active = tree.active()?;
            Some(loadout_label(
                tree.active_loadout,
                tree.loadouts.len(),
                &active.name,
            ))
        });
        let status = float_group("atlas-status", cx)
            .child(
                icon_tool("atlas-zoom-in", "Zoom in", IconName::Plus)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(true, cx))),
            )
            .child(
                icon_tool("atlas-zoom-out", "Zoom out", IconName::Minus)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(false, cx))),
            )
            .child(
                icon_tool(
                    "atlas-fit",
                    "Show the whole atlas tree",
                    IconName::Maximize2,
                )
                .on_click(cx.listener(|this, _, _, cx| this.fit_all(cx))),
            )
            .children(snapshot.map(|snapshot| render_points(snapshot, cx)))
            .child(
                div()
                    .debug_selector(|| "atlas-loadout-label".to_owned())
                    .px(px(6.))
                    .text_color(theme.colors.text_muted)
                    .children(loadout),
            );
        status_layer([status.into_any_element()])
    }
}

/// The used points and the budget, in the error color while over the budget.
fn render_points(snapshot: &AtlasSnapshot, cx: &Context<AtlasWorkspace>) -> impl IntoElement {
    let theme = Theme::get(cx);
    let points = snapshot.points;
    div()
        .debug_selector(|| "atlas-points".to_owned())
        .flex()
        .gap(px(4.))
        .px(px(6.))
        .text_color(theme.colors.text_muted)
        .child(
            div()
                .font_weight(theme.text.section_weight)
                .text_color(if points.is_over_budget() {
                    theme.colors.danger
                } else {
                    theme.colors.text
                })
                .child(points.used.to_string()),
        )
        .child(format!("of {} points", points.budget))
}
