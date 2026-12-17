//! Keyboard, mouse, clipboard, and IME tests of the single-line text input.

use gpui::{
    AppContext, ClipboardItem, Context, Entity, EntityInputHandler, Focusable, IntoElement,
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Render, Subscription, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px,
};
use rubigo::{FocusNext, FocusPrevious, TextInput, TextInputEvent};

/// Word moves use Option on macOS and Control elsewhere.
const WORD: &str = if cfg!(target_os = "macos") {
    "alt"
} else {
    "ctrl"
};

struct Form {
    inputs: Vec<Entity<TextInput>>,
    events: Vec<TextInputEvent>,
    _subscriptions: Vec<Subscription>,
}

impl Form {
    fn new(cx: &mut Context<Self>) -> Self {
        let inputs = vec![
            cx.new(TextInput::new),
            cx.new(TextInput::new),
            cx.new(|cx| {
                let mut input = TextInput::new(cx).read_only();
                input.set_text("fixed", cx);
                input
            }),
            cx.new(|cx| {
                let mut input = TextInput::new(cx);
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
    let (form, cx) = cx.add_window_view(|_, cx| Form::new(cx));
    let input = form.read_with(cx, |form, _| form.inputs[0].clone());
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

#[gpui::test]
fn typing_inserts_text_and_sends_change(cx: &mut TestAppContext) {
    let (form, input, cx) = open(cx);

    cx.simulate_input("hello");
    assert_eq!(text(&input, cx), "hello");
    assert!(form.read_with(cx, |form, _| form.events.contains(&TextInputEvent::Change)));
}

#[gpui::test]
fn typing_replaces_the_selection(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("hello");
    cx.simulate_keystrokes("shift-left shift-left");
    cx.simulate_input("p");
    assert_eq!(text(&input, cx), "help");

    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input("x");
    assert_eq!(text(&input, cx), "x");
}

#[gpui::test]
fn word_keys_move_and_delete_whole_words(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("alpha beta gamma");
    cx.simulate_keystrokes(&format!("{WORD}-backspace"));
    assert_eq!(text(&input, cx), "alpha beta ");
    cx.simulate_keystrokes(&format!("{WORD}-left {WORD}-left {WORD}-right"));
    cx.simulate_input("!");
    assert_eq!(text(&input, cx), "alpha! beta ");
    cx.simulate_keystrokes(&format!("home {WORD}-shift-right"));
    assert_eq!(input.read_with(cx, |input, _| input.selection()), 0..5);
}

#[gpui::test]
fn clipboard_cut_copy_and_paste(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("ab");
    cx.simulate_keystrokes("secondary-a secondary-c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("ab".to_owned())
    );
    cx.simulate_keystrokes("secondary-x");
    assert_eq!(text(&input, cx), "");

    cx.write_to_clipboard(ClipboardItem::new_string("one\ntwo".to_owned()));
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(text(&input, cx), "one two");
}

#[gpui::test]
fn undo_restores_the_text_before_the_last_edit(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("abc");
    cx.simulate_keystrokes("left");
    cx.simulate_input("de");
    assert_eq!(text(&input, cx), "abdec");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&input, cx), "abc");
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(text(&input, cx), "abdec");
}

#[gpui::test]
fn ime_commit_replaces_the_marked_text(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("a");
    input.update_in(cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "k", None, window, cx);
        input.replace_and_mark_text_in_range(None, "か", Some(1..1), window, cx);
        assert_eq!(input.text().as_ref(), "aか");
        assert_eq!(input.marked_text_range(window, cx), Some(1..2));
        input.replace_text_in_range(None, "化", window, cx);
        assert_eq!(input.text().as_ref(), "a化");
        assert_eq!(input.marked_text_range(window, cx), None);
    });
}

#[gpui::test]
fn enter_and_escape_send_submit_and_cancel(cx: &mut TestAppContext) {
    let (form, input, cx) = open(cx);

    cx.simulate_keystrokes("enter escape");
    assert_eq!(text(&input, cx), "");
    assert_eq!(
        form.read_with(cx, |form, _| form.events.clone()),
        [TextInputEvent::Submit, TextInputEvent::Cancel]
    );
}

#[gpui::test]
fn double_click_selects_a_word(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("alpha beta");
    let position = point(px(15.), px(12.));
    for click_count in 1..=2 {
        cx.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::default(),
            click_count,
        });
    }
    assert_eq!(input.read_with(cx, |input, _| input.selection()), 0..5);
}

#[gpui::test]
fn long_text_scrolls_to_keep_the_caret_visible(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("the quick brown fox jumps over the lazy dog");
    // The start of the text scrolled out of view, so the left edge shows a later character.
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert!(input.read_with(cx, |input, _| input.selection().start) > 0);
    cx.simulate_keystrokes("home");
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert_eq!(input.read_with(cx, |input, _| input.selection()), 0..0);
}

#[gpui::test]
fn read_only_and_disabled_inputs_reject_edits(cx: &mut TestAppContext) {
    let (form, _, cx) = open(cx);
    let inputs = form.read_with(cx, |form, _| form.inputs.clone());
    let (read_only, disabled) = (&inputs[2], &inputs[3]);

    focus(read_only, cx);
    cx.simulate_input("x");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(read_only, cx), "fixed");

    focus(disabled, cx);
    cx.simulate_input("x");
    assert_eq!(text(disabled, cx), "");
}

#[gpui::test]
fn tab_moves_focus_through_enabled_inputs(cx: &mut TestAppContext) {
    let (form, first, cx) = open(cx);
    let inputs = form.read_with(cx, |form, _| form.inputs.clone());

    cx.simulate_keystrokes("tab");
    assert!(is_focused(&inputs[1], cx));
    cx.simulate_keystrokes("tab");
    assert!(is_focused(&inputs[2], cx));
    // The disabled input is not a tab stop.
    cx.simulate_keystrokes("tab");
    assert!(is_focused(&first, cx));
    cx.simulate_keystrokes("shift-tab");
    assert!(is_focused(&inputs[2], cx));
    assert_eq!(text(&inputs[2], cx), "fixed");
}
