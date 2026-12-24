//! The controls above the list: what gives the modifiers, and the search.

use gpui::{Context, Div, ParentElement, Styled, div, prelude::*, px};
use rubigo::{Button, IconName};

use super::pool::Source;
use super::{CALCULATING, Modifiers};
use crate::tabs::craft::shared::estimate::estimate_chip;
use crate::widgets::form::muted;
use crate::widgets::form::view_switch::view_switch;

/// The least width of the search.
const SEARCH_WIDTH: f32 = 200.;

impl Modifiers {
    /// The source, the search, and what the chances mean.
    pub(super) fn render_controls(&self, cx: &Context<Self>) -> Div {
        let any = self.source == Source::AnyRoll;
        let sources = [
            (
                Button::new("craft-pool-any", "Any random roll")
                    .icon(IconName::Sparkles)
                    .on_click(cx.listener(|part, _, _, cx| part.show_source(Source::AnyRoll, cx))),
                any,
            ),
            (
                Button::new("craft-pool-method", "One method…")
                    .icon(IconName::Hammer)
                    .on_click(cx.listener(|part, _, window, cx| part.choose_method(window, cx))),
                !any,
            ),
        ];
        let reasons = self.pool().map_or(&[][..], |pool| &pool.reasons);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(view_switch(sources, cx).flex_none())
                    .child(
                        div()
                            .debug_selector(|| "craft-pool-search".to_owned())
                            .flex_1()
                            .min_w(px(SEARCH_WIDTH))
                            .child(self.search.clone()),
                    )
                    .children(estimate_chip("craft-pool-estimate", reasons)),
            )
            .child(muted(self.meaning(), cx).debug_selector(|| {
                let state = if self.is_stale() { "old" } else { "current" };
                format!("craft-pool-{state}")
            }))
    }

    /// What the chances of the list are.
    fn meaning(&self) -> String {
        if self.is_stale() {
            return CALCULATING.to_owned();
        }
        let text = match &self.source {
            Source::AnyRoll => "The chance that the next random modifier is this one.".to_owned(),
            Source::Method { name, .. } => {
                format!("{name}: the chance that the item has the modifier after one use.")
            }
            Source::NewValues => "Divine Orb".to_owned(),
        };
        if self.pool().is_some_and(|pool| pool.reveals) {
            format!("{text} A reveal counts its first option.")
        } else {
            text
        }
    }
}
