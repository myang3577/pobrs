use gpui::{
    App, CursorStyle, ElementId, Hsla, IntoElement, PathBuilder, Pixels, Role, SharedString,
    StyleRefinement, Toggled, Window, canvas, div, point, prelude::*, px, relative,
};

use super::{Listener, accessible_control, focus_ring};
use crate::Theme;

/// A square check box with a clickable label. The caller owns the checked state.
#[derive(IntoElement)]
#[must_use]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    aria_label: Option<SharedString>,
    checked: bool,
    disabled: bool,
    label_before: bool,
    on_change: Option<Listener<bool>>,
    style: StyleRefinement,
}

impl Checkbox {
    /// Create a check box with the current checked state.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            aria_label: None,
            checked,
            disabled: false,
            label_before: false,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Set whether the check box accepts input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Name the check box for assistive technology with `label` instead of its visible label, for
    /// a check box whose label the caller draws.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Put the label before the box instead of after it.
    pub fn label_before(mut self) -> Self {
        self.label_before = true;
        self
    }

    /// Send the requested checked state to a GPUI listener.
    pub fn on_change(mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(listener));
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::get(cx);
        let checked = self.checked;
        let toggled = if checked {
            Toggled::True
        } else {
            Toggled::False
        };
        let indicator = self.indicator(theme);
        // Use a distinct element ID while disabled so GPUI drops the focusable element state.
        let id = if self.disabled {
            ElementId::from((self.id, "disabled"))
        } else {
            self.id
        };
        let mut checkbox = div()
            .id(id)
            .role(Role::CheckBox)
            .aria_label(
                self.aria_label
                    .clone()
                    .unwrap_or_else(|| self.label.clone()),
            )
            .aria_toggled(toggled)
            .flex()
            .items_center()
            .gap(theme.space.sm)
            .font_family(theme.text.family.clone())
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .text_color(theme.colors.text);
        // A long label breaks into lines in a narrow parent.
        let label = div().min_w_0().child(self.label.clone());
        checkbox = if self.label.is_empty() {
            checkbox.child(indicator)
        } else if self.label_before {
            checkbox.child(label).child(indicator)
        } else {
            checkbox.child(indicator).child(label)
        };

        if self.disabled {
            checkbox = checkbox.cursor(CursorStyle::OperationNotAllowed);
        } else {
            checkbox = checkbox
                .cursor_pointer()
                .focus_visible(|style| focus_ring(style, theme));
            if let Some(listener) = self.on_change {
                checkbox = checkbox
                    .focusable()
                    .tab_stop(true)
                    .on_click(move |_, window, cx| {
                        listener(&!checked, window, cx);
                    });
            }
        }

        checkbox.style().refine(&self.style);
        accessible_control(checkbox, self.disabled)
    }
}

impl Checkbox {
    fn indicator(&self, theme: &Theme) -> impl IntoElement + use<> {
        let colors = theme.controls.checkbox;
        let (background, border) = if self.checked {
            (colors.bg.selected, colors.border.selected)
        } else if self.disabled {
            (colors.bg.disabled, colors.border.disabled)
        } else {
            (colors.bg.normal, colors.border.normal)
        };

        div()
            .flex_none()
            .size(theme.space.checkbox)
            .rounded(theme.border.radius)
            .border(theme.border.width)
            .bg(background)
            .border_color(border)
            .when(self.disabled, |indicator| {
                indicator.opacity(theme.controls.disabled_opacity)
            })
            .when(self.checked, |indicator| {
                indicator.child(check_mark(theme.space.checkbox, colors.text.selected))
            })
    }
}

fn check_mark(side: Pixels, color: Hsla) -> impl IntoElement {
    let scale = f32::from(side) / 14.;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let at = |x, y| bounds.origin + point(px(x * scale), px(y * scale));
            let mut mark = PathBuilder::stroke(px(1.8 * scale));
            mark.move_to(at(2.625, 6.375));
            mark.line_to(at(4.875, 8.625));
            mark.line_to(at(9.375, 3.375));
            if let Ok(path) = mark.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
}
