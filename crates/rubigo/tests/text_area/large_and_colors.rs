//! Large 50k-character document responsiveness and per-run [`ColorSpan`] rendering.

use gpui::{Hsla, TestAppContext, px, rgb};
use rubigo::ColorSpan;

use super::{open_sized, scroll_y, selection, text};

#[gpui::test]
fn fifty_thousand_character_multiline_document_edits_and_scrolls(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(320.), px(160.), cx);

    // ~55,000 characters across 1,000 lines.
    let large: String = (0..1_000)
        .map(|i| format!("Line {i:04}: the quick brown fox jumps over the lazy dog"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(large.len() > 50_000);

    area.update(cx, |area, cx| area.set_text(large.clone(), cx));
    cx.run_until_parked();

    // Jump to middle, edit, undo, and move caret vertically.
    let mid = large.len() / 2;
    area.update_in(cx, |area, window, cx| {
        area.set_selection(mid..mid, window, cx);
    });
    cx.run_until_parked();
    assert!(scroll_y(&area, cx) > px(1000.));

    cx.simulate_input("EDITED");
    assert_eq!(text(&area, cx).len(), large.len() + 6);

    cx.simulate_keystrokes("secondary-z");
    assert_eq!(text(&area, cx).len(), large.len());
    assert_eq!(selection(&area, cx), mid..mid);
}

#[gpui::test]
fn fifty_thousand_character_single_line_wraps_and_stays_editable(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(280.), px(140.), cx);

    let single_line = "abcde12345".repeat(5_000);
    assert_eq!(single_line.len(), 50_000);

    area.update(cx, |area, cx| area.set_text(single_line, cx));
    cx.run_until_parked();

    area.update_in(cx, |area, window, cx| area.set_selection(0..0, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("down");
    let after_down = selection(&area, cx).start;
    assert!(after_down > 0 && after_down < 200);

    cx.simulate_input("X");
    assert_eq!(text(&area, cx).len(), 50_001);
}

#[gpui::test]
fn color_spans_render_and_survive_edits(cx: &mut TestAppContext) {
    let (_, area, cx) = open_sized(px(240.), px(100.), cx);

    let sample = "Heading\nBody text with highlight";
    let accent: Hsla = rgb(0x78_a8_ff).into();
    let warn: Hsla = rgb(0xd9_a4_41).into();
    area.update(cx, |area, cx| {
        area.set_text(sample, cx);
        area.set_color_spans(
            vec![ColorSpan::new(0..7, accent), ColorSpan::new(23..32, warn)],
            cx,
        );
    });
    cx.run_until_parked();

    // Edit before the second span and ensure repaint succeeds without panicking.
    area.update_in(cx, |area, window, cx| area.set_selection(8..8, window, cx));
    cx.simulate_input("Added ");
    cx.run_until_parked();
    assert_eq!(text(&area, cx), "Heading\nAdded Body text with highlight");
}
