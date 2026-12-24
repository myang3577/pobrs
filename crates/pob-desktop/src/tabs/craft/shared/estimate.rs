//! The amber "Estimate" chip: it shows next to each number and result that is not certain.

use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, SharedString, Stateful, Styled,
    Window, div, prelude::*, px,
};
use pob_session::crafting::EstimateReason;
use rubigo::{Chip, IconName, Tooltip};

use crate::widgets::colors;

/// Width of the text of the tooltip.
const TOOLTIP_WIDTH: f32 = 320.;

struct Reasons(Vec<SharedString>);

impl Render for Reasons {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Tooltip::new()
            // A text gets the height of its lines only when the width is fixed.
            .w(px(TOOLTIP_WIDTH))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.0.iter().map(|reason| div().child(reason.clone())))
    }
}

/// The chip for `reasons`, whose texts are its tooltip. `None` when there is no reason, because
/// the number is then exact.
pub(in crate::tabs::craft) fn estimate_chip(
    id: impl Into<SharedString>,
    reasons: &[EstimateReason],
) -> Option<Stateful<gpui::Div>> {
    if reasons.is_empty() {
        return None;
    }
    let id = id.into();
    let selector = id.clone();
    let texts: Vec<SharedString> = reasons.iter().map(|reason| reason.text().into()).collect();
    let warn = colors::warn();
    Some(
        div()
            .id(id)
            .debug_selector(move || selector.to_string())
            .flex_none()
            .child(
                Chip::new("Estimate")
                    .icon(IconName::Info)
                    .text_color(warn)
                    .bg(warn.opacity(0.14)),
            )
            .tooltip(move |_, cx| cx.new(|_| Reasons(texts.clone())).into()),
    )
}
