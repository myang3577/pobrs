//! Typing, newlines, multi-line paste, word editing, tab modes, undo grouping, and access states.

use std::time::Duration;

use gpui::{ClipboardItem, TestAppContext};
use rubigo::TextAreaEvent;

use super::{areas, focus, is_focused, open, selection, text};

const WORD: &str = if cfg!(target_os = "macos") {
    "alt"
} else {
    "ctrl"
};

#[gpui::test]
fn typing_and_enter_insert_multiline_text_and_emit_change(cx: &mut TestAppContext) {
    let (form, area, cx) = open(cx);

    cx.simulate_input("first");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("second");

    assert_eq!(text(&area, cx), "first\nsecond");
    assert!(form.read_with(cx, |form, _| form.events.contains(&TextAreaEvent::Change)));
}

#[gpui::test]
fn clipboard_preserves_multiline_text_and_normalizes_crlf(cx: &mut TestAppContext) {
    let (_, area, cx) = open(cx);

    cx.write_to_clipboard(ClipboardItem::new_string(
        "line one\r\nline two\rline three".to_owned(),
    ));
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(text(&area, cx), "line one\nline two\nline three");

    cx.simulate_keystrokes("secondary-a secondary-c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("line one\nline two\nline three".to_owned())
    );

    cx.simulate_keystrokes("secondary-x");
    assert_eq!(text(&area, cx), "");
}

#[gpui::test]
fn word_keys_move_select_and_delete_across_lines(cx: &mut TestAppContext) {
    let (_, area, cx) = open(cx);

    cx.simulate_input("alpha beta");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("gamma");

    cx.simulate_keystrokes(&format!("{WORD}-backspace"));
    assert_eq!(text(&area, cx), "alpha beta\n");

    cx.simulate_keystrokes(&format!("{WORD}-left"));
    assert_eq!(selection(&area, cx), 6..6);

    cx.simulate_keystrokes(&format!("{WORD}-shift-right"));
    assert_eq!(selection(&area, cx), 6..10);

    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&area, cx), "alpha \n");
}

#[gpui::test]
fn tab_moves_focus_by_default_and_inserts_tab_when_enabled(cx: &mut TestAppContext) {
    let (form, first, cx) = open(cx);
    let all = areas(&form, cx);
    let tab_insert = &all[1];
    let read_only = &all[2];

    // Default area moves focus on Tab.
    cx.simulate_keystrokes("tab");
    assert!(is_focused(tab_insert, cx));
    assert_eq!(text(&first, cx), "");

    // Area with tab_inserts_tab(true) inserts a tab character and keeps focus.
    cx.simulate_keystrokes("tab");
    assert!(is_focused(tab_insert, cx));
    assert_eq!(text(tab_insert, cx), "\t");

    // Shift-Tab always moves focus back out so keyboard users are not trapped.
    cx.simulate_keystrokes("shift-tab");
    assert!(is_focused(&first, cx));

    // Read-only area still participates in Tab focus order and skips disabled areas.
    focus(read_only, cx);
    cx.simulate_keystrokes("tab");
    assert!(is_focused(&first, cx));
}

#[gpui::test]
fn undo_groups_typing_and_splits_on_newline_pause_paste_and_delete(cx: &mut TestAppContext) {
    let (_, area, cx) = open(cx);

    // Consecutive typing within timeout groups into one step.
    cx.simulate_input("hello");
    cx.simulate_input(" world");
    // Newline starts a new group.
    cx.simulate_keystrokes("enter");
    cx.simulate_input("line two");
    // Pause past timeout splits the next typing burst.
    cx.executor().advance_clock(Duration::from_millis(1200));
    cx.simulate_input("!");
    // Paste is its own undo step.
    cx.write_to_clipboard(ClipboardItem::new_string("\npasted".to_owned()));
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(text(&area, cx), "hello world\nline two!\npasted");

    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "hello world\nline two!");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "hello world\nline two");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "hello world\n");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "hello world");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "");

    // Redo steps back forward cleanly.
    cx.simulate_keystrokes("secondary-shift-z secondary-shift-z secondary-shift-z");
    assert_eq!(text(&area, cx), "hello world\nline two");

    // Consecutive backspaces group into one undo step.
    cx.simulate_keystrokes("backspace backspace backspace");
    assert_eq!(text(&area, cx), "hello world\nline ");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "hello world\nline two");
}

#[gpui::test]
fn read_only_and_disabled_areas_reject_edits_and_preserve_read_only_flag(cx: &mut TestAppContext) {
    let (form, _, cx) = open(cx);
    let all = areas(&form, cx);
    let read_only = &all[2];
    let disabled = &all[3];

    focus(read_only, cx);
    cx.simulate_input("x");
    cx.simulate_keystrokes("enter backspace");
    assert_eq!(text(read_only, cx), "fixed line one\nfixed line two");

    // Read-only still supports selecting and copying.
    cx.simulate_keystrokes("secondary-a secondary-c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("fixed line one\nfixed line two".to_owned())
    );

    // Toggling disabled off keeps read-only intact.
    read_only.update(cx, |area, cx| {
        area.set_disabled(true, cx);
        area.set_disabled(false, cx);
    });
    focus(read_only, cx);
    cx.simulate_input("y");
    assert_eq!(text(read_only, cx), "fixed line one\nfixed line two");

    focus(disabled, cx);
    cx.simulate_input("z");
    assert_eq!(text(disabled, cx), "");
}
