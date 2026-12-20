//! Commit, clamp, step, and reject tests of the number field.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, Render, ScrollDelta,
    ScrollEvent, Subscription, TestAppContext, VisualTestContext, Window, div, point, prelude::*,
    px,
};
use rubigo::{FocusNext, NumberField, NumberFieldEvent};

struct Form {
    field: Entity<NumberField>,
    other: Entity<NumberField>,
    commits: Vec<Option<f64>>,
    _subscription: Subscription,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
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
fn vertical_wheel_steps_focused_or_wheel_step_field(cx: &mut TestAppContext) {
    let (form, field, cx) = open(cx, |field| field.integer().range(1., 10.).wheel_step());
    // Blur so we verify wheel_step works even without focus.
    cx.simulate_click(point(px(300.), px(300.)), Modifiers::default());
    cx.run_until_parked();

    let wheel = |cx: &mut VisualTestContext, dx: f32, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(40.), px(12.)),
            delta: ScrollDelta::Lines(point(dx, dy)),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
    };

    wheel(cx, 0., 1.);
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(6.));
    wheel(cx, 0., -1.);
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(5.));
    // Horizontal wheel does not step the number.
    wheel(cx, 3., 0.);
    assert_eq!(field.read_with(cx, |field, _| field.value()), Some(5.));
    assert_eq!(commits(&form, cx), [Some(6.), Some(5.)]);
}
