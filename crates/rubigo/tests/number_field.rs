//! Commit, clamp, step, and reject tests of the number field.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, Render, ScrollDelta,
    ScrollEvent, Subscription, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px,
};
use rubigo::{FocusNext, NumberField, NumberFieldEvent};

struct Form {
    field: Entity<NumberField>,
    other: Entity<NumberField>,
    commits: Vec<Option<f64>>,
    /// Scroll events that reached the page behind the fields.
    page_scrolls: usize,
    _subscription: Subscription,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_scroll(cx.listener(|this, _, _, _| this.page_scrolls += 1))
            .child(self.field.clone())
            .child(self.other.clone())
    }
}

/// Open an integer field in `0..=99` with step buttons and the value 5, and focus it.
fn open(
    cx: &mut TestAppContext,
    configure: impl FnOnce(NumberField) -> NumberField + 'static,
) -> (Entity<Form>, Entity<NumberField>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (form, cx) = cx.add_window_view(|window, cx| {
        let field = cx.new(|cx| configure(NumberField::new(Some(5.), window, cx)));
        let other = cx.new(|cx| NumberField::new(None, window, cx));
        let subscription = cx.subscribe(&field, |this: &mut Form, _, event, _| {
            let NumberFieldEvent::Commit(value) = *event;
            this.commits.push(value);
        });
        Form {
            field,
            other,
            commits: Vec::new(),
            page_scrolls: 0,
            _subscription: subscription,
        }
    });
    let field = form.read_with(cx, |form, _| form.field.clone());
    let handle = field.read_with(cx, Focusable::focus_handle);
    // GPUI sends blur events only in an active window.
    cx.update(|window, cx| {
        window.activate_window();
        window.focus(&handle, cx);
    });
    cx.run_until_parked();
    (form, field, cx)
}

fn bounded(field: NumberField) -> NumberField {
    field.integer().range(0., 99.).step_buttons()
}

fn text(field: &Entity<NumberField>, cx: &mut VisualTestContext) -> String {
    field.read_with(cx, |field, cx| field.input().read(cx).text().to_string())
}

fn commits(form: &Entity<Form>, cx: &mut VisualTestContext) -> Vec<Option<f64>> {
    form.read_with(cx, |form, _| form.commits.clone())
}

fn is_invalid(field: &Entity<NumberField>, cx: &mut VisualTestContext) -> bool {
    field.read_with(cx, |field, cx| field.input().read(cx).is_invalid())
}

fn enter_value(cx: &mut VisualTestContext, value: &str) {
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(value);
    cx.simulate_keystrokes("enter");
}

#[gpui::test]
fn enter_commits_a_rounded_clamped_value(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("150");
    assert_eq!(commits(&form, cx), []);
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&field, cx), "99");
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("2.6");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&field, cx), "3");
    assert_eq!(commits(&form, cx), [Some(99.), Some(3.)]);
}

#[gpui::test]
fn arrow_keys_and_buttons_step_within_the_range(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    cx.simulate_keystrokes("up up down");
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(6.));
    // In the 160 px form the 126 px input comes first, then `+` and `-` of 16 px each.
    cx.simulate_click(point(px(135.), px(12.)), Modifiers::default());
    assert_eq!(text(&field, cx), "7");

    field.update(cx, |field, cx| field.set_value(Some(99.), cx));
    cx.simulate_keystrokes("up");
    assert_eq!(text(&field, cx), "99");
    assert_eq!(commits(&form, cx), [Some(6.), Some(7.), Some(6.), Some(7.)]);
}

#[gpui::test]
fn invalid_text_shows_the_invalid_state_and_does_not_commit(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    enter_value(cx, "abc");
    assert!(is_invalid(&field, cx));
    assert_eq!(text(&field, cx), "abc");
    cx.simulate_keystrokes("escape");
    assert!(!is_invalid(&field, cx));
    assert_eq!(text(&field, cx), "5");
    assert_eq!(commits(&form, cx), []);
}

#[gpui::test]
fn blur_commits_and_an_empty_field_restores_the_value(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    cx.simulate_keystrokes("backspace");
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&field, cx), "5");
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("8");
    cx.simulate_keystrokes("tab");
    assert_eq!(commits(&form, cx), [Some(8.)]);
}

#[gpui::test]
fn a_clearable_field_commits_none_when_emptied(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, NumberField::clearable);

    cx.simulate_keystrokes("backspace enter");
    assert_eq!(field.read_with(cx, |field, _| field.value()), None);
    cx.simulate_keystrokes("up");
    assert_eq!(text(&field, cx), "1");
    assert_eq!(commits(&form, cx), [None, Some(1.)]);
}

