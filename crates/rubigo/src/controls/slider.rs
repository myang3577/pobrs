//! Horizontal range slider.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, CursorStyle, DispatchPhase, ElementId, EventEmitter, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Render, Role, SharedString, Subscription, Window, canvas, div,
    prelude::*, px, relative,
};

use super::{accessible_control, track_bounds};
use crate::Theme;

/// Default width of a slider.
const DEFAULT_WIDTH: f32 = 140.;

/// Event emitted by a [`Slider`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderEvent {
    /// The user moved the slider to a new snapped value.
    Change(f64),
    /// The user let go of the slider: the pointer went up after a press, a key went up, or the
    /// slider lost focus. It carries the current value, which may be unchanged.
    Release(f64),
}

/// A focusable horizontal range slider with click, drag, and keyboard stepping.
///
/// Use [`SliderEvent::Change`] to follow the value as it moves, and [`SliderEvent::Release`] to
/// apply it once when the user lets go.
pub struct Slider {
    id: ElementId,
    aria_label: SharedString,
    min: f64,
    max: f64,
    step: f64,
    value: f64,
    width: Pixels,
    disabled: bool,
    dragging: bool,
    track_bounds: Rc<Cell<Bounds<Pixels>>>,
    focus_handle: FocusHandle,
    blur: Option<Subscription>,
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
            width: px(DEFAULT_WIDTH),
            disabled: false,
            dragging: false,
            track_bounds: Rc::new(Cell::new(Bounds::default())),
            focus_handle: cx.focus_handle().tab_stop(true),
            blur: None,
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

    /// Sets the width of the slider.
    #[must_use]
    pub const fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// Current snapped value.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Whether the slider ignores the user.
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Updates the slider value without emitting an event.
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

    fn release(&mut self, cx: &mut Context<Self>) {
        if !self.disabled {
            cx.emit(SliderEvent::Release(self.value));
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

    fn on_mouse_up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.button == MouseButton::Left && std::mem::take(&mut self.dragging) {
            self.set_from_position(event.position.x, cx);
            self.release(cx);
        }
    }

    // Keep tracking a drag after the pointer leaves the slider's hitbox.
    fn drag_listener(cx: &Context<Self>) -> impl IntoElement {
        let moved = cx.listener(Self::on_mouse_move);
        let released = cx.listener(Self::on_mouse_up);
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        moved(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        released(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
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

    fn on_key_up(&mut self, _: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.release(cx);
    }
}

impl Focusable for Slider {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Slider {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blur.is_none() {
            self.blur = Some(cx.on_blur(&self.focus_handle, window, |slider, _, cx| {
                slider.dragging = false;
                slider.release(cx);
            }));
        }
        let theme = Theme::get(cx);
        let colors = theme.controls.slider;
        let thumb = theme.space.slider_thumb;
        let track = theme.space.slider_track;
        let border = theme.border.width;
        let focused = self.focus_handle.is_focused(window);
        let frac = self.fraction();
        let (fill, knob) = if self.disabled {
            (colors.text.disabled, colors.text.disabled)
        } else if focused {
            (colors.text.normal, colors.text.active)
        } else {
            (colors.text.normal, colors.text.normal)
        };

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Slider)
            .when(!self.aria_label.is_empty(), |el| {
                el.aria_label(self.aria_label.clone())
            })
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w(self.width)
            .h(thumb)
            .child(track_bounds(self.track_bounds.clone()))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(track)
                    .rounded_full()
                    .bg(colors.bg.normal)
                    .child(div().h_full().w(relative(frac)).rounded_full().bg(fill))
                    .border(border)
                    .border_color(colors.border.normal),
            )
            .child(
                div()
                    .debug_selector(|| format!("{}-thumb", self.id))
                    .absolute()
                    .left(relative(frac))
                    .ml(-thumb / 2.)
                    .size(thumb)
                    .rounded_full()
                    .bg(knob),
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
                .child(Self::drag_listener(cx))
                .on_key_down(cx.listener(Self::on_key_down))
                .on_key_up(cx.listener(Self::on_key_up));
        }
        accessible_control(root, self.disabled)
    }
}
