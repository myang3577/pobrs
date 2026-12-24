//! The header of the atlas tree window: the game, `Atlas trees`, Save, Save As, Undo, Redo, the
//! name of the atlas tree, the points (`PoE` 1 header or `PoE` 2 per-tree pills row), the tree
//! variant (`PoE` 1), and the loadouts.

use gpui::{
    Context, Div, ElementId, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px,
};
use pob_build::atlas::planner::AtlasTreePoints;
use pob_core::Game;
use pob_session::AtlasSnapshot;
use rubigo::{Button, Theme};

use super::labels::{
    atlas_tree_color, atlas_tree_name, atlas_tree_slug, document_label, points_label,
};
use super::workspace::{AtlasWorkspace, AtlasWorkspaceEvent};
use crate::widgets::colors;

/// The width of the variant select, which fits its longest label, `3.30 Ruthless`.
const VARIANT_SELECT_WIDTH_PX: f32 = 116.;

impl AtlasWorkspace {
    pub(super) fn render_header(&self, cx: &Context<Self>) -> Div {
        let theme = Theme::get(cx);
        let snapshot = self.controller.read(cx).snapshot();
        let bar = div()
            .debug_selector(|| "atlas-header".to_owned())
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .px(px(6.))
            .py(px(6.))
            .bg(theme.colors.surface)
            .border_b_1()
            .border_color(theme.colors.hairline)
            .text_size(px(14.))
            .child(div().flex_none().w(px(66.)).child(self.game_select.clone()))
            .child(self.render_actions(snapshot, cx));
        let Some(snapshot) = snapshot else {
            return bar;
        };
        let is_poe1 = snapshot.tree.game == Game::Poe1;
        bar.child(render_name(snapshot, cx))
            .when(is_poe1, |bar| {
                bar.child(render_points(snapshot, cx)).child(
                    div()
                        .debug_selector(|| "atlas-variant-select".to_owned())
                        .flex_none()
                        .w(px(VARIANT_SELECT_WIDTH_PX))
                        .child(self.variant_select.clone()),
                )
            })
            .child(Self::render_loadout_buttons(&snapshot.tree, cx))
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

    fn render_actions(&self, snapshot: Option<&AtlasSnapshot>, cx: &Context<Self>) -> Div {
        let busy = self.controller.read(cx).is_busy();
        let is_named = snapshot.is_some_and(|snap| snap.saved_name.is_some());
        let is_dirty = snapshot.is_some_and(|snap| snap.is_dirty);
        let can_undo = snapshot.is_some_and(|snap| snap.can_undo);
        let can_redo = snapshot.is_some_and(|snap| snap.can_redo);
        let action = |id: &'static str, label: &'static str| {
            Button::new(id, label)
                .compact()
                .px(px(4.))
                .text_size(px(14.))
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(
                action("atlas-home", "Atlas trees")
                    .tooltip("Atlas home page")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AtlasWorkspaceEvent::OpenHome))),
            )
            .child(divider())
            .child(
                action("atlas-save", "Save")
                    .tooltip("Save atlas tree (Ctrl/Cmd+S)")
                    .disabled(busy || (is_named && !is_dirty))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AtlasWorkspaceEvent::Save))),
            )
            .child(divider())
            .child(
                action("atlas-save-as", "Save As")
                    .disabled(busy || !is_named)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AtlasWorkspaceEvent::SaveAs))),
            )
            .child(divider())
            .child(
                action("atlas-undo", "Undo")
                    .tooltip("Undo (Ctrl/Cmd+Z)")
                    .disabled(!can_undo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller
                            .update(cx, super::controller::AtlasController::undo);
                    })),
            )
            .child(divider())
            .child(
                action("atlas-redo", "Redo")
                    .tooltip("Redo (Ctrl/Cmd+Shift+Z)")
                    .disabled(!can_redo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller
                            .update(cx, super::controller::AtlasController::redo);
                    })),
            )
    }
}

/// `Atlas tree: ● <name>`, gold, with the dot while the tree has unsaved changes.
fn render_name(snapshot: &AtlasSnapshot, cx: &Context<AtlasWorkspace>) -> impl IntoElement {
    let theme = Theme::get(cx);
    let name = document_label(snapshot.saved_name.as_deref());
    let label = if snapshot.is_dirty {
        format!("● {name}")
    } else {
        name.to_owned()
    };
    div()
        .flex()
        .flex_1()
        .min_w(px(100.))
        .items_center()
        .gap(px(4.))
        .text_size(theme.text.compact)
        .child(
            div()
                .flex_none()
                .text_color(theme.colors.text_muted)
                .child("Atlas tree:"),
        )
        .child(
            div()
                .debug_selector(|| "atlas-name".to_owned())
                .flex_1()
                .min_w(px(56.))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors::warn())
                .child(label),
        )
}

/// The used points and the budget in mono, in the error color while over the budget.
fn render_points(snapshot: &AtlasSnapshot, cx: &Context<AtlasWorkspace>) -> impl IntoElement {
    let theme = Theme::get(cx);
    let over = snapshot.points.is_over_budget();
    div()
        .debug_selector(|| "atlas-points".to_owned())
        .flex_none()
        .px(px(4.))
        .font_family(theme.text.mono_family.clone())
        .text_color(if over {
            theme.colors.danger
        } else {
            theme.colors.text
        })
        .child(points_label(snapshot.points))
}

fn divider() -> impl IntoElement {
    div().w(px(1.)).h(px(16.)).bg(colors::action_divider())
}
