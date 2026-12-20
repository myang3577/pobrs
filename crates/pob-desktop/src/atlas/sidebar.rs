//! The totals sidebar of the atlas tree window: the summed stats and the allocated keystones of
//! the active loadout.

use gpui::{Context, FontWeight, IntoElement, ParentElement, Styled, div, prelude::*, px};
use rubigo::Theme;

use super::labels::split_leading_value;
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
        let mono = theme.text.mono_family.clone();
        let lines = totals.stats.iter().enumerate().map(|(index, line)| {
            let (value, text) = split_leading_value(&line.text);
            div()
                .debug_selector(move || format!("atlas-total-{index}"))
                .flex()
                .items_start()
                .gap(px(8.))
                .child(div().flex_1().min_w_0().child(text.to_owned()))
                .when_some(value, |row, value| {
                    row.child(
                        div()
                            .flex_none()
                            .font_family(mono.clone())
                            .text_color(theme.colors.text)
                            .child(value.to_owned()),
                    )
                })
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
            .child(self.render_links_footer(cx))
    }
}
