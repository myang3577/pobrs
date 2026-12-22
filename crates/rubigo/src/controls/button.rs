use gpui::{
    App, ClickEvent, CursorStyle, ElementId, FocusHandle, IntoElement, Role, SharedString,
    StyleRefinement, Toggled, Window, div, prelude::*, relative,
};

use super::{ClickListener, TextTooltip, accessible_control, focus_ring};
use crate::Theme;

enum ButtonState {
    Action,
    Toggle(bool),
    Radio { checked: bool, focus: FocusHandle },
}

impl ButtonState {
    fn accessibility(&self) -> (Role, Option<Toggled>) {
        match self {
            Self::Action => (Role::Button, None),
            Self::Toggle(pressed) => (Role::Button, Some(Toggled::from(*pressed))),
            Self::Radio { checked, .. } => (Role::RadioButton, Some(Toggled::from(*checked))),
        }
    }
}

/// A labeled action button. GPUI turns mouse clicks, Enter, and Space into click events.
#[derive(IntoElement)]
#[must_use]
pub struct Button {
    id: ElementId,
    label: SharedString,
    aria_label: Option<SharedString>,
    state: ButtonState,
    disabled: bool,
    danger: bool,
    compact: bool,
    tooltip: Option<SharedString>,
    on_click: Option<ClickListener>,
    style: StyleRefinement,
}

impl Button {
    /// Create a button with an element ID unique within its parent.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            aria_label: None,
            state: ButtonState::Action,
            disabled: false,
            danger: false,
            compact: false,
            tooltip: None,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    /// Name the button for assistive technology with `label` instead of its visible label, for a
    /// button whose label is a symbol.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Make this a toggle button and set whether it is pressed.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.state = ButtonState::Toggle(pressed);
        self
    }

    /// Make this a radio button. The group uses `focus` to move between options. Only the
    /// checked option is a tab stop.
    pub fn radio(mut self, checked: bool, focus: FocusHandle) -> Self {
        self.state = ButtonState::Radio { checked, focus };
        self
    }

    /// Set whether the button accepts input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Use the destructive action text colors.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Reduce vertical padding for toolbars.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Show `text` while the pointer is on the button.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// Run a GPUI listener when the user activates the button.
    pub fn on_click(
        mut self,
        listener: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(listener));
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.disabled
            && let ButtonState::Radio { ref focus, .. } = self.state
            && focus.is_focused(window)
        {
            window.blur(cx);
        }
        let theme = Theme::get(cx);
        let colors = theme.controls.button;
        let text = if self.danger {
            theme.controls.danger_text
        } else {
            colors.text
        };
        let padding = if self.compact {
            theme.space.compact_button_y
        } else {
            theme.space.button_y
        };
        let selector = self.id.clone();
        // Use a distinct element ID while disabled so GPUI drops the enabled button's focusable
        // element state instead of stranding focus on an unmounted handle.
        let id = if self.disabled {
            ElementId::from((self.id, "disabled"))
        } else {
            self.id
        };
        let (role, toggled) = self.state.accessibility();
        let mut button = div()
            .id(id)
            .debug_selector(move || selector.to_string())
            .role(role)
            .aria_label(self.aria_label.unwrap_or_else(|| self.label.clone()))
            .when_some(toggled, StatefulInteractiveElement::aria_toggled)
            .flex()
            .justify_center()
            .items_center()
            .px(theme.space.md)
            .py(padding)
            .rounded(theme.border.radius)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .child(self.label)
            .when_some(self.tooltip, |button, text| {
                button.tooltip(move |_, cx| cx.new(|_| TextTooltip(text.clone())).into())
            });

        if self.disabled {
            button = button
                .bg(colors.bg.disabled)
                .border_color(colors.border.disabled)
                .text_color(text.disabled)
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            button = button
                .bg(colors.bg.normal)
                .border_color(colors.border.normal)
                .text_color(text.normal)
                .cursor_pointer()
                .hover(|style| {
                    style
                        .bg(colors.bg.hover)
                        .border_color(colors.border.hover)
                        .text_color(text.hover)
                })
                .active(|style| {
                    style
                        .bg(colors.bg.active)
                        .border_color(colors.border.active)
                        .text_color(text.active)
                })
                .focus_visible(|style| focus_ring(style, theme));
            if let Some(listener) = self.on_click {
                button = match self.state {
                    ButtonState::Radio { checked, focus } => {
                        button.track_focus(&focus.tab_stop(checked))
                    }
                    _ => button.focusable().tab_stop(true),
                }
                .on_click(listener);
            }
        }

        button.style().refine(&self.style);
        accessible_control(button, self.disabled)
    }
}
