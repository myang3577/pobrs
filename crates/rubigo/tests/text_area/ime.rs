//! IME composition, marked text, and multi-line candidate window bounds.

use gpui::{Bounds, EntityInputHandler, TestAppContext, point, px, size};

use super::{open_sized, text};

#[gpui::test]
fn ime_commit_replaces_marked_text_on_second_line(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(220.), px(120.), cx);

    cx.simulate_input("line1");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("a");

    area.update_in(cx, |area, window, cx| {
        area.replace_and_mark_text_in_range(None, "k", None, window, cx);
        area.replace_and_mark_text_in_range(None, "か", Some(1..1), window, cx);
        assert_eq!(area.text().as_ref(), "line1\naか");
        assert_eq!(area.marked_text_range(window, cx), Some(7..8));

        area.replace_text_in_range(None, "化", window, cx);
        assert_eq!(area.text().as_ref(), "line1\na化");
        assert_eq!(area.marked_text_range(window, cx), None);
    });

    // The composition joins the typing group, so undo leaves no uncommitted "k".
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx), "line1\n");
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(text(&area, cx), "line1\na化");
}

#[gpui::test]
fn ime_bounds_track_multiline_composition_before_next_paint(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(220.), px(120.), cx);
    let fallback = Bounds::new(point(px(0.), px(0.)), size(px(220.), px(120.)));

    cx.simulate_input("first");
    cx.simulate_keystrokes("enter");

    let first_line_bounds = area.update_in(cx, |area, window, cx| {
        area.bounds_for_range(0..5, fallback, window, cx)
    });
    let second_line_bounds = area.update_in(cx, |area, window, cx| {
        area.replace_and_mark_text_in_range(None, "ka", Some(2..2), window, cx);
        area.bounds_for_range(6..8, fallback, window, cx)
    });

    assert!(first_line_bounds.is_some());
    assert!(second_line_bounds.is_some());
    if let (Some(first), Some(second)) = (first_line_bounds, second_line_bounds) {
        assert!(second.origin.y > first.origin.y);
        assert!(second.size.width > px(0.));
        assert!(second.size.height > px(0.));
    }

    // Point lookup inside viewport returns a valid UTF-16 index; outside returns None.
    let inside = area.update_in(cx, |area, window, cx| {
        area.character_index_for_point(point(px(16.), px(16.)), window, cx)
    });
    let outside = area.update_in(cx, |area, window, cx| {
        area.character_index_for_point(point(px(500.), px(500.)), window, cx)
    });
    assert!(inside.is_some());
    assert_eq!(outside, None);
}
