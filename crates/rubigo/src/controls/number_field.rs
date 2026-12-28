use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding, Render,
    ScrollDelta, ScrollEvent, SharedString, Subscription, TouchPhase, Window, actions, div,
    prelude::*, px,
};

use pob_format::number_locale;

use super::{Button, ControlSize, TextInput, TextInputEvent};
use crate::Theme;

actions!(
    number_field,
    [
        /// Add one step to the value and commit it.
        Increment,
        /// Subtract one step from the value and commit it.
        Decrement,
    ]
);

const CONTEXT: &str = "NumberField";

#[derive(Clone, Copy)]
enum Kind {
    Integer,
    Truncated,
    Whole,
    Decimal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextState {
    Synced,
    Edited,
}

/// Mouse wheel stepping state of a field that has [`NumberField::wheel_step`].
#[derive(Clone, Copy, Default)]
struct Wheel {
    /// Lines of vertical scroll that did not make a full step yet.
    lines: f32,
    /// A precise gesture ended, so the following events until the next start are momentum.
    gesture_ended: bool,
}

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", Increment, Some(CONTEXT)),
        KeyBinding::new("down", Decrement, Some(CONTEXT)),
    ]);
}

/// A committed value of a [`NumberField`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberFieldEvent {
    /// The user committed a new value. `None` means a cleared field; see
    /// [`NumberField::clearable`].
    Commit(Option<f64>),
}

