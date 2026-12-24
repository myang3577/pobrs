use gpui::{App, IntoElement, SharedString, StyleRefinement, Window, div, prelude::*, relative};

use crate::{Icon, IconName, Theme};

/// A short label in a pill, for example a count or the kind of a build.
#[derive(IntoElement)]
#[must_use]
pub struct Chip {
    label: SharedString,
    icon: Option<IconName>,
    style: StyleRefinement,
}

impl Chip {
    /// Create a chip with a label.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            style: StyleRefinement::default(),
        }
    }

    /// Draw `icon` before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl Styled for Chip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let color = self.style.text.color.unwrap_or(theme.colors.text);
        let mut chip = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.space.xs)
            .px(theme.space.tooltip_x)
            .py(theme.space.xxs)
            .rounded_full()
            .bg(theme.colors.raised)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.small)
            .line_height(relative(theme.text.line_height))
            .whitespace_nowrap()
            .children(
                self.icon
                    .map(|icon| Icon::new(icon).size(theme.text.small).color(color)),
            )
            .child(self.label);
        chip.style().refine(&self.style);
        chip
    }
}
