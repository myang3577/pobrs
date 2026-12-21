//! The totals sidebar of the atlas tree window: the summed stats, with their numbers in the value
//! color, and the allocated keystones of the active loadout.

use gpui::{
    Context, FontWeight, HighlightStyle, IntoElement, ParentElement, Styled, StyledText, div,
    prelude::*, px,
};
use rubigo::Theme;

use super::labels::number_ranges;
use super::workspace::AtlasWorkspace;
use crate::widgets::colors;

/// The width of the sidebar.
const SIDEBAR_WIDTH_PX: f32 = 300.;

impl AtlasWorkspace {
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let totals = self
            .controller
            .read(cx)
            .snapshot()
            .map_or_default(|snap| snap.totals.clone());
        let heading = |text: &'static str| {
            div()
                .pt(px(4.))
                .text_size(theme.text.size)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text)
                .child(text)
        };
        let value = HighlightStyle {
            color: Some(colors::stat_value()),
            ..HighlightStyle::default()
        };
        let lines = totals.stats.iter().enumerate().map(|(index, line)| {
            let numbers = number_ranges(&line.text)
                .into_iter()
                .map(|range| (range, value));
            div()
                .debug_selector(move || format!("atlas-total-{index}"))
                .child(StyledText::new(line.text.clone()).with_highlights(numbers))
        });
        let keystones = totals.keystones.iter().map(|keystone| {
            div()
                .text_color(colors::warn())
                .font_weight(FontWeight::SEMIBOLD)
                .child(keystone.name.clone())
        });
        let empty = |text: &'static str| div().text_color(theme.colors.text_muted).child(text);
        let body = div()
            .id("atlas-sidebar-body")
            .flex()
            .flex_1()
            .flex_col()
            .min_h_0()
            .gap(px(4.))
            .p(px(10.))
            .overflow_y_scroll()
            .text_size(theme.text.compact)
            .text_color(theme.colors.text_muted)
            .child(heading("Totals"))
            .when(totals.stats.is_empty(), |el| {
                el.child(empty("No allocated stats."))
            })
            .children(lines)
            .child(heading("Keystones"))
            .when(totals.keystones.is_empty(), |el| {
                el.child(empty("No allocated keystones."))
            })
            .children(keystones);
        div()
            .id("atlas-sidebar")
            .debug_selector(|| "atlas-sidebar".to_owned())
            .flex()
            .flex_none()
            .flex_col()
            .w(px(SIDEBAR_WIDTH_PX))
            .min_h_0()
            .bg(theme.colors.surface)
            .border_r_1()
            .border_color(theme.colors.hairline)
            .child(body)
            .child(Self::render_links_footer(cx))
    }
}
