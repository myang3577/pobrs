//! The bar of the atlas tree window: the tree variant (`PoE` 1), the per-tree points (`PoE` 2),
//! and the loadouts.

use gpui::{
    Context, Div, ElementId, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px,
};
use pob_build::atlas::planner::AtlasTreePoints;
use pob_core::Game;
use rubigo::Theme;

use super::labels::{atlas_tree_color, atlas_tree_name, atlas_tree_slug, points_label};
use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

/// The width of the variant select, which fits its longest label, `3.30 Ruthless`.
const VARIANT_SELECT_WIDTH_PX: f32 = 116.;

impl AtlasWorkspace {
    /// The bar over the canvas: the tree variant (`PoE` 1) and the loadouts.
    pub(super) fn render_header(&self, cx: &Context<Self>) -> Option<Div> {
        let theme = Theme::get(cx);
        let snapshot = self.controller.read(cx).snapshot()?;
        let is_poe1 = snapshot.tree.game == Game::Poe1;
        Some(
            div()
                .debug_selector(|| "atlas-header".to_owned())
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .bg(theme.colors.surface)
                .border_b_1()
                .border_color(theme.colors.hairline)
                .when(is_poe1, |bar| {
                    bar.child(
                        div()
                            .debug_selector(|| "atlas-variant-select".to_owned())
                            .flex_none()
                            .w(px(VARIANT_SELECT_WIDTH_PX))
                            .child(self.variant_select.clone()),
                    )
                })
                .child(Self::render_loadout_buttons(&snapshot.tree, cx)),
        )
    }

    /// Per-tree point pills row shown under the header when the Atlas has sub-trees (`PoE` 2).
    /// Clicking a pill fits that tree on the canvas.
    pub(super) fn render_tree_pills(&self, cx: &Context<Self>) -> Option<Div> {
        let snapshot = self.controller.read(cx).snapshot()?;
        if snapshot.tree_points.len() <= 1 {
            return None;
        }
        let theme = Theme::get(cx);
        let focused = self.focused_tree;
        let pills = snapshot
            .tree_points
            .iter()
            .map(|entry| Self::render_tree_pill(entry, focused == Some(entry.root), cx));
        Some(
            div()
                .debug_selector(|| "atlas-tree-pills".to_owned())
                .flex()
                .flex_none()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .px(px(12.))
                .py(px(6.))
                .bg(theme.colors.surface)
                .border_b_1()
                .border_color(theme.colors.hairline)
                .child(
                    div()
                        .mr(px(4.))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text_muted)
                        .child("POINTS"),
                )
                .children(pills),
        )
    }

    fn render_tree_pill(
        entry: &AtlasTreePoints,
        is_focused: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let theme = Theme::get(cx);
        let root = entry.root;
        let name = atlas_tree_name(entry.name.as_deref()).to_owned();
        let slug = atlas_tree_slug(entry.subtree_id.as_deref());
        let dot_color = atlas_tree_color(entry.subtree_id.as_deref());
        let count_color = if entry.points.is_over_budget() {
            theme.colors.danger
        } else if entry.points.used > 0 {
            theme.colors.text
        } else {
            theme.colors.text_muted
        };
        let selector = format!("atlas-pill-{slug}");
        div()
            .id(ElementId::Name(selector.clone().into()))
            .debug_selector(move || selector.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .py(px(3.))
            .border_1()
            .border_color(if is_focused {
                theme.colors.text
            } else {
                colors::border()
            })
            .cursor_pointer()
            .hover(|style| style.bg(theme.controls.button.bg.hover))
            .text_size(theme.text.compact)
            .text_color(theme.colors.text)
            .on_click(cx.listener(move |this, _, _, cx| this.fit_tree(root, cx)))
            .child(div().size(px(8.)).rounded_full().bg(dot_color))
            .child(name)
            .child(
                div()
                    .font_family(theme.text.mono_family.clone())
                    .text_color(count_color)
                    .child(points_label(entry.points)),
            )
    }
}