/// A number field on a [`TextInput`]. Create it with
/// `cx.new(|cx| NumberField::new(Some(value), window, cx))` and render the entity.
///
/// Typed text commits on Enter or when the field loses focus. Up and Down, the optional mouse
/// wheel stepping, and the optional step buttons commit at once. The number format is applied
/// before clamping to the range. Invalid text does not commit, and Escape restores the committed
/// value.
pub struct NumberField {
    input: Entity<TextInput>,
    value: Option<f64>,
    text_state: TextState,
    kind: Kind,
    min: f64,
    max: f64,
    step: f64,
    first_step: Option<f64>,
    clearable: bool,
    step_buttons: bool,
    wheel: Option<Wheel>,
    size: ControlSize,
    disabled: bool,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<NumberFieldEvent> for NumberField {}

impl NumberField {
    /// Create a decimal field without bounds that shows `value`.
    pub fn new(value: Option<f64>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(window, cx);
            input.set_text(format_value(value), cx);
            input
        });
        let focus_handle = input.focus_handle(cx);
        let subscriptions = [
            cx.subscribe(&input, |this, _, event, cx| this.on_input_event(*event, cx)),
            cx.on_blur(&focus_handle, window, |this, _, cx| {
                this.commit_text(cx);
            }),
        ];
        Self {
            input,
            value,
            text_state: TextState::Synced,
            kind: Kind::Decimal,
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
            step: 1.,
            first_step: None,
            clearable: false,
            step_buttons: false,
            wheel: None,
            size: ControlSize::Regular,
            disabled: false,
            _subscriptions: subscriptions,
        }
    }

    /// Round committed values to whole numbers.
    #[must_use]
    pub fn integer(mut self) -> Self {
        self.kind = Kind::Integer;
        self
    }

    /// Truncate committed values toward zero.
    #[must_use]
    pub fn truncate_to_integer(mut self) -> Self {
        self.kind = Kind::Truncated;
        self
    }

    /// Reject fractions and negative values before clamping.
    #[must_use]
    pub fn require_whole_number(mut self) -> Self {
        self.kind = Kind::Whole;
        self
    }

    /// Clamp committed values to `min..=max`.
    #[must_use]
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// Update the range that clamps future committed values.
    pub fn set_range(&mut self, min: f64, max: f64) {
        self.min = min;
        self.max = max;
    }

    /// Set the amount that Up, Down, and the step buttons add or subtract. The default is 1.
    #[must_use]
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Commit `None` when the user empties the field. Otherwise an empty field restores the value.
    #[must_use]
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Show `+` and `-` buttons after the field.
    #[must_use]
    pub fn step_buttons(mut self) -> Self {
        self.step_buttons = true;
        self
    }

    /// Step the value on vertical mouse wheel movement over the field, focused or not. Each full
    /// line of scroll is one step, and trackpad momentum after the fingers lift is ignored. A
    /// field without this ignores the wheel, so the page scrolls.
    #[must_use]
    pub fn wheel_step(mut self) -> Self {
        self.wheel = Some(Wheel::default());
        self
    }

    /// Use compact typography and padding for toolbars and headers.
    #[must_use]
    pub fn compact(mut self, cx: &mut Context<Self>) -> Self {
        self.size = ControlSize::Compact;
        self.input
            .update(cx, |input, cx| input.set_compact(true, cx));
        self
    }

    /// Name the field for assistive technology.
    #[must_use]
    pub fn aria_label(self, label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let label = label.into();
        self.input
            .update(cx, |input, cx| input.set_aria_label(label, cx));
        self
    }

    /// The text input that holds the typed text.
    #[must_use]
    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    /// The committed value.
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Show `value` as the committed value. Sends no event.
    pub fn set_value(&mut self, value: Option<f64>, cx: &mut Context<Self>) {
        self.value = value;
        self.show_value(cx);
    }

    /// Parse and commit any uncommitted text in the field.
    ///
    /// Emits [`NumberFieldEvent::Commit`] if the committed value changed, and returns `true`
    /// when a commit event was emitted.
    pub fn commit(&mut self, cx: &mut Context<Self>) -> bool {
        self.commit_text(cx)
    }

    /// Set whether the field and its step buttons accept input.
    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        self.input
            .update(cx, |input, cx| input.set_disabled(disabled, cx));
        cx.notify();
    }

    fn on_input_event(&mut self, event: TextInputEvent, cx: &mut Context<Self>) {
        match event {
            TextInputEvent::Change => {
                self.text_state = TextState::Edited;
                self.input
                    .update(cx, |input, cx| input.set_invalid(false, cx));
            }
            TextInputEvent::Submit => {
                self.commit_text(cx);
            }
            TextInputEvent::Cancel => self.show_value(cx),
        }
    }

    fn commit_text(&mut self, cx: &mut Context<Self>) -> bool {
        if self.text_state == TextState::Synced {
            return false;
        }
        let text = self.input.read(cx).text().clone();
        let text = text.trim();
        if text.is_empty() {
            if self.clearable {
                return self.commit_value(None, cx);
            }
            self.show_value(cx);
            return false;
        }
        if let Some(number) = parse_number(text).and_then(|number| self.normalize(number)) {
            return self.commit_value(Some(number), cx);
        }
        self.input
            .update(cx, |input, cx| input.set_invalid(true, cx));
        false
    }

    fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wheel) = self.wheel.as_mut() else {
            return;
        };
        if self.disabled {
            return;
        }
        let lines = match event.delta {
            ScrollDelta::Pixels(delta) => {
                // GPUI has no momentum phase. macOS sends momentum events after the gesture ends
                // and before the next one starts, so skip precise events in that gap.
                match event.touch_phase {
                    TouchPhase::Started => *wheel = Wheel::default(),
                    TouchPhase::Ended | TouchPhase::Cancelled => wheel.gesture_ended = true,
                    TouchPhase::Moved if wheel.gesture_ended => {
                        cx.stop_propagation();
                        return;
                    }
                    TouchPhase::Moved => {}
                }
                if delta.y.abs() < delta.x.abs() {
                    return;
                }
                delta.y / window.line_height()
            }
            ScrollDelta::Lines(delta) => {
                wheel.gesture_ended = false;
                if delta.y.abs() < delta.x.abs() {
                    return;
                }
                delta.y
            }
        };
        cx.stop_propagation();
        if lines == 0. {
            return;
        }
        if wheel.lines * lines < 0. {
            wheel.lines = 0.;
        }
        wheel.lines += lines;
        let steps = wheel.lines.trunc();
        wheel.lines -= steps;
        if steps != 0. {
            self.step_by(f64::from(steps), cx);
        }
    }

    /// Give an empty field `value` at its first step. With `None`, it steps from 0.
    pub fn set_first_step(&mut self, value: Option<f64>) {
        self.first_step = value;
    }

    fn step_by(&mut self, direction: f64, cx: &mut Context<Self>) {
        let typed = parse_number(self.input.read(cx).text().trim());
        let base = typed
            .filter(|number| self.normalize(*number).is_some())
            .or(self.value);
        let stepped = match (base, self.first_step) {
            (None, Some(first)) => first,
            (base, _) => round_like(base.unwrap_or(0.) + direction * self.step, self.step),
        };
        if let Some(number) = self.normalize(stepped.max(self.min)) {
            self.commit_value(Some(number), cx);
        }
    }

    fn normalize(&self, number: f64) -> Option<f64> {
        let number = match self.kind {
            Kind::Integer => number.round(),
            Kind::Truncated => number.trunc(),
            Kind::Whole if number < 0. || number.fract() != 0. => return None,
            Kind::Whole | Kind::Decimal => number,
        };
        // Adding zero turns -0 into 0, so the field never shows "-0".
        Some(number.clamp(self.min, self.max) + 0.)
    }

    fn commit_value(&mut self, value: Option<f64>, cx: &mut Context<Self>) -> bool {
        let changed = value != self.value;
        self.value = value;
        self.show_value(cx);
        if changed {
            cx.emit(NumberFieldEvent::Commit(value));
        }
        changed
    }

    fn show_value(&mut self, cx: &mut Context<Self>) {
        self.text_state = TextState::Synced;
        let text = format_value(self.value);
        self.input.update(cx, |input, cx| {
            input.set_invalid(false, cx);
            input.set_text(text, cx);
        });
    }
}

