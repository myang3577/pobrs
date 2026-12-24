use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, CursorStyle, Div, ElementId, IntoElement, Role,
    SharedString, Stateful, StyleRefinement, Window, div, prelude::*, px, relative,
};

use super::{ClickListener, accessible_control, focus_ring};
use crate::Theme;

/// A horizontal tab strip. Add [`Tab`] children and keep selection in the caller's view.
#[derive(IntoElement)]
#[must_use]
pub struct Tabs {
    id: ElementId,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Tabs {
    /// Create an empty tab strip.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }
}

impl ParentElement for Tabs {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Tabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Tabs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let mut tabs = div()
            .id(self.id)
            .role(Role::TabList)
            .flex()
            .gap(theme.space.xxs)
            .shadow(vec![
                BoxShadow::new(px(0.), -theme.border.width, theme.colors.hairline).inset(),
            ])
            .children(self.children);
        tabs.style().refine(&self.style);
        tabs
    }
}

/// A labeled tab with an underline when selected, and a close button when it has a close
/// listener. A label wider than the tab ends in an ellipsis.
#[derive(IntoElement)]
#[must_use]
pub struct Tab {
    id: ElementId,
    label: SharedString,
    aria_label: Option<SharedString>,
    selected: bool,
    disabled: bool,
    on_click: Option<ClickListener>,
    on_close: Option<ClickListener>,
    style: StyleRefinement,
}

impl Tab {
    /// Create a tab with an ID unique within the strip.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            aria_label: None,
            selected: false,
            disabled: false,
            on_click: None,
            on_close: None,
            style: StyleRefinement::default(),
        }
    }

    /// Show a close button that runs `listener` instead of activating the tab.
    pub fn on_close(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(listener));
        self
    }

    /// Run a GPUI listener when the user activates this tab.
    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(listener));
        self
    }

    /// Name the tab for assistive technology with `label` instead of its visible label, for a tab
    /// whose label is a symbol or a number.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Set whether this tab is selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Set whether this tab accepts input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for Tab {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Tab {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let colors = theme.controls.tab;
        let weight = if self.selected {
            theme.text.tab_selected_weight
        } else {
            theme.text.tab_weight
        };
        let selector = self.id.clone();
        let close = self.on_close.filter(|_| !self.disabled).map(|listener| {
            close_button(&selector, &self.label, theme).on_click(move |event, window, cx| {
                cx.stop_propagation();
                listener(event, window, cx);
            })
        });
        let mut tab = div()
            .id(self.id)
            .debug_selector(move || selector.to_string())
            .role(Role::Tab)
            .aria_label(self.aria_label.unwrap_or_else(|| self.label.clone()))
            .aria_selected(self.selected)
            .flex()
            .items_center()
            .justify_center()
            .px(theme.space.tab_x)
            .py(theme.space.tab_y)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .font_weight(weight)
            .rounded_t(theme.border.radius)
            // A label wider than the tab shrinks and ends in an ellipsis, so that the close
            // button stays in the tab.
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.label),
            )
            .when_some(close, |tab, close| tab.gap(theme.space.xs).child(close));

        let mut shadows = Vec::new();
        if self.selected {
            shadows.push(
                BoxShadow::new(
                    px(0.),
                    -theme.border.selection_width,
                    colors.border.selected,
                )
                .inset(),
            );
            tab = tab.bg(colors.bg.selected).text_color(colors.text.selected);
        } else if self.disabled {
            tab = tab.bg(colors.bg.disabled).text_color(colors.text.disabled);
        } else {
            tab = tab.bg(colors.bg.normal).text_color(colors.text.normal);
        }

        if self.disabled {
            tab = tab
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            tab = tab
                .cursor_pointer()
                .hover(|style| style.bg(colors.bg.hover).text_color(colors.text.hover))
                .active(|style| style.bg(colors.bg.active).text_color(colors.text.active))
                .focus_visible(|style| {
                    let mut style = focus_ring(style, theme);
                    if let Some(focus) = &mut style.box_shadow {
                        focus.extend(shadows.iter().cloned());
                    }
                    style
                });
            if let Some(listener) = self.on_click {
                tab = tab.focusable().tab_stop(true).on_click(listener);
            }
        }

        tab = tab.shadow(shadows);
        tab.style().refine(&self.style);
        accessible_control(tab, self.disabled)
    }
}

/// The close button of a tab: a muted cross that highlights under the pointer.
fn close_button(tab: &ElementId, label: &SharedString, theme: &Theme) -> Stateful<Div> {
    let colors = theme.controls.button;
    let selector = format!("{tab}-close");
    div()
        .id("close")
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(format!("Close {label}"))
        .flex_none()
        .px(theme.space.xxs)
        .rounded(theme.border.radius)
        .text_color(theme.colors.text_muted)
        .cursor_pointer()
        .hover(|style| style.bg(colors.bg.hover).text_color(colors.text.hover))
        .active(|style| style.bg(colors.bg.active).text_color(colors.text.active))
        .child("×")
}
