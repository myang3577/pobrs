//! Drag, key, release, and disabled tests of the slider.

use gpui::{
    AppContext, Context, Entity, IntoElement, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    Render, Subscription, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px,
};
use rubigo::{FocusNext, Slider, SliderEvent};

struct Form {
    slider: Entity<Slider>,
    other: Entity<Slider>,
    events: Vec<SliderEvent>,
    _subscription: Subscription,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .child(self.slider.clone())
            .child(self.other.clone())
    }
}

/// Open a 100 px slider over `0..=100` in steps of 1 with the value 50, at the top left.
fn open(cx: &mut TestAppContext) -> (Entity<Form>, Entity<Slider>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (form, cx) = cx.add_window_view(|_, cx| {
        let slider = cx.new(|cx| {
            Slider::new("roll", 0., 100., 1., 50., cx)
                .width(px(100.))
                .aria_label("Roll")
        });
        let other = cx.new(|cx| Slider::new("other", 0., 1., 0.1, 0., cx));
        let subscription = cx.subscribe(&slider, |form: &mut Form, _, event, _| {
            form.events.push(*event);
        });
        Form {
            slider,
            other,
            events: Vec::new(),
            _subscription: subscription,
        }
    });
    let slider = form.read_with(cx, |form, _| form.slider.clone());
    // GPUI sends blur events only in an active window.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (form, slider, cx)
}

fn events(form: &Entity<Form>, cx: &mut VisualTestContext) -> Vec<SliderEvent> {
    form.update(cx, |form, _| std::mem::take(&mut form.events))
}

/// Lets go of `key`.
fn key_up(key: &'static str, cx: &mut VisualTestContext) {
    let keystroke = Keystroke::parse(key);
    assert!(keystroke.is_ok(), "{key} is a keystroke");
    if let Ok(keystroke) = keystroke {
        cx.simulate_event(KeyUpEvent { keystroke });
    }
}

#[gpui::test]
fn a_drag_changes_the_value_and_releases_once(cx: &mut TestAppContext) {
    let (form, slider, cx) = open(cx);
    cx.simulate_mouse_down(point(px(20.), px(9.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(px(80.), px(9.)), MouseButton::Left, Modifiers::none());
    assert_eq!(
        events(&form, cx),
        vec![SliderEvent::Change(20.), SliderEvent::Change(80.)]
    );
    cx.simulate_mouse_move(
        point(px(300.), px(25.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(events(&form, cx), vec![SliderEvent::Change(100.)]);
    cx.simulate_mouse_up(
        point(px(-5.), px(25.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(
        events(&form, cx),
        vec![SliderEvent::Change(0.), SliderEvent::Release(0.)]
    );
    assert!(slider.read_with(cx, |slider, _| slider.value()).abs() < f64::EPSILON);
    cx.simulate_mouse_move(point(px(10.), px(9.)), None, Modifiers::none());
    assert_eq!(events(&form, cx), Vec::new());
}

#[gpui::test]
fn keys_step_the_value_and_release_on_key_up_and_blur(cx: &mut TestAppContext) {
    let (form, slider, cx) = open(cx);
    let handle = slider.read_with(cx, gpui::Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.simulate_keystrokes("right");
    assert_eq!(events(&form, cx), vec![SliderEvent::Change(51.)]);
    key_up("right", cx);
    assert_eq!(events(&form, cx), vec![SliderEvent::Release(51.)]);
    cx.simulate_keystrokes("end");
    key_up("end", cx);
    assert_eq!(
        events(&form, cx),
        vec![SliderEvent::Change(100.), SliderEvent::Release(100.)]
    );
    cx.simulate_keystrokes("tab");
    assert!(events(&form, cx).contains(&SliderEvent::Release(100.)));
}

#[gpui::test]
fn a_disabled_slider_ignores_the_user_and_set_value_is_silent(cx: &mut TestAppContext) {
    let (form, slider, cx) = open(cx);
    slider.update(cx, |slider, cx| {
        slider.set_value(30., cx);
        slider.set_disabled(true, cx);
    });
    cx.simulate_mouse_down(point(px(90.), px(9.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(90.), px(9.)), MouseButton::Left, Modifiers::none());
    assert_eq!(events(&form, cx), Vec::new());
    assert!((slider.read_with(cx, |slider, _| slider.value()) - 30.).abs() < f64::EPSILON);
}
