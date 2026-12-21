//! The bottom bar of the atlas tree window: the node search, Reset, Fit, the active loadout, and
//! the error of the last change.

use gpui::{Context, IntoElement, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, Theme};

use super::labels::loadout_label;
use super::workspace::AtlasWorkspace;
use crate::tabs::tree::toolbar::toolbar_bar;

impl AtlasWorkspace {
    pub(super) fn render_bottom_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let controller = self.controller.read(cx);
        let loadout = controller.snapshot().and_then(|snap| {
            let tree = &snap.tree;
            let active = tree.active()?;
            Some(loadout_label(
                tree.active_loadout,
                tree.loadouts.len(),
                &active.name,
            ))
        });
        let error = controller.error().map(str::to_owned);
        let matches = self.search.matches.len();
        toolbar_bar("atlas-bottom-bar", theme)
            .flex_none()
            .child(
                div()
                    .debug_selector(|| "atlas-search".to_owned())
                    .w(px(260.))
                    .child(self.search_input.clone()),
            )
            .when(matches > 0, |bar| {
                bar.child(
                    div()
                        .text_color(theme.colors.text_muted)
                        .child(format!("{matches} matches")),
                )
            })
            .child(
                Button::new("atlas-reset", "Reset")
                    .compact()
                    .tooltip("Refund every node of the loadout")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.controller
                            .update(cx, super::controller::AtlasController::reset_loadout);
                    })),
            )
            .child(
                Button::new("atlas-fit", "Fit")
                    .compact()
                    .tooltip("Show the whole tree")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(canvas) = &this.canvas {
                            canvas.update(cx, super::canvas::AtlasTreeCanvas::fit);
                        }
                    })),
            )
            .when_some(error, |bar, error| {
                bar.child(
                    div()
                        .debug_selector(|| "atlas-error".to_owned())
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_color(theme.colors.danger)
                        .child(error),
                )
            })
            .child(
                div()
                    .debug_selector(|| "atlas-loadout-label".to_owned())
                    .ml_auto()
                    .flex_none()
                    .text_color(theme.colors.text_muted)
                    .children(loadout),
            )
    }
}
