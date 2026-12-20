//! Keyboard, mouse, clipboard, IME, focus, accessibility, and search field tests of the
//! single-line text input.

mod a11y;
mod editing;
mod focus;
mod ime;
mod mouse;
mod search;

use std::ops::Range;

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Render, Subscription, TestAppContext,
    VisualTestContext, Window, div, prelude::*, px,
};
use rubigo::{FocusNext, FocusPrevious, TextInput, TextInputEvent};

struct Form {
    inputs: Vec<Entity<TextInput>>,
    events: Vec<TextInputEvent>,
    _subscriptions: Vec<Subscription>,
}

impl Form {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let inputs = vec![
            cx.new(|cx| TextInput::new(window, cx)),
            cx.new(|cx| TextInput::new(window, cx)),
            cx.new(|cx| {
                let mut input = TextInput::new(window, cx).read_only();
                input.set_text("fixed", cx);
                input
            }),
            cx.new(|cx| {
                let mut input = TextInput::new(window, cx);
                input.set_disabled(true, cx);
                input
            }),
        ];
        let subscriptions = inputs
            .iter()
            .map(|input| cx.subscribe(input, |this, _, event, _| this.events.push(*event)))
            .collect();
        Self {
            inputs,
            events: Vec::new(),
            _subscriptions: subscriptions,
        }
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w(px(120.))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .children(self.inputs.iter().cloned())
    }
}

/// Open a form with the first input focused.
fn open(cx: &mut TestAppContext) -> (Entity<Form>, Entity<TextInput>, &mut VisualTestContext) {
    assert!(cx.update(rubigo::init).is_ok());
    let (form, cx) = cx.add_window_view(Form::new);
    let input = form.read_with(cx, |form, _| form.inputs[0].clone());
    // GPUI sends focus events only in an active window.
    cx.update(|window, _| window.activate_window());
    focus(&input, cx);
    (form, input, cx)
}

fn focus(input: &Entity<TextInput>, cx: &mut VisualTestContext) {
    let handle = input.read_with(cx, Focusable::focus_handle);
    cx.update(|window, cx| window.focus(&handle, cx));
    cx.run_until_parked();
}

fn text(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> String {
    input.read_with(cx, |input, _| input.text().to_string())
}

fn is_focused(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> bool {
    let handle = input.read_with(cx, Focusable::focus_handle);
    cx.update(|window, _| handle.is_focused(window))
}

fn selection(input: &Entity<TextInput>, cx: &mut VisualTestContext) -> Range<usize> {
    input.read_with(cx, |input, _| input.selection())
}

fn inputs(form: &Entity<Form>, cx: &mut VisualTestContext) -> Vec<Entity<TextInput>> {
    form.read_with(cx, |form, _| form.inputs.clone())
}
