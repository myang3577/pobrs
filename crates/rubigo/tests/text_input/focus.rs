//! Tab order, focus selection, and read-only and disabled inputs.

use gpui::{Modifiers, TestAppContext, point, px};

use super::{focus, inputs, is_focused, open, selection, text};

#[gpui::test]
fn read_only_and_disabled_inputs_reject_edits(cx: &mut TestAppContext) {
    let (form, _, cx) = open(cx);
    let inputs = inputs(&form, cx);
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
    let inputs = inputs(&form, cx);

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

#[gpui::test]
fn enabling_a_read_only_input_keeps_it_read_only(cx: &mut TestAppContext) {
    let (form, _, cx) = open(cx);
    let read_only = inputs(&form, cx).swap_remove(2);

    read_only.update(cx, |input, cx| {
        input.set_disabled(true, cx);
        input.set_disabled(false, cx);
    });
    focus(&read_only, cx);
    cx.simulate_input("x");
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&read_only, cx), "fixed");
}

#[gpui::test]
fn tab_focus_selects_all_but_click_focus_places_the_caret(cx: &mut TestAppContext) {
    let (form, first, cx) = open(cx);
    let inputs = inputs(&form, cx);

    cx.simulate_input("one");
    cx.simulate_keystrokes("tab tab");
    assert_eq!(selection(&inputs[2], cx), 0..5);
    cx.simulate_keystrokes("shift-tab shift-tab");
    assert!(is_focused(&first, cx));
    assert_eq!(selection(&first, cx), 0..3);

    cx.simulate_keystrokes("tab");
    cx.simulate_click(point(px(8.), px(12.)), Modifiers::default());
    assert!(is_focused(&first, cx));
    assert_eq!(selection(&first, cx), 0..0);
}