#[gpui::test]
fn a_click_outside_the_field_commits_the_typed_value(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("80");
    // Empty space below the fields takes no focus, but a native input loses it there too.
    cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
    assert_eq!(commits(&form, cx), [Some(80.)]);
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(80.));
}

#[gpui::test]
fn commit_flushes_pending_text_immediately(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("42");
    assert_eq!(commits(&form, cx), []);
    let emitted = field.update(cx, NumberField::commit);
    assert!(emitted);
    assert_eq!(commits(&form, cx), [Some(42.)]);
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(42.));

    let repeat = field.update(cx, NumberField::commit);
    assert!(!repeat);
    assert_eq!(commits(&form, cx), [Some(42.)]);
}

#[gpui::test]
fn truncated_field_truncates_decimals_before_clamping(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, |field| field.truncate_to_integer().range(0., 30.));

    enter_value(cx, "12.8");
    assert_eq!(text(&field, cx), "12");
    enter_value(cx, "-2.9");
    assert_eq!(text(&field, cx), "0");
    assert_eq!(commits(&form, cx), [Some(12.), Some(0.)]);
}

#[gpui::test]
fn whole_number_field_rejects_fractions_and_negatives(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, |field| field.require_whole_number().range(0., 6.));

    enter_value(cx, "2.8");
    assert!(is_invalid(&field, cx));
    assert_eq!(commits(&form, cx), []);

    enter_value(cx, "-1");
    assert!(is_invalid(&field, cx));
    assert_eq!(commits(&form, cx), []);

    enter_value(cx, "9");
    assert!(!is_invalid(&field, cx));
    assert_eq!(text(&field, cx), "6");
    assert_eq!(commits(&form, cx), [Some(6.)]);
}

#[gpui::test]
fn set_range_updates_clamping_for_future_commits(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, |field| field.truncate_to_integer().range(0., 20.));

    enter_value(cx, "40");
    assert_eq!(text(&field, cx), "20");

    field.update(cx, |field, _| field.set_range(0., 45.));
    enter_value(cx, "45");
    assert_eq!(text(&field, cx), "45");
    enter_value(cx, "50");
    assert_eq!(text(&field, cx), "45");
    assert_eq!(commits(&form, cx), [Some(20.), Some(45.)]);
}

