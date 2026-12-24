//! The damage column of a gem row: the gain of a support, or the count of an active skill.

use gpui::{
    AnyElement, App, Context, Div, IntoElement, SharedString, div, prelude::*, px, relative,
};
use pob_core::build_xml::SkillCount;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::display::{GEM_COUNT_HELP, has_gem_count};
use rubigo::Theme;

use super::{GemRowControls, NUM_COL_W, gain_column};
use crate::tabs::skills::detail::gains::GainCell;
use crate::tabs::skills::detail::percent::{percent_color, percent_text};
use crate::tabs::skills::text_tooltip;

impl GemRowControls {
    pub(super) fn render_gain_cell(&self, gem: &GemView, cx: &Context<Self>) -> AnyElement {
        let (group, index) = (self.group_index, self.gem_index);
        let theme = Theme::get(cx);
        let cell = gain_column(self.shows_gain_bar)
            .id(SharedString::from(format!("gem-gain-{group}-{index}")))
            .debug_selector(move || format!("skills-gem-gain-{index}"))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted);
        match &self.gain {
            GainCell::Blank if has_gem_count(gem) && gem.count != SkillCount::ONE => cell
                .debug_selector(move || format!("skills-gem-count-{index}"))
                .tooltip(text_tooltip(GEM_COUNT_HELP))
                .child("Count")
                .child(
                    div()
                        .w(px(NUM_COL_W))
                        .flex_none()
                        .child(self.count_field.clone()),
                ),
            GainCell::Blank => cell,
            GainCell::Pending => cell.child("..."),
            GainCell::Note(note) => cell.child(
                div()
                    .debug_selector(move || format!("skills-gem-gain-{index}-{note}"))
                    .child(*note),
            ),
            GainCell::Gain {
                percent,
                share,
                stale,
                tooltip,
            } => cell
                .justify_end()
                .when(*stale, |cell| cell.opacity(0.5))
                .tooltip(text_tooltip(tooltip.clone()))
                .when(self.shows_gain_bar, |cell| {
                    cell.child(gain_bar(*percent, *share, cx))
                })
                .child(
                    div()
                        .debug_selector({
                            let percent = *percent;
                            move || format!("skills-gem-gain-{index}-{}", percent_text(percent))
                        })
                        .flex_none()
                        .min_w(px(54.))
                        .text_right()
                        .text_size(theme.text.size)
                        .text_color(percent_color(*percent, theme))
                        .child(percent_text(*percent)),
                ),
        }
        .into_any_element()
    }
}

fn gain_bar(percent: f64, share: f32, cx: &App) -> Div {
    let theme = Theme::get(cx);
    div()
        .flex_1()
        .min_w_0()
        .h(px(8.))
        .rounded(px(2.))
        .overflow_hidden()
        .bg(theme.colors.background)
        .child(
            div()
                .h_full()
                .w(relative(share))
                .bg(percent_color(percent, theme)),
        )
}
