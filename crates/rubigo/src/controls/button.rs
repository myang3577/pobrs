use gpui::{
    App, ClickEvent, CursorStyle, Div, ElementId, FocusHandle, FontWeight, IntoElement, Role,
    SharedString, Stateful, StyleRefinement, Toggled, Window, div, prelude::*,
};

use super::{
    ClickListener, TextTooltip, accessible_control, button_padding, button_shape, focus_ring,
};
use crate::theme::ControlColors;
use crate::{Icon, IconName, Theme};

enum ButtonState {
    Action,
    Toggle(bool),
    Radio { checked: bool, focus: FocusHandle },
}

impl ButtonState {
    /// Whether this is a pressed toggle or the checked radio button.
    const fn is_on(&self) -> bool {
        match self {
            Self::Action => false,
            Self::Toggle(on) | Self::Radio { checked: on, .. } => *on,
        }
    }

    fn accessibility(&self) -> (Role, Option<Toggled>) {
        match self {
            Self::Action => (Role::Button, None),
            Self::Toggle(pressed) => (Role::Button, Some(Toggled::from(*pressed))),
            Self::Radio { checked, .. } => (Role::RadioButton, Some(Toggled::from(*checked))),
        }
    }
}

/// The colors of a button.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Normal,
    Primary,
    Danger,
}

/// What a button shows while the pointer is on it.
enum ButtonTooltip {
    /// The label, for a button that draws only its icon.
    Label,
    Text(SharedString),
    /// Nothing, because the cell around the button has its own tooltip.
    Cell,
}

/// An action button with a label, an icon, or both. GPUI turns mouse clicks,
/// Enter, and Space into click events.
#[derive(IntoElement)]
#[must_use]
pub struct Button {
    id: ElementId,
    label: SharedString,
    aria_label: Option<SharedString>,
    state: ButtonState,
    disabled: bool,
    tone: Tone,
    icon: Option<IconName>,
    icon_only: bool,
    compact: bool,
    tooltip: ButtonTooltip,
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
            tone: Tone::Normal,
            icon: None,
            icon_only: false,
            compact: false,
            tooltip: ButtonTooltip::Label,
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

    /// Draw `icon` before the label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Draw only `icon`. The label names the button for assistive technology and is its tooltip.
    pub fn icon_only(mut self, icon: IconName) -> Self {
        self.icon_only = true;
        self.icon(icon)
    }

    /// Fill the button with the accent color, for the main action of a page or dialog.
    pub fn primary(mut self) -> Self {
        self.tone = Tone::Primary;
        self
    }

    /// Use the destructive action text colors.
    pub fn danger(mut self) -> Self {
        self.tone = Tone::Danger;
        self
    }

    /// Reduce the padding for toolbars.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// Show `text` while the pointer is on the button.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = ButtonTooltip::Text(text.into());
        self
    }

    /// Show no tooltip, for an icon-only button in a cell that has its own.
    pub fn own_tooltip(mut self) -> Self {
        self.tooltip = ButtonTooltip::Cell;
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

impl Button {
    /// The colors of the tone and state of the button.
    fn colors(&self, theme: &Theme) -> ControlColors {
        let mut colors = match self.tone {
            Tone::Primary => theme.controls.primary_button,
            Tone::Normal | Tone::Danger => theme.controls.button,
        };
        if self.tone == Tone::Danger {
            colors.text = theme.controls.danger_text;
        }
        if self.state.is_on() {
            colors.bg.normal = colors.bg.selected;
            colors.bg.hover = colors.bg.selected;
        }
        colors
    }

    /// The button with its icon, its label, and its tooltip.
    fn content(
        &self,
        button: Stateful<Div>,
        colors: ControlColors,
        theme: &Theme,
    ) -> Stateful<Div> {
        let color = if self.disabled {
            colors.text.disabled
        } else {
            colors.text.normal
        };
        let tooltip = match &self.tooltip {
            ButtonTooltip::Label => self.icon_only.then(|| self.label.clone()),
            ButtonTooltip::Text(text) => Some(text.clone()),
            ButtonTooltip::Cell => None,
        };
        button
            .when(self.tone == Tone::Primary, |button| {
                button.font_weight(FontWeight::SEMIBOLD)
            })
            .when_some(self.icon, |button, icon| {
                let size = if self.icon_only {
                    theme.text.size * theme.text.line_height
                } else {
                    theme.text.size
                };
                button.child(Icon::new(icon).size(size).color(color))
            })
            .when(!self.icon_only, |button| button.child(self.label.clone()))
            .when_some(tooltip, |button, text| {
                button.tooltip(move |_, cx| cx.new(|_| TextTooltip(text.clone())).into())
            })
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
        let colors = self.colors(theme);
        let text = colors.text;
        let selector = self.id.clone();
        // Use a distinct element ID while disabled so GPUI drops the enabled button's focusable
        // element state instead of stranding focus on an unmounted handle.
        let id = if self.disabled {
            ElementId::from((self.id.clone(), "disabled"))
        } else {
            self.id.clone()
        };
        let (role, toggled) = self.state.accessibility();
        let mut button = div()
            .id(id)
            .debug_selector(move || selector.to_string())
            .role(role)
            .aria_label(
                self.aria_label
                    .clone()
                    .unwrap_or_else(|| self.label.clone()),
            )
            .when_some(toggled, StatefulInteractiveElement::aria_toggled)
            .flex()
            .justify_center()
            .items_center();
        button = button_shape(button, self.compact, theme);
        if self.icon_only {
            // The button is square.
            button = button.px(button_padding(self.compact, theme).1);
        }
        button = self.content(button, colors, theme);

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
