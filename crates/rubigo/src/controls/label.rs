use gpui::{App, IntoElement, SharedString, StyleRefinement, Window, div, prelude::*, relative};

use crate::Theme;

/// Text in the theme's body size.
#[derive(IntoElement)]
#[must_use]
pub struct Label {
    text: SharedString,
    muted: bool,
    mono: bool,
    style: StyleRefinement,
}

impl Label {
    /// Create a label with normal text.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            muted: false,
            mono: false,
            style: StyleRefinement::default(),
        }
    }

    /// Use the secondary text color.
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    /// Use the monospace family.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
}

impl Styled for Label {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Label {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let color = if self.muted {
            theme.colors.text_muted
        } else {
            theme.colors.text
        };
        let family = if self.mono {
            &theme.text.mono_family
        } else {
            &theme.text.family
        };
        let mut label = div()
            .font_family(family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .text_color(color)
            .child(self.text);
        label.style().refine(&self.style);
        label
    }
}