#[gpui::test]
fn unedited_out_of_range_value_does_not_commit_on_enter_or_blur(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, |field| field.truncate_to_integer().range(0., 50.));
    field.update(cx, |field, cx| field.set_value(Some(50.), cx));
    field.update(cx, |field, _| field.set_range(0., 40.));
    let handle = field.read_with(cx, Focusable::focus_handle);

    for keys in ["enter", "tab", "backspace escape tab"] {
        cx.update(|window, cx| window.focus(&handle, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes(keys);
        assert_eq!(value(&field, cx), Some(50.), "{keys}");
        assert_eq!(text(&field, cx), "50", "{keys}");
        assert_eq!(commits(&form, cx), [], "{keys}");
    }

    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
    enter_value(cx, "50");
    assert_eq!(value(&field, cx), Some(40.));
    assert_eq!(text(&field, cx), "40");
    assert_eq!(commits(&form, cx), [Some(40.)]);
}

fn value(field: &Entity<NumberField>, cx: &mut VisualTestContext) -> Option<f64> {
    field.read_with(cx, |field, _| field.value())
}

fn page_scrolls(form: &Entity<Form>, cx: &mut VisualTestContext) -> usize {
    form.read_with(cx, |form, _| form.page_scrolls)
}

fn scroll(cx: &mut VisualTestContext, delta: ScrollDelta, touch_phase: TouchPhase) {
    cx.simulate_event(ScrollEvent {
        position: point(px(40.), px(12.)),
        delta,
        touch_phase,
        ..ScrollEvent::default()
    });
    cx.run_until_parked();
}

fn wheel(cx: &mut VisualTestContext, dx: f32, dy: f32) {
    scroll(cx, ScrollDelta::Lines(point(dx, dy)), TouchPhase::Moved);
}

fn swipe(cx: &mut VisualTestContext, dy: f32, phase: TouchPhase) {
    scroll(cx, ScrollDelta::Pixels(point(px(0.), px(dy))), phase);
}

/// Open a `0..=99` integer field with wheel stepping and the value 50, without focus.
fn open_wheel_field(
    cx: &mut TestAppContext,
) -> (Entity<Form>, Entity<NumberField>, &mut VisualTestContext) {
    let (form, field, cx) = open(cx, |field| field.integer().range(0., 99.).wheel_step());
    field.update(cx, |field, cx| field.set_value(Some(50.), cx));
    // Blur so the test shows that wheel stepping does not need focus.
    cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
    cx.run_until_parked();
    (form, field, cx)
}

#[gpui::test]
fn wheel_step_field_steps_on_vertical_wheel_lines(cx: &mut TestAppContext) {
    let (form, field, cx) = open_wheel_field(cx);

    wheel(cx, 0., 1.);
    assert_eq!(value(&field, cx), Some(51.));
    wheel(cx, 0., -1.);
    assert_eq!(value(&field, cx), Some(50.));
    wheel(cx, 0., 3.);
    assert_eq!(value(&field, cx), Some(53.));
    assert_eq!(page_scrolls(&form, cx), 0);
    // Horizontal wheel does not step the number and scrolls the page.
    wheel(cx, 3., 0.);
    assert_eq!(value(&field, cx), Some(53.));
    assert_eq!(page_scrolls(&form, cx), 1);
    assert_eq!(commits(&form, cx), [Some(51.), Some(50.), Some(53.)]);
}

#[gpui::test]
fn trackpad_pixels_step_once_per_line_height(cx: &mut TestAppContext) {
    let (form, field, cx) = open_wheel_field(cx);
    let line_height = cx.update(|window, _| window.line_height());

    swipe(cx, 0., TouchPhase::Started);
    for _ in 0..20 {
        swipe(cx, 3., TouchPhase::Moved);
    }
    #[expect(clippy::cast_possible_truncation, reason = "a few steps")]
    let expected_steps = (px(60.) / line_height).trunc() as i32;
    assert!((1..=3).contains(&expected_steps));
    assert_eq!(value(&field, cx), Some(50. + f64::from(expected_steps)));

    // The remainder is dropped when the direction changes, so one line up is one step down.
    swipe(cx, -f32::from(line_height), TouchPhase::Moved);
    assert_eq!(value(&field, cx), Some(49. + f64::from(expected_steps)));
    assert_eq!(page_scrolls(&form, cx), 0);
}

#[gpui::test]
fn trackpad_momentum_after_the_gesture_ends_does_not_step(cx: &mut TestAppContext) {
    let (form, field, cx) = open_wheel_field(cx);
    let line_height = f32::from(cx.update(|window, _| window.line_height()));

    swipe(cx, 0., TouchPhase::Started);
    swipe(cx, line_height, TouchPhase::Moved);
    swipe(cx, 0., TouchPhase::Ended);
    for _ in 0..10 {
        swipe(cx, line_height, TouchPhase::Moved);
    }
    assert_eq!(value(&field, cx), Some(51.));

    swipe(cx, 0., TouchPhase::Started);
    swipe(cx, line_height, TouchPhase::Moved);
    assert_eq!(value(&field, cx), Some(52.));
    assert_eq!(page_scrolls(&form, cx), 0);
}

#[gpui::test]
fn a_field_without_wheel_step_ignores_the_wheel_even_when_focused(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, bounded);
    assert!(cx.update(|window, cx| field.focus_handle(cx).is_focused(window)));

    wheel(cx, 0., 1.);
    swipe(cx, 40., TouchPhase::Moved);
    assert_eq!(value(&field, cx), Some(5.));
    assert_eq!(commits(&form, cx), []);
    assert_eq!(page_scrolls(&form, cx), 2);
}

#[gpui::test]
fn the_first_step_of_an_empty_field_gives_the_set_value(cx: &mut TestAppContext) {
    let (_form, field, cx) = open(cx, |field| bounded(field).clearable());
    let value = |cx: &mut VisualTestContext| field.read_with(cx, |field, _| field.value());
    let mut step_from = |first: Option<f64>, key: &str| {
        field.update(cx, |field, cx| {
            field.set_value(None, cx);
            field.set_first_step(first);
        });
        cx.simulate_keystrokes(key);
        value(cx)
    };
    assert_eq!(step_from(Some(40.), "up"), Some(40.));
    assert_eq!(step_from(Some(40.), "down down"), Some(39.));
    assert_eq!(step_from(Some(500.), "up"), Some(99.), "the range");
    assert_eq!(step_from(None, "up"), Some(1.));
}
