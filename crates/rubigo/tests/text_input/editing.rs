//! Typing, word keys, clipboard, undo, and the submit and cancel events.

use gpui::{ClipboardItem, TestAppContext};
use rubigo::TextInputEvent;

use super::{open, selection, text};

/// Word moves use Option on macOS and Control elsewhere.
const WORD: &str = if cfg!(target_os = "macos") {
    "alt"
} else {
    "ctrl"
};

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
    assert_eq!(selection(&input, cx), 0..5);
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
fn enter_and_escape_send_submit_and_cancel(cx: &mut TestAppContext) {
    let (form, input, cx) = open(cx);

    cx.simulate_keystrokes("enter escape");
    assert_eq!(text(&input, cx), "");
    assert_eq!(
        form.read_with(cx, |form, _| form.events.clone()),
        [TextInputEvent::Submit, TextInputEvent::Cancel]
    );
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn emacs_keys_move_the_caret_and_delete_to_the_end(cx: &mut TestAppContext) {
    let (_, input, cx) = open(cx);

    cx.simulate_input("hello world");
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(selection(&input, cx), 0..0);
    cx.simulate_keystrokes("ctrl-f ctrl-f ctrl-b");
    assert_eq!(selection(&input, cx), 1..1);
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(selection(&input, cx), 11..11);

    cx.simulate_keystrokes("ctrl-a ctrl-f ctrl-f ctrl-f ctrl-f ctrl-f ctrl-k");
    assert_eq!(text(&input, cx), "hello");
}
