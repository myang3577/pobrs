//! The damage column of a gem row: the gain of a support, or the count of an active skill.

use gpui::{
    AnyElement, App, Context, Div, IntoElement, SharedString, div, prelude::*, px, relative,
};
use pob_core::Game;
use pob_session::views::skill_views::GemView;
use pob_session::views::skill_views::display::{gem_count_tooltip, shows_gem_count};
use rubigo::{TextTooltip, Theme};

use super::{GemRowControls, NUM_COL_W, gain_column};
use crate::tabs::skills::detail::gains::GainCell;
use crate::widgets::colors;

impl GemRowControls {
    pub(super) fn render_gain_cell(
        &self,
        gem: Option<&GemView>,
        game: Game,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (group, index) = (self.group_index, self.gem_index);
        let theme = Theme::get(cx);
        let cell = gain_column()
            .id(SharedString::from(format!("gem-gain-{group}-{index}")))
            .debug_selector(move || format!("skills-gem-gain-{index}"))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(theme.text.small)
            .text_color(theme.colors.text_muted);
        match &self.gain {
            GainCell::Blank => match gem {
                Some(gem) if shows_gem_count(gem) => cell
                    .tooltip(text_tooltip(gem_count_tooltip(game).into()))
                    .child("Count")
                    .child(
                        div()
                            .w(px(NUM_COL_W))
                            .flex_none()
                            .child(self.count_field.clone()),
                    ),
                Some(gem) if !gem.is_support => cell.child("Active skill"),
                _ => cell,
            },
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
                .when(*stale, |cell| cell.opacity(0.5))
                .tooltip(text_tooltip(tooltip.clone()))
                .child(gain_bar(*percent, *share, cx))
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
                        .text_color(gain_color(*percent, theme))
                        .child(percent_text(*percent)),
                ),
        }
        .into_any_element()
    }
}

fn text_tooltip(text: SharedString) -> impl Fn(&mut gpui::Window, &mut App) -> gpui::AnyView {
    move |_, cx| cx.new(|_| TextTooltip(text.clone())).into()
}

/// A gain below 0.05% shows as `0%`.
fn is_zero(percent: f64) -> bool {
    percent.abs() < 0.05
}

fn percent_text(percent: f64) -> String {
    if is_zero(percent) {
        "0%".to_owned()
    } else {
        format!("{percent:+.1}%")
    }
}

fn gain_color(percent: f64, theme: &Theme) -> gpui::Hsla {
    if is_zero(percent) {
        theme.colors.text_muted
    } else if percent > 0.0 {
        colors::ok()
    } else {
        colors::stat_negative()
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
                .bg(gain_color(percent, theme)),
        )
}

#[cfg(test)]
mod tests {
    use super::percent_text;

    #[test]
    fn a_gain_has_a_sign_and_one_decimal() {
        assert_eq!(percent_text(31.42), "+31.4%");
        assert_eq!(percent_text(-4.0), "-4.0%");
        assert_eq!(percent_text(0.01), "0%");
    }
}
