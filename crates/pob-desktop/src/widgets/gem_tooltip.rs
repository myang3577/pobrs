//! Gem hover tooltip card rendering [`pob_app::GemTooltip`] lines.

use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::FluentBuilder, px, rgb,
};
use pob_app::{GemLineStyle, GemTextColor, GemTooltip, GemTooltipLine};
use rubigo::Theme;

use super::colors;

/// State of an asynchronously loaded gem tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GemTooltipState {
    /// Loading from the workbench.
    Loading,
    /// Loaded tooltip data.
    Ready(GemTooltip),
    /// Load failed with an error message.
    Error(String),
}

/// Renders one gem tooltip card for a skill granted by a passive node or gem slot.
#[derive(IntoElement)]
#[must_use]
pub struct GemTooltipCard {
    name_spec: String,
    state: GemTooltipState,
}

impl GemTooltipCard {
    /// Creates a gem tooltip card showing `state`, falling back to `name_spec` while loading.
    pub fn new(name_spec: impl Into<String>, state: GemTooltipState) -> Self {
        Self {
            name_spec: name_spec.into(),
            state,
        }
    }
}

fn span_color(color: GemTextColor, theme: &Theme) -> Hsla {
    match color {
        GemTextColor::Normal => theme.colors.text,
        GemTextColor::Label => theme.colors.text_muted,
        GemTextColor::Gem => colors::tone_color(Some("gem"), theme.colors.text),
        GemTextColor::Magic => colors::tone_color(Some("magic"), theme.colors.text),
        GemTextColor::Warning => colors::warn(),
        GemTextColor::Unsupported => colors::stat_negative(),
        GemTextColor::Unique => colors::tone_color(Some("unique"), theme.colors.text),
        GemTextColor::Description => rgb(0x9a_c5_b4).into(),
        GemTextColor::Negative => colors::danger(),
        GemTextColor::Tip => colors::ok(),
    }
}

fn render_line(line: &GemTooltipLine, index: usize, gem_color: &str, theme: &Theme) -> AnyElement {
    if line.style == GemLineStyle::Separator {
        return div()
            .my(px(3.))
            .h(px(1.))
            .w_full()
            .bg(colors::border())
            .into_any_element();
    }
    let is_name = line.style == GemLineStyle::Title && index == 0;
    let is_title = line.style == GemLineStyle::Title;
    let row = div()
        .flex()
        .flex_wrap()
        .when(is_title, |el| el.font_weight(FontWeight::BOLD))
        .when(line.style == GemLineStyle::Italic, Styled::italic)
        .when(is_name, |el| {
            el.text_size(theme.text.size)
                .text_color(colors::gem_color(Some(gem_color), theme.colors.text))
        })
        .when(!is_name, |el| el.text_size(theme.text.small))
        .children(line.spans.iter().map(|span| {
            let color = if is_name {
                colors::gem_color(Some(gem_color), theme.colors.text)
            } else {
                span_color(span.color, theme)
            };
            div().text_color(color).child(span.text.clone())
        }));
    row.into_any_element()
}

impl RenderOnce for GemTooltipCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(1.5))
            .text_size(theme.text.small)
            .line_height(gpui::relative(1.25));
        match self.state {
            GemTooltipState::Ready(tooltip) => {
                body = body.children(
                    tooltip
                        .lines
                        .iter()
                        .enumerate()
                        .map(|(ix, line)| render_line(line, ix, &tooltip.color, theme)),
                );
            }
            GemTooltipState::Loading => {
                body = append_status_message(body, self.name_spec, "Loading gem details…", theme);
            }
            GemTooltipState::Error(message) => {
                body = append_status_message(body, self.name_spec, message, theme);
            }
        }
        body
    }
}

fn append_status_message(
    body: Div,
    name_spec: String,
    detail: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    body.child(
        div()
            .font_weight(FontWeight::BOLD)
            .text_color(theme.colors.text)
            .child(name_spec),
    )
    .child(
        div()
            .text_color(theme.colors.text_muted)
            .child(detail.into()),
    )
}
