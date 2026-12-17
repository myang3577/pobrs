use gpui::{App, IntoElement, SharedString, StyleRefinement, Window, div, prelude::*, relative};

use crate::Theme;

/// An uppercase section title below a hairline separator.
#[derive(IntoElement)]
#[must_use]
pub struct SectionHeader {
    title: SharedString,
    style: StyleRefinement,
}

impl SectionHeader {
    /// Create a section header.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for SectionHeader {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SectionHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut header = div()
            .border_t(theme.border.width)
            .border_color(theme.colors.hairline)
            .pt(theme.space.lg)
            .pb(theme.space.xs)
            .font_family(theme.text.family.clone())
            .font_weight(theme.text.section_weight)
            .text_size(theme.text.section)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text_dim)
            .child(self.title.to_uppercase());
        header.style().refine(&self.style);
        header
    }
}
