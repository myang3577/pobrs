//! Mouse clicks, double/triple-click selection, drag scrolling, blur, and context menu.

use gpui::{
    ClipboardItem, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};

use super::{is_focused, numbered_lines, open_sized, scroll_y, selection, text};

fn click_times(position: Point<Pixels>, times: usize, cx: &mut VisualTestContext) {
    let modifiers = Modifiers::default();
    for click_count in 1..=times {
        let down = MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        };
        let up = MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count,
        };
        cx.simulate_event(down);
        cx.simulate_event(up);
    }
}

#[gpui::test]
fn click_double_click_triple_click_and_shift_click(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(260.), px(120.), cx);

    let sample = "alpha beta\ngamma delta";
    area.update(cx, |area, cx| area.set_text(sample, cx));
    cx.run_until_parked();

    // Double-click first word on line 0.
    click_times(point(px(20.), px(16.)), 2, cx);
    assert_eq!(selection(&area, cx), 0..5);

    // Triple-click selects the entire logical line (without newline).
    click_times(point(px(20.), px(16.)), 3, cx);
    assert_eq!(selection(&area, cx), 0..10);

    // Click below the last line places caret at the end of text.
    cx.simulate_click(point(px(12.), px(100.)), Modifiers::default());
    assert_eq!(selection(&area, cx), sample.len()..sample.len());

    // Shift+click near the start of line 0 extends selection backward across lines.
    cx.simulate_click(
        point(px(8.), px(16.)),
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(selection(&area, cx), 0..sample.len());
}

#[gpui::test]
fn drag_selection_crosses_lines_and_scrolls_past_viewport_bottom(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(200.), px(80.), cx);

    let lines = numbered_lines(25, " content");
    area.update(cx, |area, cx| area.set_text(lines, cx));
    cx.run_until_parked();

    // Jump to top before dragging downward.
    area.update_in(cx, |area, window, cx| area.set_selection(0..0, window, cx));
    cx.run_until_parked();
    assert_eq!(scroll_y(&area, cx), px(0.));

    let none = Modifiers::default();
    cx.simulate_mouse_down(point(px(10.), px(14.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(px(150.), px(300.)), MouseButton::Left, none);
    let sel = selection(&area, cx);
    assert_eq!(sel.start, 0);
    assert!(
        sel.end > 40,
        "expected multi-line drag selection, got {sel:?}"
    );
    assert!(scroll_y(&area, cx) > px(0.));
    cx.simulate_mouse_up(point(px(150.), px(300.)), MouseButton::Left, none);
}

#[gpui::test]
fn click_outside_blurs_and_context_menu_edits(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(200.), px(80.), cx);
    cx.simulate_input("one\ntwo");
    assert!(is_focused(&area, cx));

    // Clicking outside the 80 px tall first area blurs it.
    cx.simulate_click(point(px(10.), px(350.)), Modifiers::default());
    assert!(!is_focused(&area, cx));

    // Right-click opens the context menu; pressing End highlights Select All, and Enter runs it
    // and returns focus to the area.
    cx.simulate_mouse_down(
        point(px(20.), px(16.)),
        MouseButton::Right,
        Modifiers::default(),
    );
    cx.simulate_keystrokes("end enter");
    assert!(is_focused(&area, cx));
    assert_eq!(selection(&area, cx), 0..7);

    // Right-click again and cut via context menu: the typing made Undo the first enabled item,
    // and Cut is the next one.
    cx.simulate_mouse_down(
        point(px(20.), px(16.)),
        MouseButton::Right,
        Modifiers::default(),
    );
    cx.simulate_keystrokes("down down enter");
    assert_eq!(text(&area, cx), "");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("one\ntwo".to_owned())
    );

    // Paste a multi-line block via keyboard.
    cx.write_to_clipboard(ClipboardItem::new_string("pasted\nblock".to_owned()));
    cx.simulate_keystrokes("secondary-v");
    assert_eq!(text(&area, cx), "pasted\nblock");
}
