//! Hairline 4a horizontal range slider control.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, CursorStyle, ElementId, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Render, Role, SharedString, Window, canvas, div, prelude::*, px,
};
use rubigo::Theme;

use super::colors;

/// Event emitted when the user changes a [`Slider`]'s value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderEvent {
    /// The slider value changed to the new snapped value.
    Change(f64),
}

/// A focusable horizontal range slider with click, drag, and keyboard stepping.
pub struct Slider {
    id: ElementId,
    aria_label: SharedString,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    disabled: bool,
    dragging: bool,
    track_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
}

impl EventEmitter<SliderEvent> for Slider {}

impl Slider {
    /// Creates a slider spanning `min..=max` with step size `step` and initial `value`.
    pub fn new(
        id: impl Into<ElementId>,
        min: f64,
        max: f64,
        step: f64,
        value: f64,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut slider = Self {
            id: id.into(),
            aria_label: SharedString::default(),
            min,
            max: max.max(min),
            step: step.max(f64::EPSILON),
            value: 0.0,
            disabled: false,
            dragging: false,
            track_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle().tab_stop(true),
        };
        slider.value = slider.snap(value);
        slider
    }

    /// Sets the accessible label of the slider.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Current snapped value.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Updates the slider value without emitting [`SliderEvent::Change`].
    pub fn set_value(&mut self, value: f64, cx: &mut Context<Self>) {
        let snapped = self.snap(value);
        if (snapped - self.value).abs() > f64::EPSILON {
            self.value = snapped;
            cx.notify();
        }
    }

    /// Enables or disables user interaction.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.dragging = false;
            self.focus_handle = self.focus_handle.clone().tab_stop(!disabled);
            cx.notify();
        }
    }

    fn snap(&self, raw: f64) -> f64 {
        let clamped = raw.clamp(self.min, self.max);
        let steps = ((clamped - self.min) / self.step).round();
        let snapped = self.min + steps * self.step;
        // Round away floating point noise at 6 decimal places.
        ((snapped * 1_000_000.0).round() / 1_000_000.0).clamp(self.min, self.max)
    }

    fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span <= f64::EPSILON {
            return 0.0;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Normalized slider fraction in 0.0..=1.0 fits f32."
        )]
        let frac = ((self.value - self.min) / span).clamp(0.0, 1.0) as f32;
        frac
    }

    fn apply_user_value(&mut self, next: f64, cx: &mut Context<Self>) {
        let snapped = self.snap(next);
        if (snapped - self.value).abs() > f64::EPSILON {
            self.value = snapped;
            cx.emit(SliderEvent::Change(snapped));
            cx.notify();
        }
    }

    fn set_from_position(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.track_bounds.get();
        let width = f64::from(bounds.size.width);
        if width <= 0.0 {
            return;
        }
        let ratio = (f64::from(x - bounds.origin.x) / width).clamp(0.0, 1.0);
        let target = self.min + ratio * (self.max - self.min);
        self.apply_user_value(target, cx);
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        cx.stop_propagation();
        window.focus(&self.focus_handle, cx);
        self.dragging = true;
        self.set_from_position(event.position.x, cx);
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || !self.dragging {
            return;
        }
        self.set_from_position(event.position.x, cx);
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.dragging = false;
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let span = self.max - self.min;
        let fine = if self.step < 0.01 { 0.1 } else { self.step };
        let large = (span / 10.0).max(fine);
        let next = match event.keystroke.key.as_str() {
            "left" | "down" => Some(self.value - fine),
            "right" | "up" => Some(self.value + fine),
            "pageup" => Some(self.value + large),
            "pagedown" => Some(self.value - large),
            "home" => Some(self.min),
            "end" => Some(self.max),
            _ => None,
        };
        if let Some(target) = next {
            cx.stop_propagation();
            self.apply_user_value(target, cx);
        }
    }
}

impl Focusable for Slider {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Slider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let focused = self.focus_handle.is_focused(window);
        let frac = self.fraction();
        let bounds_cell = self.track_bounds.clone();
        let fill_color = if self.disabled {
            theme.colors.text_muted
        } else {
            theme.colors.accent_line
        };

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Slider)
            .when(!self.aria_label.is_empty(), |el| {
                el.aria_label(self.aria_label.clone())
            })
            .relative()
            .flex()
            .items_center()
            .w(px(140.))
            .h(px(18.))
            .child(
                canvas(
                    move |bounds, _, _| bounds_cell.set(bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(3.))
                    .bg(colors::border())
                    .child(div().h_full().w(gpui::relative(frac)).bg(fill_color)),
            )
            .child(
                div()
                    .absolute()
                    .left(gpui::relative(frac))
                    .ml(px(-5.))
                    .size(px(10.))
                    .rounded(px(5.))
                    .bg(if focused {
                        theme.colors.accent
                    } else {
                        fill_color
                    })
                    .border_1()
                    .border_color(theme.colors.background),
            );

        if self.disabled {
            root = root
                .opacity(theme.controls.disabled_opacity)
                .cursor(CursorStyle::OperationNotAllowed);
        } else {
            root = root
                .track_focus(&self.focus_handle)
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                .on_mouse_move(cx.listener(Self::on_mouse_move))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
                .on_key_down(cx.listener(Self::on_key_down));
        }
        root
    }
}
