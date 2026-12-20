//! The stat changes of an item on its card: one section for each change, as compact badges.

use gpui::{
    AnyElement, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, div,
    px, rgb,
};
use pob_build::{ItemComparison, PreviewStatDelta};
use pob_session::views::items::pool::comparison_heading;
use rubigo::Theme;

use crate::widgets::colors;

/// One stat-change section, such as `Equip in Ring 2 (replacing Ruby Ring)`.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemDiffSection {
    /// The change, without the colon.
    pub heading: String,
    /// The changed stats.
    pub deltas: Vec<PreviewStatDelta>,
}

impl ItemDiffSection {
    /// The sections of the changes of an item, in the order of the calculation.
    #[must_use]
    pub fn from_comparisons(comparisons: &[ItemComparison]) -> Vec<Self> {
        comparisons
            .iter()
            .map(|comparison| Self {
                heading: comparison_heading(comparison),
                deltas: comparison.deltas.clone(),
            })
            .collect()
    }
}

/// The estimated count of text lines of the sections: a heading and a row of badges for each
/// two changes.
pub(super) fn line_estimate(sections: &[ItemDiffSection]) -> usize {
    sections
        .iter()
        .filter(|section| !section.deltas.is_empty())
        .map(|section| 1 + section.deltas.len().div_ceil(2))
        .sum()
}

/// The sections that have stat changes, or `None` when no section has one.
pub(super) fn render(
    id: &ElementId,
    sections: &[ItemDiffSection],
    theme: &Theme,
) -> Option<AnyElement> {
    let shown: Vec<_> = sections
        .iter()
        .filter(|section| !section.deltas.is_empty())
        .collect();
    if shown.is_empty() {
        return None;
    }
    Some(
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(5.6))
            .text_size(px(12.8))
            .children(shown.into_iter().map(|section| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .debug_selector(|| format!("{id}: {}", section.heading))
                            .text_color(theme.colors.text_muted)
                            .child(format!("{}:", section.heading)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_center()
                            .gap(px(5.6))
                            .children(section.deltas.iter().map(badge)),
                    )
            }))
            .into_any_element(),
    )
}

fn badge(delta: &PreviewStatDelta) -> AnyElement {
    let color = if delta.improved {
        colors::ok()
    } else {
        colors::danger()
    };
    div()
        .px(px(6.4))
        .py(px(1.6))
        .bg(rgb(0x0014_1416))
        .border_1()
        .border_color(colors::border())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(delta.line.clone())
        .into_any_element()
}
