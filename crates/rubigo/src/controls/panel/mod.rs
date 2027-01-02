mod chip;
mod progress_bar;
mod section_header;

use gpui::{
    AnyElement, App, Hsla, IntoElement, SharedString, StyleRefinement, Window, div, prelude::*,
    relative,
};

use crate::{Icon, IconName, Theme};

pub use chip::Chip;
pub use progress_bar::ProgressBar;
pub use section_header::SectionHeader;

/// What a panel draws before its title.
enum PanelIcon {
    Named(IconName, Hsla),
    Picture(AnyElement),
}

/// A titled container for one subject of a page. The icon and its color let the user find the
/// subject without reading the title.
#[derive(IntoElement)]
#[must_use]
pub struct Panel {
    title: SharedString,
    icon: Option<PanelIcon>,
    actions: Vec<AnyElement>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Panel {
    /// Create a panel with a title.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            actions: Vec::new(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Draw `icon` in `color` before the title.
    pub fn icon(mut self, icon: IconName, color: Hsla) -> Self {
        self.icon = Some(PanelIcon::Named(icon, color));
        self
    }

    /// Draw `picture` before the title, for a subject that has art of its own.
    pub fn picture(mut self, picture: impl IntoElement) -> Self {
        self.icon = Some(PanelIcon::Picture(picture.into_any_element()));
        self
    }

    /// Add a control at the right side of the title row.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl ParentElement for Panel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Panel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Panel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.space.sm)
            .px(theme.space.lg)
            .py(theme.space.md)
            .children(self.icon.map(|icon| {
                match icon {
                    PanelIcon::Named(icon, color) => Icon::new(icon)
                        .size(theme.text.title)
                        .color(color)
                        .into_any_element(),
                    PanelIcon::Picture(picture) => picture,
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(theme.text.heading_family.clone())
                    .font_weight(theme.text.section_weight)
                    .text_size(theme.text.heading)
                    .child(self.title),
            )
            .children(self.actions);
        let mut panel = div()
            .flex()
            .flex_col()
            .min_w_0()
            .overflow_hidden()
            .rounded(theme.border.panel_radius)
            .border(theme.border.width)
            .border_color(theme.colors.hairline)
            .bg(theme.colors.surface)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text)
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .px(theme.space.lg)
                    .pb(theme.space.lg)
                    .children(self.children),
            );
        panel.style().refine(&self.style);
        panel
    }
}
