//! The header of the atlas tree window: the game, `Atlas trees`, Save, Save As, Undo, Redo, the
//! name of the atlas tree, the points, the tree variant, and the loadouts.

use gpui::{Context, Div, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px};
use pob_session::AtlasSnapshot;
use rubigo::{Button, Theme};

use super::labels::{document_label, points_label};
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
            .text_size(px(13.))
            .child(div().flex_none().w(px(66.)).child(self.game_select.clone()))
            .child(self.render_actions(snapshot, cx));
        let Some(snapshot) = snapshot else {
            return bar;
        };
        bar.child(render_name(snapshot, cx))
            .child(render_points(snapshot, cx))
            .child(
                div()
                    .flex_none()
                    .w(px(VARIANT_SELECT_WIDTH_PX))
                    .child(self.variant_select.clone()),
            )
            .child(Self::render_loadout_buttons(&snapshot.tree, cx))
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
                .text_size(px(13.))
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
                .text_size(px(14.))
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