impl Focusable for NumberField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

fn parse_number(text: &str) -> Option<f64> {
    number_locale().parse_input(text)
}

/// Round `number` to the decimal places of `step`, so 0.2 + 0.1 shows as 0.3.
fn round_like(number: f64, step: f64) -> f64 {
    let places = step
        .to_string()
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let scale = 10_f64.powi(i32::try_from(places).unwrap_or(i32::MAX).min(15));
    (number * scale).round() / scale
}

fn format_value(value: Option<f64>) -> String {
    value.map_or_default(|value| number_locale().format_input(&value.to_string()))
}

impl Render for NumberField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        let text_size = self.size.text_size(theme);
        let step_button = |id: &'static str, label: &'static str, direction: f64| {
            Button::new(id, label)
                .compact()
                .flex_none()
                .w(theme.space.step_button)
                .px(px(0.))
                .text_size(text_size)
                .disabled(self.disabled)
                .on_click(cx.listener(move |this, _, _, cx| this.step_by(direction, cx)))
        };
        div()
            .key_context(CONTEXT)
            .flex()
            .items_center()
            .w_full()
            .gap(theme.border.width)
            .on_action(cx.listener(|this, _: &Increment, _, cx| this.step_by(1., cx)))
            .on_action(cx.listener(|this, _: &Decrement, _, cx| this.step_by(-1., cx)))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(div().flex_1().min_w_0().child(self.input.clone()))
            .when(self.step_buttons, |field| {
                field
                    .child(step_button("increase", "+", 1.))
                    .child(step_button("decrease", "-", -1.))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{format_value, parse_number, round_like};

    #[test]
    fn parse_accepts_finite_numbers_only() {
        assert_eq!(parse_number("12"), Some(12.));
        assert_eq!(parse_number("-1.5e1"), Some(-15.));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("inf"), None);
        assert_eq!(parse_number("NaN"), None);
    }

    #[test]
    fn steps_keep_the_decimal_places_of_the_step() {
        assert_eq!(format_value(Some(round_like(0.2 + 0.1, 0.1))), "0.3");
        assert_eq!(format_value(Some(round_like(1.5 + 0.25, 0.25))), "1.75");
        assert_eq!(format_value(Some(round_like(7.3 + 1., 1.))), "8");
    }

    #[test]
    fn format_drops_a_zero_fraction() {
        assert_eq!(format_value(Some(12.)), "12");
        assert_eq!(format_value(Some(2.5)), "2.5");
        assert_eq!(format_value(None), "");
    }
}
