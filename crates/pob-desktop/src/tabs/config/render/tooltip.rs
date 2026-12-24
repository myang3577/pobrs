//! The tooltip of an option: its full label, its help, and the stat change of a click on it.

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, Styled, anchored, deferred,
    div, prelude::*, px, relative,
};
use pob_data_gen::game_data::ConfigOptionKind;
use pob_session::views::config_tab::tooltip::{TooltipLine, TooltipTone};
use rubigo::Theme;

use super::super::ConfigTab;
use super::super::row::{OptionModel, tooltip_lines};
use crate::widgets::colors;

/// Least width of an option tooltip (18rem).
pub(crate) const MIN_WIDTH: f32 = 288.;
/// Largest width of the tooltip of an option of the page.
const MAX_WIDTH: f32 = 440.;
/// Text size of an option tooltip (0.85rem).
pub(crate) const TEXT_SIZE: f32 = 13.6;
/// Gap between a tooltip and its row.
const ROW_GAP: f32 = 4.;
/// Gap between a tooltip and the window edge.
const WINDOW_GAP: f32 = 8.;

fn tooltip_line(line: &TooltipLine, theme: &Theme) -> Div {
    let color = match line.tone {
        TooltipTone::Plain => theme.colors.text,
        TooltipTone::Tip => colors::ok(),
        TooltipTone::Danger => colors::danger(),
    };
    div().text_color(color).child(line.text.clone())
}

/// A tooltip surface with the text size of the option tooltips.
pub(crate) fn tooltip_surface(theme: &Theme) -> Div {
    div()
        .min_w(px(MIN_WIDTH))
        .px(px(9.6))
        .py(px(6.4))
        .rounded(theme.border.radius)
        .bg(theme.colors.surface)
        .border_1()
        .border_color(theme.colors.border_strong)
        .text_size(px(TEXT_SIZE))
        .line_height(relative(theme.text.line_height))
        .text_color(theme.colors.text)
}

/// The help of an option below its row.
pub(crate) fn option_tooltip(lines: &[TooltipLine], theme: &Theme) -> Div {
    tooltip_surface(theme)
        .absolute()
        .children(lines.iter().map(|line| tooltip_line(line, theme)))
}

impl ConfigTab {
    /// The tooltip of `option` while its row is hovered or its list is open. The tooltip of a list
    /// can be long, so it shows beside the row, on the side with space, and covers no entry.
    pub(super) fn render_tooltip(
        &self,
        option: &OptionModel,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let id = &option.option.id;
        if !self.hover.shows(id) {
            return None;
        }
        let build = self.session.read(cx).build()?;
        let theme = Theme::get(cx);
        let lines = tooltip_lines(option, self.hover.pointed(id), build);
        let diff = self.preview.read(cx).diff(option.diff_heading(), cx);
        // A row shows its whole name, but a tile can cut it.
        let row = option.option.kind != ConfigOptionKind::Check;
        let named = option.option.label.trim_end_matches(':') == option.name;
        if row && named && lines.is_empty() && diff.is_none() {
            return None;
        }
        let tooltip = tooltip_surface(theme)
            .debug_selector(|| "config-option-tooltip".to_owned())
            .max_w(px(MAX_WIDTH))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(option.option.label.clone()),
            )
            .children(lines.iter().map(|line| tooltip_line(line, theme)))
            .children(diff);
        let (place, corner) = if option.option.kind != ConfigOptionKind::List {
            let below = div().top_full().left_0().mt(px(ROW_GAP));
            (below, gpui::Anchor::TopLeft)
        } else if self.reveal.left_of(id) > px(MAX_WIDTH + ROW_GAP + WINDOW_GAP) {
            let left = div().top_0().left(px(-ROW_GAP));
            (left, gpui::Anchor::TopRight)
        } else {
            let right = div().top_0().left_full().ml(px(ROW_GAP));
            (right, gpui::Anchor::TopLeft)
        };
        Some(
            place
                .absolute()
                .child(
                    deferred(
                        anchored()
                            .anchor(corner)
                            .snap_to_window_with_margin(px(WINDOW_GAP))
                            .child(tooltip),
                    )
                    .with_priority(rubigo::layers::TOOLTIP),
                )
                .into_any_element(),
        )
    }
}
