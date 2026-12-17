use gpui::{
    AnyElement, AnyView, App, AppContext, Context, IntoElement, Render, SharedString,
    StyleRefinement, Window, div, prelude::*, relative,
};

use crate::Theme;

/// A content wrapper for the view returned by GPUI's tooltip callback.
#[derive(Default, IntoElement)]
#[must_use]
pub struct Tooltip {
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Tooltip {
    /// Create a tooltip surface. Add content with GPUI's [`ParentElement::child`].
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for Tooltip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Tooltip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Tooltip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut tooltip = div()
            .bg(theme.colors.surface)
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .border_color(theme.colors.border_strong)
            .px(theme.space.tooltip_x)
            .py(theme.space.sm)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.small)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .children(self.children);
        tooltip.style().refine(&self.style);
        tooltip
    }
}

/// A tooltip with one text. Its debug selector is `tooltip-` and the text.
struct TextTooltip(SharedString);

impl Render for TextTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = self.0.clone();
        div()
            .debug_selector(move || format!("tooltip-{text}"))
            .child(Tooltip::new().child(self.0.clone()))
    }
}

/// The view of a tooltip with `text`, for GPUI's `tooltip` callback.
pub(crate) fn text_tooltip(text: SharedString, cx: &mut App) -> AnyView {
    cx.new(|_| TextTooltip(text)).into()
}
