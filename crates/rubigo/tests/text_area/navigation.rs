//! Soft wrap, vertical caret moves with goal column, line/document moves, paging, and scrolling.

use gpui::{Modifiers, TestAppContext, point, px};

use super::{numbered_lines, open_sized, scroll_y, selection};

const DOC_START: &str = if cfg!(target_os = "macos") {
    "cmd-up"
} else {
    "ctrl-home"
};

const DOC_END: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

#[gpui::test]
fn up_and_down_preserve_goal_column_across_short_and_empty_lines(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(320.), px(120.), cx);

    let sample = "abcdefghij\n\nab\n0123456789";
    area.update(cx, |area, cx| area.set_text(sample, cx));
    cx.run_until_parked();

    // Start at column 6 of line 0 ("abcdef|ghij").
    area.update_in(cx, |area, window, cx| area.set_selection(6..6, window, cx));
    cx.run_until_parked();

    // Down to empty line 1 -> offset 11.
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&area, cx), 11..11);

    // Down to short line 2 ("ab") -> clamped to end of "ab" (offset 14).
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&area, cx), 14..14);

    // Down to long line 3 ("0123456789") -> restores goal column near column 6 (offset ~21)!
    cx.simulate_keystrokes("down");
    let caret = selection(&area, cx).start;
    assert!(
        (19..=23).contains(&caret),
        "expected caret near line 3 col 6 (19..=23), got {caret}"
    );

    // Moving back up returns cleanly to line 0 near column 6.
    cx.simulate_keystrokes("up up up");
    let top_caret = selection(&area, cx).start;
    assert!(
        (5..=7).contains(&top_caret),
        "expected caret back near line 0 col 6 (5..=7), got {top_caret}"
    );
}

#[gpui::test]
fn soft_wrap_allows_vertical_navigation_and_visual_line_home_end(cx: &mut TestAppContext) {
    // Narrow 120 px width forces a single logical line to soft-wrap across multiple visual rows.
    let (_, area, cx) = open_sized(px(120.), px(120.), cx);

    let long_line = "alpha bravo charlie delta echo foxtrot golf hotel";
    area.update(cx, |area, cx| area.set_text(long_line, cx));
    cx.run_until_parked();

    // Move to document start, then Down must move to the second visual row (not the end of text!).
    cx.simulate_keystrokes(DOC_START);
    assert_eq!(selection(&area, cx), 0..0);

    cx.simulate_keystrokes("down");
    let row2_start = selection(&area, cx).start;
    assert!(
        row2_start > 0 && row2_start < long_line.len(),
        "expected Down to land on second wrapped row, got {row2_start}"
    );

    // End moves to end of visual row 2 (still before end of text), Home returns to row 2 start.
    cx.simulate_keystrokes("end");
    let row2_end = selection(&area, cx).start;
    assert!(row2_end > row2_start && row2_end < long_line.len());

    cx.simulate_keystrokes("home");
    assert_eq!(selection(&area, cx), row2_start..row2_start);

    // Shift-Down from row 2 start extends selection across the entire wrapped row 2 to row 3 start.
    cx.simulate_keystrokes("shift-down");
    let sel = selection(&area, cx);
    assert_eq!(sel.start, row2_start);
    assert_eq!(sel.end, row2_end);

    // One more Shift-Down extends into row 3 (past row2_end).
    cx.simulate_keystrokes("shift-down");
    let sel = selection(&area, cx);
    assert_eq!(sel.start, row2_start);
    assert!(sel.end > row2_end);

    // DocumentEnd jumps to end of text.
    cx.simulate_keystrokes(DOC_END);
    assert_eq!(selection(&area, cx), long_line.len()..long_line.len());
}

#[gpui::test]
fn page_down_page_up_and_caret_scroll_keep_caret_visible(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(220.), px(90.), cx);

    let lines = numbered_lines(40, " sample");
    area.update(cx, |area, cx| area.set_text(lines, cx));
    cx.run_until_parked();

    // Jump to top; scroll should move back to 0.
    cx.simulate_keystrokes(DOC_START);
    assert_eq!(selection(&area, cx), 0..0);
    assert_eq!(scroll_y(&area, cx), px(0.));

    // PageDown moves caret down and scrolls the viewport.
    cx.simulate_keystrokes("pagedown pagedown");
    let mid_caret = selection(&area, cx).start;
    let mid_scroll = scroll_y(&area, cx);
    assert!(mid_caret > 0);
    assert!(mid_scroll > px(0.));

    // PageUp moves back toward top and decreases scroll offset.
    cx.simulate_keystrokes("pageup");
    assert!(selection(&area, cx).start < mid_caret);
    assert!(scroll_y(&area, cx) < mid_scroll);

    // Clicking the vertical scrollbar track near the bottom pages the scrollbar down.
    let before_track_click = scroll_y(&area, cx);
    cx.simulate_click(point(px(215.), px(80.)), Modifiers::default());
    cx.run_until_parked();
    assert!(scroll_y(&area, cx) > before_track_click);
}

#[cfg(target_os = "macos")]
#[gpui::test]
fn emacs_keys_move_between_lines_and_delete_to_the_paragraph_end(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(320.), px(120.), cx);
    area.update(cx, |area, cx| area.set_text("one\ntwo", cx));
    area.update_in(cx, |area, window, cx| area.set_selection(1..1, window, cx));
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-n");
    assert_eq!(selection(&area, cx), 5..5);
    cx.simulate_keystrokes("ctrl-p");
    assert_eq!(selection(&area, cx), 1..1);

    // The first Ctrl+K deletes to the line break, the second deletes the line break.
    cx.simulate_keystrokes("ctrl-k");
    assert_eq!(super::text(&area, cx), "o\ntwo");
    cx.simulate_keystrokes("ctrl-k");
    assert_eq!(super::text(&area, cx), "otwo");
}
